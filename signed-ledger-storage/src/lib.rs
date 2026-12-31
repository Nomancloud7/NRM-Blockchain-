#![forbid(unsafe_code)]

//! Atomic local persistence for the signed-ledger prototype.
//! Snapshots store genesis allocations and canonical signed blocks; loading replays
//! every block through the ledger validator instead of trusting cached balances.

use std::error::Error;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use nrm_block_sync::{decode_signed_block, encode_signed_block, SyncError};
use nrm_core_prototype::signed_ledger::{LedgerError, SignedBlock, SignedBlockError, SignedLedger};
use serde::{Deserialize, Serialize};

const FORMAT_VERSION: u32 = 1;
const MAX_STORE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_BLOCKS: usize = 1_000_000;
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
    Json(serde_json::Error),
    UnsupportedVersion(u32),
    StoreTooLarge,
    EmptyPath,
    AlreadyExists,
    TooManyBlocks,
    InvalidSnapshot(String),
    Ledger(LedgerError),
    Block(SignedBlockError),
    Codec(SyncError),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "storage I/O error: {error}"),
            Self::Json(error) => write!(f, "invalid storage JSON: {error}"),
            Self::UnsupportedVersion(version) => {\n                write!(f, "unsupported storage version: {version}")\n            }
            Self::StoreTooLarge => write!(f, "storage file exceeds the 64 MiB limit"),
            Self::EmptyPath => write!(f, "storage path has no file name"),
            Self::AlreadyExists => write!(f, "storage file already exists"),
            Self::TooManyBlocks => write!(f, "stored chain exceeds the block-count limit"),
            Self::InvalidSnapshot(reason) => write!(f, "invalid signed-ledger snapshot: {reason}"),
            Self::Ledger(error) => write!(f, "invalid genesis ledger: {error:?}"),
            Self::Block(error) => write!(f, "invalid signed block: {error:?}"),
            Self::Codec(error) => write!(f, "invalid signed-block encoding: {error:?}"),
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Json(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {\n        Self::Io(error)\n    }
}
impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {\n        Self::Json(error)\n    }
}
impl From<LedgerError> for StoreError {
    fn from(error: LedgerError) -> Self {\n        Self::Ledger(error)\n    }
}
impl From<SyncError> for StoreError {
    fn from(error: SyncError) -> Self {\n        Self::Codec(error)\n    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    format_version: u32,
    chain_id: [u8; 32],
    genesis_allocations: Vec<(String, u64)>,
    /// Hex-encoded canonical NRMB block frames, in ascending height order.
    blocks: Vec<String>,
}

/// A single-writer signed-ledger store. A block is persisted before in-memory state
/// is advanced, so a failed disk write cannot report a committed transfer.
pub struct SignedLedgerStore {
    path: PathBuf,
    chain_id: [u8; 32],
    genesis_allocations: Vec<(String, u64)>,
    blocks: Vec<SignedBlock>,
    ledger: SignedLedger,
    last_timestamp: u64,
}

impl SignedLedgerStore {
    /// Create a new store. Existing files are never overwritten.
    pub fn create(
        path: impl AsRef<Path>,
        chain_id: [u8; 32],
        allocations: Vec<(String, u64)>,
    ) -> Result<Self, StoreError> {
        let path = path.as_ref().to_path_buf();
        if path.file_name().is_none() {\n            return Err(StoreError::EmptyPath);\n        }
        if path.exists() {\n            return Err(StoreError::AlreadyExists);\n        }
        let ledger = SignedLedger::new(chain_id, allocations.clone())?;
        let store = Self {
            path,
            chain_id,
            genesis_allocations: allocations,
            blocks: Vec::new(),
            ledger,
            last_timestamp: 0,
        };
        store.persist(&store.blocks)?;
        Ok(store)
    }

    /// Open a snapshot and reconstruct state by validating every stored block.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let path = path.as_ref().to_path_buf();
        let metadata = fs::metadata(&path)?;
        if metadata.len() > MAX_STORE_BYTES {\n            return Err(StoreError::StoreTooLarge);\n        }

        let mut file = OpenOptions::new().read(true).open(&path)?;
        let mut bytes = Vec::new();
        file.take(MAX_STORE_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_STORE_BYTES {\n            return Err(StoreError::StoreTooLarge);\n        }

        let snapshot: Snapshot = serde_json::from_slice(&bytes)?;
        if snapshot.format_version != FORMAT_VERSION {
            return Err(StoreError::UnsupportedVersion(snapshot.format_version));
        }
        if snapshot.blocks.len() > MAX_BLOCKS {\n            return Err(StoreError::TooManyBlocks);\n        }

        let mut ledger =\n            SignedLedger::new(snapshot.chain_id, snapshot.genesis_allocations.clone())?;
        let mut blocks = Vec::with_capacity(snapshot.blocks.len());
        let mut last_timestamp = 0;
        let mut parent = [0; 32];

        for (index, encoded) in snapshot.blocks.iter().enumerate() {
            let raw = decode_hex(encoded).map_err(StoreError::InvalidSnapshot)?;
            let block = decode_signed_block(&raw)?;
            let expected_height = u64::try_from(index + 1)
                .map_err(|_| StoreError::TooManyBlocks)?;
            block.validate_and_apply(expected_height, last_timestamp, parent, &mut ledger)
                .map_err(StoreError::Block)?;
            last_timestamp = block.timestamp;
            parent = block.hash;
            blocks.push(block);
        }

        Ok(Self {
            path,
            chain_id: snapshot.chain_id,
            genesis_allocations: snapshot.genesis_allocations,
            blocks,
            ledger,
            last_timestamp,
        })
    }

    /// Validate and durably append the next block. State changes only after atomic save.
    pub fn append_block(&mut self, block: SignedBlock) -> Result<(), StoreError> {
        if self.blocks.len() >= MAX_BLOCKS {\n            return Err(StoreError::TooManyBlocks);\n        }
        let expected_height = u64::try_from(self.blocks.len() + 1)
            .map_err(|_| StoreError::TooManyBlocks)?;
        let parent = self.blocks.last().map(|item| item.hash).unwrap_or([0; 32]);
        let mut candidate_ledger = self.ledger.clone();
        block.validate_and_apply(expected_height, self.last_timestamp, parent, &mut candidate_ledger)
            .map_err(StoreError::Block)?;

        let mut candidate_blocks = self.blocks.clone();
        candidate_blocks.push(block.clone());
        self.persist(&candidate_blocks)?;

        self.ledger = candidate_ledger;
        self.last_timestamp = block.timestamp;
        self.blocks = candidate_blocks;
        Ok(())
    }

    pub fn ledger(&self) -> &SignedLedger {\n        &self.ledger\n    }
    pub fn blocks(&self) -> &[SignedBlock] {\n        &self.blocks\n    }
    pub fn chain_id(&self) -> [u8; 32] {\n        self.chain_id\n    }

    fn persist(&self, blocks: &[SignedBlock]) -> Result<(), StoreError> {
        let mut encoded_blocks = Vec::with_capacity(blocks.len());
        for block in blocks {
            encoded_blocks.push(encode_hex(&encode_signed_block(block)?));
        }
        let snapshot = Snapshot {
            format_version: FORMAT_VERSION,
            chain_id: self.chain_id,
            genesis_allocations: self.genesis_allocations.clone(),
            blocks: encoded_blocks,
        };
        let bytes = serde_json::to_vec(&snapshot)?;
        if bytes.len() as u64 > MAX_STORE_BYTES {\n            return Err(StoreError::StoreTooLarge);\n        }

        let temporary = temporary_path(&self.path)?;
        let result = (|| -> Result<(), StoreError> {
            let mut file = OpenOptions::new()\n                .write(true)\n                .create_new(true)\n                .open(&temporary)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &self.path)?;
            if let Some(parent) = self.path.parent() {
                if let Ok(directory) = OpenOptions::new().read(true).open(parent) {
                    let _ = directory.sync_all();
                }
            }
            Ok(())
        })();
        if result.is_err() {\n            let _ = fs::remove_file(&temporary);\n        }
        result
    }
}

fn temporary_path(path: &Path) -> Result<PathBuf, StoreError> {
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let name = path\n        .file_name()\n        .ok_or(StoreError::EmptyPath)?\n        .to_string_lossy();
    Ok(path.with_file_name(format!(".{name}.tmp-{}-{sequence}", std::process::id())))
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from(HEX[(byte >> 4) as usize]));
        out.push(char::from(HEX[(byte & 0x0f) as usize]));
    }
    out
}

fn decode_hex(value: &str) -> Result<Vec<u8>, String> {
    if value.len() % 2 != 0 {\n        return Err("odd-length block hex".to_owned());\n    }
    let mut output = Vec::with_capacity(value.len() / 2);
    for pair in value.as_bytes().chunks_exact(2) {
        let high = hex_nibble(pair[0]).ok_or_else(|| "invalid block hex".to_owned())?;
        let low = hex_nibble(pair[1]).ok_or_else(|| "invalid block hex".to_owned())?;
        output.push((high << 4) | low);
    }
    Ok(output)
}

fn hex_nibble(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use black_chain_transaction_crypto::SignedTransfer;
    use ed25519_dalek::SigningKey;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn key(seed: u8) -> SigningKey {\n        SigningKey::from_bytes(&[seed; 32])\n    }
    fn account(key: &SigningKey) -> String {
        encode_hex(&key.verifying_key().to_bytes())
    }
    fn path() -> PathBuf {
        let id = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(\n            "nrm-signed-ledger-{}-{id}.json",\n            std::process::id()\n        ))
    }
    fn fixture() -> (PathBuf, SigningKey, Vec<(String, u64)>) {
        let alice = key(44);
        let allocations = vec![(account(&alice), 100)];
        (path(), alice, allocations)
    }

    #[test]
    fn persists_and_reconstructs_balances_nonces_and_blocks() {
        let (path, alice, allocations) = fixture();
        let mut store = SignedLedgerStore::create(&path, [7; 32], allocations).unwrap();
        let transfer = SignedTransfer::sign([7; 32], "bob".into(), 30, 0, &alice).unwrap();
        store\n            .append_block(SignedBlock::new(1, 10, [0; 32], vec![transfer]))\n            .unwrap();

        let reopened = SignedLedgerStore::open(&path).unwrap();
        assert_eq!(reopened.ledger().balance_of("bob"), 30);
        assert_eq!(reopened.ledger().balance_of(&account(&alice)), 70);
        assert_eq!(reopened.ledger().next_nonce(&account(&alice)), 1);
        assert_eq!(reopened.blocks(), store.blocks());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rejects_invalid_block_without_mutating_or_persisting_state() {
        let (path, alice, allocations) = fixture();
        let mut store = SignedLedgerStore::create(&path, [7; 32], allocations).unwrap();
        let transfer = SignedTransfer::sign([7; 32], "bob".into(), 30, 0, &alice).unwrap();
        let mut invalid = SignedBlock::new(1, 10, [0; 32], vec![transfer]);
        invalid.hash[0] ^= 1;
        assert!(store.append_block(invalid).is_err());
        assert_eq!(store.ledger().balance_of("bob"), 0);
        assert!(store.blocks().is_empty());
        let reopened = SignedLedgerStore::open(&path).unwrap();
        assert_eq!(reopened.ledger().balance_of("bob"), 0);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rejects_tampered_snapshot_and_unsupported_version() {
        let (path, _alice, allocations) = fixture();
        SignedLedgerStore::create(&path, [7; 32], allocations).unwrap();
        let mut snapshot: Snapshot = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        snapshot.format_version += 1;
        fs::write(&path, serde_json::to_vec(&snapshot).unwrap()).unwrap();
        assert!(matches!(\n            SignedLedgerStore::open(&path),\n            Err(StoreError::UnsupportedVersion(2))\n        ));
        fs::remove_file(path).unwrap();

        let (path, alice, allocations) = fixture();
        let mut store = SignedLedgerStore::create(&path, [7; 32], allocations).unwrap();
        let transfer = SignedTransfer::sign([7; 32], "bob".into(), 30, 0, &alice).unwrap();
        store\n            .append_block(SignedBlock::new(1, 10, [0; 32], vec![transfer]))\n            .unwrap();
        let mut snapshot: Snapshot = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        snapshot.blocks[0].replace_range(0..2, "00");
        fs::write(&path, serde_json::to_vec(&snapshot).unwrap()).unwrap();
        assert!(SignedLedgerStore::open(&path).is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn refuses_to_overwrite_an_existing_store() {
        let (path, _alice, allocations) = fixture();
        SignedLedgerStore::create(&path, [7; 32], allocations.clone()).unwrap();
        assert!(matches!(\n            SignedLedgerStore::create(&path, [7; 32], allocations),\n            Err(StoreError::AlreadyExists)\n        ));
        fs::remove_file(path).unwrap();
    }
}
