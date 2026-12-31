#![forbid(unsafe_code)]

//! Local block proposal queue for the signed-ledger prototype.
//! This crate does not implement leader election, validator consensus or networking.

use black_chain_transaction_crypto::SignedTransfer;
use nrm_core_prototype::signed_ledger::{LedgerError, SignedBlock, SignedBlockError, SignedLedger};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProducerError {
    QueueFull,
    DuplicateTransaction,
    EmptyQueue,
    InvalidConfiguration,
    Block(SignedBlockError),
}

#[derive(Clone, Debug)]
pub struct BlockProducer {
    pending: Vec<SignedTransfer>,
    max_pending: usize,
    max_transactions_per_block: usize,
}

impl BlockProducer {
    pub fn new(
        max_pending: usize,
        max_transactions_per_block: usize,
    ) -> Result<Self, ProducerError> {
        if max_pending == 0
            || max_transactions_per_block == 0
            || max_transactions_per_block > max_pending
        {
            return Err(ProducerError::InvalidConfiguration);
        }
        Ok(Self {
            pending: Vec::new(),
            max_pending,
            max_transactions_per_block,
        })
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Queue a signed transaction. Signature/state checks occur when proposing a block.
    pub fn submit(&mut self, transaction: SignedTransfer) -> Result<(), ProducerError> {
        if self.pending.iter().any(|existing| existing == &transaction) {
            return Err(ProducerError::DuplicateTransaction);
        }
        if self.pending.len() >= self.max_pending {
            return Err(ProducerError::QueueFull);
        }
        self.pending.push(transaction);
        Ok(())
    }

    /// Build and fully validate a candidate against a cloned ledger without mutating live state.
    pub fn propose(
        &self,
        height: u64,
        timestamp: u64,
        previous_timestamp: u64,
        previous_hash: [u8; 32],
        ledger: &SignedLedger,
    ) -> Result<SignedBlock, ProducerError> {
        if self.pending.is_empty() {
            return Err(ProducerError::EmptyQueue);
        }
        let transactions = self
            .pending
            .iter()
            .take(self.max_transactions_per_block)
            .cloned()
            .collect();
        let block = SignedBlock::new(height, timestamp, previous_hash, transactions);
        let mut trial_ledger = ledger.clone();
        block
            .validate_and_apply(height, previous_timestamp, previous_hash, &mut trial_ledger)
            .map_err(ProducerError::Block)?;
        Ok(block)
    }

    /// Commit a previously proposed or received block, then remove its included
    /// transactions from the queue. The caller supplies the authoritative parent metadata.
    pub fn commit(
        &mut self,
        block: &SignedBlock,
        expected_height: u64,
        previous_timestamp: u64,
        expected_parent: [u8; 32],
        ledger: &mut SignedLedger,
    ) -> Result<(), ProducerError> {
        block
            .validate_and_apply(expected_height, previous_timestamp, expected_parent, ledger)
            .map_err(ProducerError::Block)?;
        self.pending
            .retain(|pending| !block.transactions.contains(pending));
        Ok(())
    }
}

impl From<LedgerError> for ProducerError {
    fn from(error: LedgerError) -> Self {
        ProducerError::Block(SignedBlockError::Ledger(error))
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

    fn fixture() -> (SignedLedger, SigningKey) {
        let alice = key(42);
        let ledger = SignedLedger::new([3; 32], vec![(account(&alice), 100)]).unwrap();
        (ledger, alice)
    }

    #[test]
    fn proposes_and_commits_signed_transactions() {
        let (mut ledger, alice) = fixture();
        let mut producer = BlockProducer::new(10, 5).unwrap();
        let tx = SignedTransfer::sign([3; 32], "bob".into(), 25, 0, &alice).unwrap();
        producer.submit(tx).unwrap();

        let block = producer.propose(1, 10, 0, [0; 32], &ledger).unwrap();
        assert_eq!(ledger.balance_of("bob"), 0);
        producer.commit(&block, 1, 0, [0; 32], &mut ledger).unwrap();

        assert_eq!(ledger.balance_of("bob"), 25);
        assert_eq!(ledger.balance_of(&account(&alice)), 75);
        assert!(producer.is_empty());
    }

    #[test]
    fn rejects_duplicate_and_full_queue() {
        let (_ledger, alice) = fixture();
        let tx = SignedTransfer::sign([3; 32], "bob".into(), 10, 0, &alice).unwrap();
        let mut producer = BlockProducer::new(1, 1).unwrap();
        producer.submit(tx.clone()).unwrap();
        assert_eq!(
            producer.submit(tx),
            Err(ProducerError::DuplicateTransaction)
        );
        let other = SignedTransfer::sign([3; 32], "carol".into(), 10, 0, &alice).unwrap();
        assert_eq!(producer.submit(other), Err(ProducerError::QueueFull));
    }

    #[test]
    fn invalid_pending_transaction_cannot_change_live_ledger() {
        let (mut ledger, alice) = fixture();
        let mut producer = BlockProducer::new(10, 5).unwrap();
        let tx = SignedTransfer::sign([8; 32], "bob".into(), 10, 0, &alice).unwrap();
        producer.submit(tx).unwrap();
        assert!(producer.propose(1, 10, 0, [0; 32], &ledger).is_err());
        assert_eq!(ledger.balance_of(&account(&alice)), 100);
        assert_eq!(ledger.balance_of("bob"), 0);
    }

    #[test]
    fn respects_block_transaction_limit_and_leaves_remainder_queued() {
        let (mut ledger, alice) = fixture();
        let mut producer = BlockProducer::new(10, 1).unwrap();
        producer
            .submit(SignedTransfer::sign([3; 32], "bob".into(), 10, 0, &alice).unwrap())
            .unwrap();
        // The second transfer is valid only after the first and remains queued.
        producer
            .submit(SignedTransfer::sign([3; 32], "carol".into(), 15, 1, &alice).unwrap())
            .unwrap();

        let first = producer.propose(1, 10, 0, [0; 32], &ledger).unwrap();
        assert_eq!(first.transactions.len(), 1);
        producer.commit(&first, 1, 0, [0; 32], &mut ledger).unwrap();
        assert_eq!(producer.pending_len(), 1);

        let second = producer.propose(2, 11, 10, first.hash, &ledger).unwrap();
        producer
            .commit(&second, 2, 10, first.hash, &mut ledger)
            .unwrap();
        assert_eq!(ledger.balance_of("bob"), 10);
        assert_eq!(ledger.balance_of("carol"), 15);
        assert!(producer.is_empty());
    }

    #[test]
    fn failed_commit_keeps_pending_transactions_and_state() {
        let (mut ledger, alice) = fixture();
        let mut producer = BlockProducer::new(10, 5).unwrap();
        producer
            .submit(SignedTransfer::sign([3; 32], "bob".into(), 10, 0, &alice).unwrap())
            .unwrap();
        let block = producer.propose(1, 10, 0, [0; 32], &ledger).unwrap();
        assert!(producer.commit(&block, 1, 0, [1; 32], &mut ledger).is_err());
        assert_eq!(ledger.balance_of("bob"), 0);
        assert_eq!(producer.pending_len(), 1);
    }
}
