#![forbid(unsafe_code)]

//! Canonical bounded block encoding and validation for received peer data.
//! This crate does not implement consensus, peer authentication, or persistence.

use black_chain_transaction_crypto::SignedTransfer;
use nrm_core_prototype::signed_ledger::{SignedBlock, SignedBlockError, SignedLedger};

const MAGIC: &[u8; 4] = b"NRMB";
const FORMAT_VERSION: u16 = 1;
pub const MAX_BLOCK_BYTES: usize = 1_048_576;
const MAX_TRANSACTIONS: usize = 10_000;
const MAX_RECIPIENT_BYTES: usize = 4_096;
const FIXED_HEADER_BYTES: usize = 4 + 2 + 8 + 8 + 32 + 4 + 32;
const FIXED_TRANSACTION_BYTES: usize = 32 + 32 + 4 + 8 + 8 + 64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SyncError {
    InvalidEncoding(&'static str),
    BlockTooLarge,
    TooManyTransactions,
    HashMismatch,
    InvalidBlock(SignedBlockError),
}

/// Encode a signed block in a deterministic, versioned binary format.
pub fn encode_signed_block(block: &SignedBlock) -> Result<Vec<u8>, SyncError> {
    if !block.has_valid_hash() {
        return Err(SyncError::InvalidEncoding("block hash is invalid"));
    }
    if block.transactions.len() > MAX_TRANSACTIONS {
        return Err(SyncError::TooManyTransactions);
    }

    let mut out = Vec::with_capacity(FIXED_HEADER_BYTES);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&FORMAT_VERSION.to_be_bytes());
    out.extend_from_slice(&block.height.to_be_bytes());
    out.extend_from_slice(&block.timestamp.to_be_bytes());
    out.extend_from_slice(&block.previous_hash);
    out.extend_from_slice(&(block.transactions.len() as u32).to_be_bytes());

    for tx in &block.transactions {
        let recipient = tx.recipient.as_bytes();
        if recipient.is_empty() || recipient.len() > MAX_RECIPIENT_BYTES {
            return Err(SyncError::InvalidEncoding("recipient length is invalid"));
        }
        let recipient_len = u32::try_from(recipient.len())
            .map_err(|_| SyncError::InvalidEncoding("recipient length overflow"))?;
        out.extend_from_slice(&tx.chain_id);
        out.extend_from_slice(&tx.sender);
        out.extend_from_slice(&recipient_len.to_be_bytes());
        out.extend_from_slice(recipient);
        out.extend_from_slice(&tx.amount.to_be_bytes());
        out.extend_from_slice(&tx.nonce.to_be_bytes());
        out.extend_from_slice(&tx.signature);
        if out.len().saturating_add(32) > MAX_BLOCK_BYTES {
            return Err(SyncError::BlockTooLarge);
        }
    }
    out.extend_from_slice(&block.hash);
    if out.len() > MAX_BLOCK_BYTES {
        return Err(SyncError::BlockTooLarge);
    }
    Ok(out)
}

/// Decode a block without trusting peer-supplied lengths or allocating beyond the frame cap.
pub fn decode_signed_block(bytes: &[u8]) -> Result<SignedBlock, SyncError> {
    if bytes.len() > MAX_BLOCK_BYTES {
        return Err(SyncError::BlockTooLarge);
    }
    if bytes.len() < FIXED_HEADER_BYTES {
        return Err(SyncError::InvalidEncoding("block is truncated"));
    }
    let mut cursor = Cursor::new(bytes);
    if cursor.take(4)? != MAGIC {
        return Err(SyncError::InvalidEncoding("wrong block magic"));
    }
    let version = cursor.u16()?;
    if version != FORMAT_VERSION {
        return Err(SyncError::InvalidEncoding(
            "unsupported block format version",
        ));
    }
    let height = cursor.u64()?;
    let timestamp = cursor.u64()?;
    let previous_hash = cursor.array32()?;
    let count = cursor.u32()? as usize;
    if count > MAX_TRANSACTIONS {
        return Err(SyncError::TooManyTransactions);
    }

    let mut transactions = Vec::with_capacity(count);
    for _ in 0..count {
        if cursor.remaining() < FIXED_TRANSACTION_BYTES + 32 {
            return Err(SyncError::InvalidEncoding("transaction is truncated"));
        }
        let chain_id = cursor.array32()?;
        let sender = cursor.array32()?;
        let recipient_len = cursor.u32()? as usize;
        if recipient_len == 0 || recipient_len > MAX_RECIPIENT_BYTES {
            return Err(SyncError::InvalidEncoding("recipient length is invalid"));
        }
        let recipient = std::str::from_utf8(cursor.take(recipient_len)?)
            .map_err(|_| SyncError::InvalidEncoding("recipient is not UTF-8"))?
            .to_owned();
        let amount = cursor.u64()?;
        let nonce = cursor.u64()?;
        let signature = cursor.array64()?;
        transactions.push(SignedTransfer {
            chain_id,
            sender,
            recipient,
            amount,
            nonce,
            signature,
        });
    }

    let hash = cursor.array32()?;
    if cursor.remaining() != 0 {
        return Err(SyncError::InvalidEncoding("trailing bytes after block"));
    }
    let block = SignedBlock {
        height,
        timestamp,
        previous_hash,
        transactions,
        hash,
    };
    if !block.has_valid_hash() {
        return Err(SyncError::HashMismatch);
    }
    Ok(block)
}

/// Decode and validate a peer block against the caller's authoritative chain tip.
/// The ledger changes only if every header and transaction check succeeds.
pub fn validate_received_block(
    bytes: &[u8],
    announced_hash: [u8; 32],
    expected_height: u64,
    previous_timestamp: u64,
    expected_parent: [u8; 32],
    ledger: &mut SignedLedger,
) -> Result<SignedBlock, SyncError> {
    let block = decode_signed_block(bytes)?;
    if block.hash != announced_hash {
        return Err(SyncError::HashMismatch);
    }
    block
        .validate_and_apply(expected_height, previous_timestamp, expected_parent, ledger)
        .map_err(SyncError::InvalidBlock)?;
    Ok(block)
}

struct Cursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len() - self.offset
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], SyncError> {
        let end = self
            .offset
            .checked_add(length)
            .ok_or(SyncError::InvalidEncoding("length overflow"))?;
        if end > self.bytes.len() {
            return Err(SyncError::InvalidEncoding("unexpected end of block"));
        }
        let value = &self.bytes[self.offset..end];
        self.offset = end;
        Ok(value)
    }

    fn u16(&mut self) -> Result<u16, SyncError> {
        Ok(u16::from_be_bytes(
            self.take(2)?.try_into().expect("two-byte slice"),
        ))
    }

    fn u32(&mut self) -> Result<u32, SyncError> {
        Ok(u32::from_be_bytes(
            self.take(4)?.try_into().expect("four-byte slice"),
        ))
    }

    fn u64(&mut self) -> Result<u64, SyncError> {
        Ok(u64::from_be_bytes(
            self.take(8)?.try_into().expect("eight-byte slice"),
        ))
    }

    fn array32(&mut self) -> Result<[u8; 32], SyncError> {
        Ok(self.take(32)?.try_into().expect("32-byte slice"))
    }

    fn array64(&mut self) -> Result<[u8; 64], SyncError> {
        Ok(self.take(64)?.try_into().expect("64-byte slice"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;

    fn key(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    fn account(key: &SigningKey) -> String {
        key.verifying_key()
            .to_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn fixture() -> (SignedBlock, SignedLedger, SigningKey) {
        let alice = key(42);
        let ledger = SignedLedger::new([3; 32], vec![(account(&alice), 100)]).unwrap();
        let transfer = SignedTransfer::sign([3; 32], "bob".into(), 25, 0, &alice).unwrap();
        (
            SignedBlock::new(1, 10, [0; 32], vec![transfer]),
            ledger,
            alice,
        )
    }

    #[test]
    fn canonical_encoding_round_trips() {
        let (block, _ledger, _alice) = fixture();
        let bytes = encode_signed_block(&block).unwrap();
        assert_eq!(decode_signed_block(&bytes).unwrap(), block);
        assert_eq!(
            encode_signed_block(&decode_signed_block(&bytes).unwrap()).unwrap(),
            bytes
        );
    }

    #[test]
    fn received_block_applies_only_after_full_validation() {
        let (block, mut ledger, alice) = fixture();
        let bytes = encode_signed_block(&block).unwrap();
        let accepted =
            validate_received_block(&bytes, block.hash, 1, 0, [0; 32], &mut ledger).unwrap();
        assert_eq!(accepted, block);
        assert_eq!(ledger.balance_of("bob"), 25);
        assert_eq!(ledger.balance_of(&account(&alice)), 75);
    }

    #[test]
    fn wrong_announcement_and_wrong_parent_do_not_mutate_ledger() {
        let (block, mut ledger, alice) = fixture();
        let bytes = encode_signed_block(&block).unwrap();
        assert_eq!(
            validate_received_block(&bytes, [9; 32], 1, 0, [0; 32], &mut ledger),
            Err(SyncError::HashMismatch)
        );
        assert!(matches!(
            validate_received_block(&bytes, block.hash, 1, 0, [1; 32], &mut ledger),
            Err(SyncError::InvalidBlock(SignedBlockError::WrongParent))
        ));
        assert_eq!(ledger.balance_of("bob"), 0);
        assert_eq!(ledger.balance_of(&account(&alice)), 100);
    }

    #[test]
    fn rejects_truncation_trailing_data_and_bad_magic() {
        let (block, _ledger, _alice) = fixture();
        let bytes = encode_signed_block(&block).unwrap();
        assert!(decode_signed_block(&bytes[..bytes.len() - 1]).is_err());
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert!(decode_signed_block(&trailing).is_err());
        let mut bad_magic = bytes;
        bad_magic[0] ^= 1;
        assert!(decode_signed_block(&bad_magic).is_err());
    }

    #[test]
    fn rejects_tampered_block_hash_and_oversized_input() {
        let (block, _ledger, _alice) = fixture();
        let mut bytes = encode_signed_block(&block).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        assert_eq!(decode_signed_block(&bytes), Err(SyncError::HashMismatch));
        assert_eq!(
            decode_signed_block(&vec![0; MAX_BLOCK_BYTES + 1]),
            Err(SyncError::BlockTooLarge)
        );
    }
}
