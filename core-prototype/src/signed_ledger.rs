#![forbid(unsafe_code)]

//! Stateful validation for Ed25519-signed transfers.
//!
//! This is an in-memory learning prototype, not a consensus or production ledger.

use std::collections::HashMap;

use black_chain_transaction_crypto::{SignedTransfer, TransactionError};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LedgerError {
    InvalidSignature(TransactionError),
    InvalidNonce { expected: u64, actual: u64 },
    InsufficientBalance { available: u64, required: u64 },
    BalanceOverflow,
    NonceOverflow,
    DuplicateGenesisAccount,
    InvalidGenesisAccount,
    InvalidGenesisAmount,
    SelfTransfer,
}

#[derive(Clone, Debug)]
pub struct SignedLedger {
    chain_id: [u8; 32],
    balances: HashMap<String, u64>,
    next_nonces: HashMap<String, u64>,
}

impl SignedLedger {
    /// Build an in-memory ledger from public-key-hex account allocations.
    pub fn new(chain_id: [u8; 32], allocations: Vec<(String, u64)>) -> Result<Self, LedgerError> {
        let mut balances = HashMap::new();
        for (account, amount) in allocations {
            if account.len() != 64 || !account.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(LedgerError::InvalidGenesisAccount);
            }
            if amount == 0 {
                return Err(LedgerError::InvalidGenesisAmount);
            }
            if balances.insert(account, amount).is_some() {
                return Err(LedgerError::DuplicateGenesisAccount);
            }
        }
        Ok(Self {
            chain_id,
            balances,
            next_nonces: HashMap::new(),
        })
    }

    pub fn balance_of(&self, account: &str) -> u64 {
        self.balances.get(account).copied().unwrap_or(0)
    }

    pub fn next_nonce(&self, account: &str) -> u64 {
        self.next_nonces.get(account).copied().unwrap_or(0)
    }

    /// Verify signature, chain binding, sender identity, nonce and balances,
    /// then apply the transfer atomically.
    pub fn apply(&mut self, transfer: &SignedTransfer) -> Result<(), LedgerError> {
        transfer
            .verify(&self.chain_id)
            .map_err(LedgerError::InvalidSignature)?;
        let sender = encode_hex(&transfer.sender);
        let recipient = &transfer.recipient;
        if sender == *recipient {
            return Err(LedgerError::SelfTransfer);
        }

        let expected = self.next_nonce(&sender);
        if transfer.nonce != expected {
            return Err(LedgerError::InvalidNonce {
                expected,
                actual: transfer.nonce,
            });
        }
        let following_nonce = expected.checked_add(1).ok_or(LedgerError::NonceOverflow)?;
        let available = self.balance_of(&sender);
        if available < transfer.amount {
            return Err(LedgerError::InsufficientBalance {
                available,
                required: transfer.amount,
            });
        }
        let recipient_balance = self.balance_of(recipient);
        let following_recipient = recipient_balance
            .checked_add(transfer.amount)
            .ok_or(LedgerError::BalanceOverflow)?;

        // No state is mutated until every validation and checked calculation succeeds.
        self.balances
            .insert(sender.clone(), available - transfer.amount);
        self.balances.insert(recipient.clone(), following_recipient);
        self.next_nonces.insert(sender, following_nonce);
        Ok(())
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;

    fn key(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    fn account(key: &SigningKey) -> String {
        encode_hex(&key.verifying_key().to_bytes())
    }

    fn ledger() -> (SignedLedger, SigningKey) {
        let alice = key(11);
        let ledger = SignedLedger::new([9; 32], vec![(account(&alice), 100)]).unwrap();
        (ledger, alice)
    }

    #[test]
    fn applies_valid_signed_transfer_and_updates_nonce() {
        let (mut ledger, alice) = ledger();
        let transfer = SignedTransfer::sign([9; 32], "bob".into(), 30, 0, &alice).unwrap();
        ledger.apply(&transfer).unwrap();
        assert_eq!(ledger.balance_of(&account(&alice)), 70);
        assert_eq!(ledger.balance_of("bob"), 30);
        assert_eq!(ledger.next_nonce(&account(&alice)), 1);
    }

    #[test]
    fn rejects_replay_without_changing_state() {
        let (mut ledger, alice) = ledger();
        let transfer = SignedTransfer::sign([9; 32], "bob".into(), 30, 0, &alice).unwrap();
        ledger.apply(&transfer).unwrap();
        assert_eq!(
            ledger.apply(&transfer),
            Err(LedgerError::InvalidNonce {
                expected: 1,
                actual: 0
            })
        );
        assert_eq!(ledger.balance_of("bob"), 30);
    }

    #[test]
    fn rejects_wrong_chain_and_tampering() {
        let (mut ledger, alice) = ledger();
        let wrong_chain = SignedTransfer::sign([8; 32], "bob".into(), 10, 0, &alice).unwrap();
        assert!(matches!(
            ledger.apply(&wrong_chain),
            Err(LedgerError::InvalidSignature(TransactionError::WrongChain))
        ));

        let mut changed = SignedTransfer::sign([9; 32], "bob".into(), 10, 0, &alice).unwrap();
        changed.amount = 11;
        assert!(matches!(
            ledger.apply(&changed),
            Err(LedgerError::InvalidSignature(
                TransactionError::InvalidSignature
            ))
        ));
        assert_eq!(ledger.balance_of(&account(&alice)), 100);
    }

    #[test]
    fn rejects_insufficient_balance_atomically() {
        let (mut ledger, alice) = ledger();
        let transfer = SignedTransfer::sign([9; 32], "bob".into(), 101, 0, &alice).unwrap();
        assert!(matches!(
            ledger.apply(&transfer),
            Err(LedgerError::InsufficientBalance { .. })
        ));
        assert_eq!(ledger.balance_of(&account(&alice)), 100);
        assert_eq!(ledger.balance_of("bob"), 0);
        assert_eq!(ledger.next_nonce(&account(&alice)), 0);
    }

    #[test]
    fn rejects_self_transfer_without_changing_state() {
        let (mut ledger, alice) = ledger();
        let own_account = account(&alice);
        let transfer = SignedTransfer::sign([9; 32], own_account.clone(), 30, 0, &alice).unwrap();
        assert_eq!(ledger.apply(&transfer), Err(LedgerError::SelfTransfer));
        assert_eq!(ledger.balance_of(&own_account), 100);
        assert_eq!(ledger.next_nonce(&own_account), 0);
    }

    #[test]
    fn rejects_duplicate_genesis_accounts() {
        let alice = account(&key(11));
        assert_eq!(
            SignedLedger::new([9; 32], vec![(alice.clone(), 1), (alice, 2)]).unwrap_err(),
            LedgerError::DuplicateGenesisAccount
        );
    }
}

/// A block containing complete Ed25519-signed transfers. Its hash is an
/// integrity identifier only; it is not proof of consensus or validator approval.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignedBlock {
    pub height: u64,
    pub timestamp: u64,
    pub previous_hash: [u8; 32],
    pub transactions: Vec<SignedTransfer>,
    pub hash: [u8; 32],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SignedBlockError {
    InvalidHeight,
    TimestampWentBackwards,
    WrongParent,
    InvalidHash,
    Ledger(LedgerError),
}

impl SignedBlock {
    pub fn new(
        height: u64,
        timestamp: u64,
        previous_hash: [u8; 32],
        transactions: Vec<SignedTransfer>,
    ) -> Self {
        let mut block = Self {
            height,
            timestamp,
            previous_hash,
            transactions,
            hash: [0; 32],
        };
        block.hash = block.recompute_hash();
        block
    }

    pub fn recompute_hash(&self) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut bytes = b"NRM-SIGNED-BLOCK-V1\\0".to_vec();
        bytes.extend_from_slice(&self.height.to_le_bytes());
        bytes.extend_from_slice(&self.timestamp.to_le_bytes());
        bytes.extend_from_slice(&self.previous_hash);
        bytes.extend_from_slice(&(self.transactions.len() as u64).to_le_bytes());
        for tx in &self.transactions {
            bytes.extend_from_slice(&tx.chain_id);
            bytes.extend_from_slice(&tx.sender);
            bytes.extend_from_slice(&(tx.recipient.len() as u64).to_le_bytes());
            bytes.extend_from_slice(tx.recipient.as_bytes());
            bytes.extend_from_slice(&tx.amount.to_le_bytes());
            bytes.extend_from_slice(&tx.nonce.to_le_bytes());
            bytes.extend_from_slice(&tx.signature);
        }
        Sha256::digest(bytes).into()
    }

    pub fn has_valid_hash(&self) -> bool {
        self.hash == self.recompute_hash()
    }

    /// Validate block linkage and every signature/state transition before
    /// committing any ledger changes. A failed transaction leaves state untouched.
    pub fn validate_and_apply(
        &self,
        expected_height: u64,
        previous_timestamp: u64,
        expected_parent: [u8; 32],
        ledger: &mut SignedLedger,
    ) -> Result<(), SignedBlockError> {
        if self.height != expected_height {
            return Err(SignedBlockError::InvalidHeight);
        }
        if self.timestamp < previous_timestamp {
            return Err(SignedBlockError::TimestampWentBackwards);
        }
        if self.previous_hash != expected_parent {
            return Err(SignedBlockError::WrongParent);
        }
        if !self.has_valid_hash() {
            return Err(SignedBlockError::InvalidHash);
        }

        let mut candidate = ledger.clone();
        for transaction in &self.transactions {
            candidate
                .apply(transaction)
                .map_err(SignedBlockError::Ledger)?;
        }
        *ledger = candidate;
        Ok(())
    }
}

#[cfg(test)]
mod signed_block_tests {
    use super::*;
    use ed25519_dalek::SigningKey;

    fn signing_key(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    fn account(key: &SigningKey) -> String {
        let mut output = String::new();
        for byte in key.verifying_key().to_bytes() {
            output.push_str(&format!("{byte:02x}"));
        }
        output
    }

    fn fixture() -> (SignedLedger, SigningKey) {
        let alice = signing_key(42);
        let ledger = SignedLedger::new([3; 32], vec![(account(&alice), 100)]).unwrap();
        (ledger, alice)
    }

    #[test]
    fn includes_signed_transfers_and_applies_block_atomically() {
        let (mut ledger, alice) = fixture();
        let tx = SignedTransfer::sign([3; 32], "bob".into(), 40, 0, &alice).unwrap();
        let block = SignedBlock::new(1, 10, [0; 32], vec![tx]);
        block
            .validate_and_apply(1, 0, [0; 32], &mut ledger)
            .unwrap();
        assert_eq!(ledger.balance_of("bob"), 40);
        assert_eq!(ledger.balance_of(&account(&alice)), 60);
        assert_eq!(ledger.next_nonce(&account(&alice)), 1);
    }

    #[test]
    fn rejects_tampered_block_without_applying_transactions() {
        let (mut ledger, alice) = fixture();
        let tx = SignedTransfer::sign([3; 32], "bob".into(), 40, 0, &alice).unwrap();
        let mut block = SignedBlock::new(1, 10, [0; 32], vec![tx]);
        block.hash[0] ^= 1;
        assert_eq!(
            block.validate_and_apply(1, 0, [0; 32], &mut ledger),
            Err(SignedBlockError::InvalidHash)
        );
        assert_eq!(ledger.balance_of("bob"), 0);
        assert_eq!(ledger.balance_of(&account(&alice)), 100);
    }

    #[test]
    fn rejects_invalid_transaction_atomically() {
        let (mut ledger, alice) = fixture();
        let first = SignedTransfer::sign([3; 32], "bob".into(), 40, 0, &alice).unwrap();
        let invalid = SignedTransfer::sign([3; 32], "carol".into(), 70, 1, &alice).unwrap();
        let block = SignedBlock::new(1, 10, [0; 32], vec![first, invalid]);
        assert!(matches!(
            block.validate_and_apply(1, 0, [0; 32], &mut ledger),
            Err(SignedBlockError::Ledger(
                LedgerError::InsufficientBalance { .. }
            ))
        ));
        assert_eq!(ledger.balance_of("bob"), 0);
        assert_eq!(ledger.balance_of(&account(&alice)), 100);
        assert_eq!(ledger.next_nonce(&account(&alice)), 0);
    }

    #[test]
    fn rejects_wrong_parent_height_and_backwards_time() {
        let (mut ledger, _alice) = fixture();
        let block = SignedBlock::new(1, 10, [0; 32], vec![]);
        assert_eq!(
            block.validate_and_apply(2, 0, [0; 32], &mut ledger),
            Err(SignedBlockError::InvalidHeight)
        );
        assert_eq!(
            block.validate_and_apply(1, 11, [0; 32], &mut ledger),
            Err(SignedBlockError::TimestampWentBackwards)
        );
        assert_eq!(
            block.validate_and_apply(1, 0, [1; 32], &mut ledger),
            Err(SignedBlockError::WrongParent)
        );
    }
}
