#![forbid(unsafe_code)]

//! One-peer block synchronization state machine for the NRM prototype.
//! It validates announced height/hash, decodes bounded block data, and delegates
//! durable validation to SignedLedgerStore. It is not consensus or peer authentication.

use black_chain_network_prototype::{receive_message, send_message, Message, NetworkError};
use nrm_block_sync::{decode_signed_block, encode_signed_block};
use nrm_signed_ledger_storage::{SignedLedgerStore, StoreError};
use std::error::Error;
use std::fmt;
use std::net::TcpStream;

#[derive(Debug)]
pub enum NodeSyncError {
    UnexpectedHeight { expected: u64, received: u64 },
    ConflictingKnownBlock,
    UnknownBlock,
    NoOutstandingRequest,
    AnnouncementMismatch,
    Store(StoreError),
    Codec(nrm_block_sync::SyncError),
    Network(NetworkError),
}

impl fmt::Display for NodeSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedHeight { expected, received } => {
                write!(
                    f,
                    "unexpected block height: expected {expected}, received {received}"
                )
            }
            Self::ConflictingKnownBlock => write!(f, "peer announced a conflicting known block"),
            Self::UnknownBlock => write!(f, "requested block is not available"),
            Self::NoOutstandingRequest => write!(f, "received block data without a request"),
            Self::AnnouncementMismatch => {
                write!(f, "received block does not match its announcement")
            }
            Self::Store(error) => write!(f, "persistent ledger rejected block: {error}"),
            Self::Codec(error) => write!(f, "block codec rejected peer data: {error:?}"),
            Self::Network(error) => write!(f, "peer transport failed: {error}"),
        }
    }
}

impl Error for NodeSyncError {}

impl From<StoreError> for NodeSyncError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl From<NetworkError> for NodeSyncError {
    fn from(error: NetworkError) -> Self {
        Self::Network(error)
    }
}

impl From<nrm_block_sync::SyncError> for NodeSyncError {
    fn from(error: nrm_block_sync::SyncError) -> Self {
        Self::Codec(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PendingBlock {
    height: u64,
    hash: [u8; 32],
}

/// State for one already-handshaken peer connection. Call handle_message for each
/// decoded network message, then send any returned response on that same connection.
#[derive(Default, Debug)]
pub struct NodeSyncSession {
    pending: Option<PendingBlock>,
}

impl NodeSyncSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn has_pending_request(&self) -> bool {
        self.pending.is_some()
    }

    /// Handle one protocol message. A returned message must be sent to the same peer.
    pub fn handle_message(
        &mut self,
        message: Message,
        store: &mut SignedLedgerStore,
    ) -> Result<Option<Message>, NodeSyncError> {
        match message {
            Message::BlockAnnounce { height, block_hash } => {
                let next_height = store.blocks().len() as u64 + 1;
                if height < next_height {
                    let known = store
                        .blocks()
                        .get(height.saturating_sub(1) as usize)
                        .ok_or(NodeSyncError::ConflictingKnownBlock)?;
                    if known.hash == block_hash {
                        return Ok(None);
                    }
                    return Err(NodeSyncError::ConflictingKnownBlock);
                }
                if height != next_height {
                    return Err(NodeSyncError::UnexpectedHeight {
                        expected: next_height,
                        received: height,
                    });
                }
                let request = PendingBlock {
                    height,
                    hash: block_hash,
                };
                if let Some(pending) = self.pending {
                    if pending != request {
                        return Err(NodeSyncError::AnnouncementMismatch);
                    }
                } else {
                    self.pending = Some(request);
                }
                Ok(Some(Message::GetBlock { block_hash }))
            }
            Message::GetBlock { block_hash } => {
                let block = store
                    .blocks()
                    .iter()
                    .find(|block| block.hash == block_hash)
                    .ok_or(NodeSyncError::UnknownBlock)?;
                let data = encode_signed_block(block)?;
                Ok(Some(Message::BlockData { block_hash, data }))
            }
            Message::BlockData { block_hash, data } => {
                let pending = self.pending.ok_or(NodeSyncError::NoOutstandingRequest)?;
                if pending.hash != block_hash {
                    return Err(NodeSyncError::AnnouncementMismatch);
                }
                let block = decode_signed_block(&data)?;
                if block.hash != pending.hash || block.height != pending.height {
                    return Err(NodeSyncError::AnnouncementMismatch);
                }
                // append_block validates parent, timestamp, signatures, nonce and balances;
                // it writes the snapshot before changing in-memory state.
                store.append_block(block)?;
                self.pending = None;
                Ok(None)
            }
            Message::Ping { .. } | Message::Pong { .. } | Message::Status { .. } => Ok(None),
        }
    }
}


/// Receive one framed message, apply the session state machine, and send its response.
/// The caller must first complete the chain/version handshake with connect_peer/accept_peer.
pub fn process_one_message(
    stream: &mut TcpStream,
    session: &mut NodeSyncSession,
    store: &mut SignedLedgerStore,
) -> Result<Option<Message>, NodeSyncError> {
    let incoming = receive_message(stream)?;
    let response = session.handle_message(incoming, store)?;
    if let Some(message) = response.as_ref() {
        send_message(stream, message)?;
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use black_chain_network_prototype::NetworkConfig;
    use black_chain_transaction_crypto::SignedTransfer;
    use ed25519_dalek::SigningKey;
    use nrm_core_prototype::signed_ledger::SignedBlock;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[61; 32])
    }

    fn account(key: &SigningKey) -> String {
        key.verifying_key()
            .to_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn path(label: &str) -> PathBuf {
        let id = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "nrm-node-sync-{label}-{}-{id}.json",
            std::process::id()
        ))
    }

    #[test]
    fn transfers_announced_block_and_persists_it_on_receiver() {
        let signer = key();
        let allocations = vec![(account(&signer), 100)];
        let source_path = path("source");
        let receiver_path = path("receiver");
        let mut source =
            SignedLedgerStore::create(&source_path, [5; 32], allocations.clone()).unwrap();
        let mut receiver = SignedLedgerStore::create(&receiver_path, [5; 32], allocations).unwrap();
        let transfer = SignedTransfer::sign([5; 32], "recipient".into(), 25, 0, &signer).unwrap();
        let block = SignedBlock::new(1, 10, [0; 32], vec![transfer]);
        let hash = block.hash;
        source.append_block(block).unwrap();

        let mut receiver_session = NodeSyncSession::new();
        let mut sender_session = NodeSyncSession::new();
        let request = receiver_session
            .handle_message(
                Message::BlockAnnounce {
                    height: 1,
                    block_hash: hash,
                },
                &mut receiver,
            )
            .unwrap()
            .unwrap();
        let response = sender_session
            .handle_message(request, &mut source)
            .unwrap()
            .unwrap();
        assert!(matches!(response, Message::BlockData { .. }));
        receiver_session
            .handle_message(response, &mut receiver)
            .unwrap();

        assert!(!receiver_session.has_pending_request());
        assert_eq!(receiver.blocks().len(), 1);
        assert_eq!(receiver.ledger().balance_of("recipient"), 25);
        let reopened = SignedLedgerStore::open(&receiver_path).unwrap();
        assert_eq!(reopened.ledger().balance_of("recipient"), 25);
        fs::remove_file(source_path).unwrap();
        fs::remove_file(receiver_path).unwrap();
    }

    #[test]
    fn rejects_unrequested_or_mismatched_block_data_without_state_change() {
        let signer = key();
        let allocations = vec![(account(&signer), 100)];
        let receiver_path = path("mismatch");
        let mut receiver = SignedLedgerStore::create(&receiver_path, [5; 32], allocations).unwrap();
        let transfer = SignedTransfer::sign([5; 32], "recipient".into(), 25, 0, &signer).unwrap();
        let block = SignedBlock::new(1, 10, [0; 32], vec![transfer]);
        let data = encode_signed_block(&block).unwrap();
        let mut session = NodeSyncSession::new();
        assert!(matches!(
            session.handle_message(
                Message::BlockData {
                    block_hash: block.hash,
                    data: data.clone(),
                },
                &mut receiver
            ),
            Err(NodeSyncError::NoOutstandingRequest)
        ));
        session
            .handle_message(
                Message::BlockAnnounce {
                    height: 1,
                    block_hash: block.hash,
                },
                &mut receiver,
            )
            .unwrap();
        assert!(matches!(
            session.handle_message(
                Message::BlockData {
                    block_hash: [9; 32],
                    data,
                },
                &mut receiver
            ),
            Err(NodeSyncError::AnnouncementMismatch)
        ));
        assert!(receiver.blocks().is_empty());
        fs::remove_file(receiver_path).unwrap();
    }

    #[test]
    fn ignores_identical_old_announcement_and_rejects_conflict_or_gap() {
        let signer = key();
        let allocations = vec![(account(&signer), 100)];
        let store_path = path("announce");
        let mut store = SignedLedgerStore::create(&store_path, [5; 32], allocations).unwrap();
        let transfer = SignedTransfer::sign([5; 32], "recipient".into(), 25, 0, &signer).unwrap();
        let block = SignedBlock::new(1, 10, [0; 32], vec![transfer]);
        let hash = block.hash;
        store.append_block(block).unwrap();
        let mut session = NodeSyncSession::new();
        assert!(session
            .handle_message(
                Message::BlockAnnounce {
                    height: 1,
                    block_hash: hash,
                },
                &mut store
            )
            .unwrap()
            .is_none());
        assert!(matches!(
            session.handle_message(
                Message::BlockAnnounce {
                    height: 1,
                    block_hash: [8; 32],
                },
                &mut store
            ),
            Err(NodeSyncError::ConflictingKnownBlock)
        ));
        assert!(matches!(
            session.handle_message(
                Message::BlockAnnounce {
                    height: 3,
                    block_hash: [3; 32],
                },
                &mut store
            ),
            Err(NodeSyncError::UnexpectedHeight { .. })
        ));
        fs::remove_file(store_path).unwrap();
    }

    #[test]
    fn serves_only_blocks_already_in_persistent_store() {
        let signer = key();
        let allocations = vec![(account(&signer), 100)];
        let store_path = path("serve");
        let mut store = SignedLedgerStore::create(&store_path, [5; 32], allocations).unwrap();
        let mut session = NodeSyncSession::new();
        assert!(matches!(
            session.handle_message(
                Message::GetBlock {
                    block_hash: [1; 32],
                },
                &mut store
            ),
            Err(NodeSyncError::UnknownBlock)
        ));
        fs::remove_file(store_path).unwrap();
    }

    #[test]
    fn syncs_a_block_over_a_real_tcp_connection_after_chain_handshake() {
        use black_chain_network_prototype::{accept_peer, connect_peer};
        use std::net::TcpListener;
        use std::thread;
        use std::time::Duration;

        let signer = key();
        let allocations = vec![(account(&signer), 100)];
        let source_path = path("tcp-source");
        let receiver_path = path("tcp-receiver");
        let mut source =
            SignedLedgerStore::create(&source_path, [5; 32], allocations.clone()).unwrap();
        let receiver =
            SignedLedgerStore::create(&receiver_path, [5; 32], allocations).unwrap();
        let transfer = SignedTransfer::sign([5; 32], "tcp-recipient".into(), 30, 0, &signer)
            .unwrap();
        let block = SignedBlock::new(1, 10, [0; 32], vec![transfer]);
        let block_hash = block.hash;
        source.append_block(block).unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let config = NetworkConfig::new([5; 32], Duration::from_secs(3));
        let server_path = receiver_path.clone();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut stream = accept_peer(stream, config).unwrap();
            let mut store = SignedLedgerStore::open(&server_path).unwrap();
            let mut session = NodeSyncSession::new();
            let request = process_one_message(&mut stream, &mut session, &mut store).unwrap();
            assert!(matches!(request, Some(Message::GetBlock { .. })));
            let applied = process_one_message(&mut stream, &mut session, &mut store).unwrap();
            assert!(applied.is_none());
            assert_eq!(store.ledger().balance_of("tcp-recipient"), 30);
        });

        let mut client = connect_peer(address, config).unwrap();
        send_message(
            &mut client,
            &Message::BlockAnnounce {
                height: 1,
                block_hash,
            },
        )
        .unwrap();
        let request = receive_message(&mut client).unwrap();
        let mut source_session = NodeSyncSession::new();
        let response = source_session
            .handle_message(request, &mut source)
            .unwrap()
            .unwrap();
        assert!(matches!(response, Message::BlockData { .. }));
        send_message(&mut client, &response).unwrap();
        server.join().unwrap();

        let reopened = SignedLedgerStore::open(&receiver_path).unwrap();
        assert_eq!(reopened.blocks().len(), 1);
        assert_eq!(reopened.ledger().balance_of("tcp-recipient"), 30);
        fs::remove_file(source_path).unwrap();
        fs::remove_file(receiver_path).unwrap();
    }
}
