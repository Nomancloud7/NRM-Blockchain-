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
