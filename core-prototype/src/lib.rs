#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt;

const GENESIS_PARENT: &str = "NRM_LOCAL_GENESIS";
const BLOCK_HASH_DOMAIN: &[u8] = b"NRM-LOCAL-PROTOTYPE-BLOCK-V1\0";

/// A value allocation used only to initialize a local prototype chain.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GenesisAllocation {
    pub recipient: String,
    pub amount: u64,
}

/// The only supported post-genesis transaction is a simple value transfer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Transaction {
    Transfer {
        sender: String,
        recipient: String,
        amount: u64,
        nonce: u64,
    },
    GenesisAllocation {
        recipient: String,
        amount: u64,
    },
}

impl Transaction {
    fn validate_fields(&self) -> Result<(), ChainError> {
        match self {
            Self::Transfer {
                sender,
                recipient,
                amount,
                ..
            } => {
                if sender.trim().is_empty() || recipient.trim().is_empty() {
                    return Err(ChainError::InvalidTransaction(
                        "sender and recipient must be non-empty",
                    ));
                }
                if sender == recipient {
                    return Err(ChainError::InvalidTransaction(
                        "self-transfers are not supported",
                    ));
                }
                if *amount == 0 {
                    return Err(ChainError::InvalidTransaction(
                        "transfer amount must be positive",
                    ));
                }
            }
            Self::GenesisAllocation { recipient, amount } => {
                if recipient.trim().is_empty() {
                    return Err(ChainError::InvalidTransaction(
                        "genesis recipient must be non-empty",
                    ));
                }
                if *amount == 0 {
                    return Err(ChainError::InvalidTransaction(
                        "genesis allocation must be positive",
                    ));
                }
            }
        }
        Ok(())
    }

    fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Transfer {
                sender,
                recipient,
                amount,
                nonce,
            } => {
                out.push(1);
                push_string(out, sender);
                push_string(out, recipient);
                out.extend_from_slice(&amount.to_le_bytes());
                out.extend_from_slice(&nonce.to_le_bytes());
            }
            Self::GenesisAllocation { recipient, amount } => {
                out.push(0);
                push_string(out, recipient);
                out.extend_from_slice(&amount.to_le_bytes());
            }
        }
    }
}

/// One locally stored block. The `hash` field is a deterministic demo ID, not a secure hash.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Block {
    pub height: u64,
    pub timestamp: u64,
    pub previous_hash: String,
    pub transactions: Vec<Transaction>,
    pub hash: String,
}

impl Block {
    pub fn new(
        height: u64,
        timestamp: u64,
        previous_hash: String,
        transactions: Vec<Transaction>,
    ) -> Self {
        let mut block = Self {
            height,
            timestamp,
            previous_hash,
            transactions,
            hash: String::new(),
        };
        block.hash = block.recompute_hash();
        block
    }

    /// Recompute the fixed-format FNV-1a demo ID over all block fields except `hash`.
    ///
    /// This deliberately uses no dependencies. FNV-1a is not cryptographic and must not
    /// be used for security, proof of work, signatures, or production consensus.
    pub fn recompute_hash(&self) -> String {
        let mut encoded = Vec::new();
        encoded.extend_from_slice(BLOCK_HASH_DOMAIN);
        encoded.extend_from_slice(&self.height.to_le_bytes());
        encoded.extend_from_slice(&self.timestamp.to_le_bytes());
        push_string(&mut encoded, &self.previous_hash);
        encoded.extend_from_slice(&(self.transactions.len() as u64).to_le_bytes());
        for transaction in &self.transactions {
            transaction.encode_canonical(&mut encoded);
        }
        format!("{:016x}", fnv1a_64(&encoded))
    }

    pub fn has_valid_hash(&self) -> bool {
        self.hash == self.recompute_hash()
    }
}

/// In-memory chain and account state for local tests and learning only.
#[derive(Clone, Debug)]
pub struct Chain {
    blocks: Vec<Block>,
    state: AccountState,
}

#[derive(Clone, Debug, Default)]
struct AccountState {
    balances: HashMap<String, u64>,
    next_nonces: HashMap<String, u64>,
}

impl Chain {
    /// Create a genesis block with explicitly supplied, valueless local fixture balances.
    pub fn new(allocations: Vec<GenesisAllocation>) -> Result<Self, ChainError> {
        let mut recipients = HashSet::new();
        let mut transactions = Vec::with_capacity(allocations.len());
        let mut state = AccountState::default();

        for allocation in allocations {
            let transaction = Transaction::GenesisAllocation {
                recipient: allocation.recipient,
                amount: allocation.amount,
            };
            transaction.validate_fields()?;
            let Transaction::GenesisAllocation { recipient, amount } = &transaction else {
                unreachable!("constructed as a genesis allocation");
            };
            if !recipients.insert(recipient.clone()) {
                return Err(ChainError::InvalidTransaction(
                    "duplicate genesis recipient",
                ));
            }
            state.balances.insert(recipient.clone(), *amount);
            transactions.push(transaction);
        }

        let genesis = Block::new(0, 0, GENESIS_PARENT.to_owned(), transactions);
        Ok(Self {
            blocks: vec![genesis],
            state,
        })
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    pub fn tip(&self) -> &Block {
        self.blocks
            .last()
            .expect("a chain always contains its genesis block")
    }

    pub fn balance_of(&self, account: &str) -> u64 {
        self.state.balances.get(account).copied().unwrap_or(0)
    }

    pub fn next_nonce(&self, account: &str) -> u64 {
        self.state.next_nonces.get(account).copied().unwrap_or(0)
    }

    /// Construct a candidate block extending the current tip. It is not stored until appended.
    pub fn build_block(
        &self,
        timestamp: u64,
        transactions: Vec<Transaction>,
    ) -> Result<Block, ChainError> {
        let height = self
            .tip()
            .height
            .checked_add(1)
            .ok_or(ChainError::HeightOverflow)?;
        Ok(Block::new(
            height,
            timestamp,
            self.tip().hash.clone(),
            transactions,
        ))
    }

    /// Validate and append a candidate block atomically.
    pub fn append_block(&mut self, block: Block) -> Result<(), ChainError> {
        let state = self.validate_next_state(&block)?;
        self.blocks.push(block);
        self.state = state;
        Ok(())
    }

    /// Validate a candidate block without changing the chain.
    pub fn validate_next_block(&self, block: &Block) -> Result<(), ChainError> {
        self.validate_next_state(block).map(|_| ())
    }

    fn validate_next_state(&self, block: &Block) -> Result<AccountState, ChainError> {
        let expected_height = self
            .tip()
            .height
            .checked_add(1)
            .ok_or(ChainError::HeightOverflow)?;
        if block.height != expected_height {
            return Err(ChainError::InvalidBlock("unexpected block height"));
        }
        if block.previous_hash != self.tip().hash {
            return Err(ChainError::InvalidBlock(
                "previous hash does not match chain tip",
            ));
        }
        if block.timestamp < self.tip().timestamp {
            return Err(ChainError::InvalidBlock(
                "timestamp must not move backwards",
            ));
        }
        if !block.has_valid_hash() {
            return Err(ChainError::InvalidBlock(
                "block hash does not match contents",
            ));
        }

        let mut state = self.state.clone();
        for transaction in &block.transactions {
            transaction.validate_fields()?;
            match transaction {
                Transaction::Transfer {
                    sender,
                    recipient,
                    amount,
                    nonce,
                } => apply_transfer(&mut state, sender, recipient, *amount, *nonce)?,
                Transaction::GenesisAllocation { .. } => {
                    return Err(ChainError::InvalidTransaction(
                        "genesis allocations are only valid in genesis",
                    ));
                }
            }
        }
        Ok(state)
    }
}

fn apply_transfer(
    state: &mut AccountState,
    sender: &str,
    recipient: &str,
    amount: u64,
    nonce: u64,
) -> Result<(), ChainError> {
    let expected_nonce = state.next_nonces.get(sender).copied().unwrap_or(0);
    if nonce != expected_nonce {
        return Err(ChainError::InvalidNonce {
            account: sender.to_owned(),
            expected: expected_nonce,
            actual: nonce,
        });
    }
    let following_nonce = expected_nonce
        .checked_add(1)
        .ok_or(ChainError::NonceOverflow)?;
    let sender_balance = state.balances.get(sender).copied().unwrap_or(0);
    if sender_balance < amount {
        return Err(ChainError::InsufficientBalance {
            account: sender.to_owned(),
            available: sender_balance,
            required: amount,
        });
    }
    let recipient_balance = state.balances.get(recipient).copied().unwrap_or(0);
    let following_recipient_balance = recipient_balance
        .checked_add(amount)
        .ok_or(ChainError::BalanceOverflow)?;

    state
        .balances
        .insert(sender.to_owned(), sender_balance - amount);
    state
        .balances
        .insert(recipient.to_owned(), following_recipient_balance);
    state.next_nonces.insert(sender.to_owned(), following_nonce);
    Ok(())
}

fn push_string(out: &mut Vec<u8>, value: &str) {
    out.extend_from_slice(&(value.len() as u64).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x00000100000001b3);
    }
    hash
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChainError {
    InvalidTransaction(&'static str),
    InvalidBlock(&'static str),
    InvalidNonce {
        account: String,
        expected: u64,
        actual: u64,
    },
    InsufficientBalance {
        account: String,
        available: u64,
        required: u64,
    },
    BalanceOverflow,
    NonceOverflow,
    HeightOverflow,
}

impl fmt::Display for ChainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTransaction(reason) => write!(f, "invalid transaction: {reason}"),
            Self::InvalidBlock(reason) => write!(f, "invalid block: {reason}"),
            Self::InvalidNonce {
                account,
                expected,
                actual,
            } => write!(
                f,
                "invalid nonce for {account}: expected {expected}, got {actual}"
            ),
            Self::InsufficientBalance {
                account,
                available,
                required,
            } => write!(
                f,
                "insufficient balance for {account}: available {available}, required {required}"
            ),
            Self::BalanceOverflow => write!(f, "recipient balance overflow"),
            Self::NonceOverflow => write!(f, "account nonce overflow"),
            Self::HeightOverflow => write!(f, "block height overflow"),
        }
    }
}

impl Error for ChainError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain() -> Chain {
        Chain::new(vec![GenesisAllocation {
            recipient: "alice".to_owned(),
            amount: 100,
        }])
        .expect("valid genesis fixture")
    }

    fn transfer(sender: &str, recipient: &str, amount: u64, nonce: u64) -> Transaction {
        Transaction::Transfer {
            sender: sender.to_owned(),
            recipient: recipient.to_owned(),
            amount,
            nonce,
        }
    }

    #[test]
    fn creates_genesis_and_appends_valid_block() {
        let mut chain = chain();
        let block = chain
            .build_block(1, vec![transfer("alice", "bob", 30, 0)])
            .expect("candidate block");

        chain.append_block(block.clone()).expect("valid block");

        assert_eq!(chain.blocks().len(), 2);
        assert_eq!(chain.blocks()[0].height, 0);
        assert!(chain.blocks()[0].has_valid_hash());
        assert_eq!(chain.tip(), &block);
        assert_eq!(chain.balance_of("alice"), 70);
        assert_eq!(chain.balance_of("bob"), 30);
        assert_eq!(chain.next_nonce("alice"), 1);
    }

    #[test]
    fn block_hash_is_deterministic_and_covers_contents() {
        let first = Block::new(1, 7, "parent".to_owned(), vec![transfer("a", "b", 3, 0)]);
        let same = Block::new(1, 7, "parent".to_owned(), vec![transfer("a", "b", 3, 0)]);
        let changed = Block::new(1, 7, "parent".to_owned(), vec![transfer("a", "b", 4, 0)]);

        assert_eq!(first.hash, same.hash);
        assert_ne!(first.hash, changed.hash);
        assert!(first.has_valid_hash());
    }

    #[test]
    fn rejects_tampered_block_hash_without_mutating_chain() {
        let mut chain = chain();
        let mut block = chain
            .build_block(1, vec![transfer("alice", "bob", 10, 0)])
            .expect("candidate block");
        block.transactions[0] = transfer("alice", "bob", 11, 0);

        assert_eq!(
            chain.append_block(block),
            Err(ChainError::InvalidBlock(
                "block hash does not match contents"
            ))
        );
        assert_eq!(chain.blocks().len(), 1);
        assert_eq!(chain.balance_of("alice"), 100);
    }

    #[test]
    fn rejects_wrong_height_parent_and_backwards_timestamp() {
        let current_chain = chain();
        let valid = current_chain
            .build_block(1, vec![transfer("alice", "bob", 1, 0)])
            .expect("candidate block");

        let wrong_height = Block::new(
            2,
            valid.timestamp,
            valid.previous_hash.clone(),
            valid.transactions.clone(),
        );
        assert_eq!(
            current_chain.validate_next_block(&wrong_height),
            Err(ChainError::InvalidBlock("unexpected block height"))
        );

        let wrong_parent = Block::new(
            valid.height,
            valid.timestamp,
            "not-the-tip".to_owned(),
            valid.transactions.clone(),
        );
        assert_eq!(
            current_chain.validate_next_block(&wrong_parent),
            Err(ChainError::InvalidBlock(
                "previous hash does not match chain tip"
            ))
        );

        let mut later_chain = chain();
        later_chain
            .append_block(
                later_chain
                    .build_block(5, vec![])
                    .expect("empty candidate block"),
            )
            .expect("valid empty block");
        let backwards = later_chain
            .build_block(4, vec![])
            .expect("candidate with earlier timestamp");
        assert_eq!(
            later_chain.validate_next_block(&backwards),
            Err(ChainError::InvalidBlock(
                "timestamp must not move backwards"
            ))
        );
    }

    #[test]
    fn rejects_invalid_transfer_fields() {
        for transaction in [
            transfer("", "bob", 1, 0),
            transfer("alice", " ", 1, 0),
            transfer("alice", "bob", 0, 0),
            transfer("alice", "alice", 1, 0),
        ] {
            let mut chain = chain();
            let block = chain
                .build_block(1, vec![transaction])
                .expect("candidate block");
            assert!(matches!(
                chain.append_block(block),
                Err(ChainError::InvalidTransaction(_))
            ));
            assert_eq!(chain.blocks().len(), 1);
        }
    }

    #[test]
    fn rejects_insufficient_balance_and_invalid_nonce() {
        let mut chain = chain();
        let overspend = chain
            .build_block(1, vec![transfer("alice", "bob", 101, 0)])
            .expect("candidate block");
        assert!(matches!(
            chain.append_block(overspend),
            Err(ChainError::InsufficientBalance { .. })
        ));

        let wrong_nonce = chain
            .build_block(1, vec![transfer("alice", "bob", 1, 1)])
            .expect("candidate block");
        assert!(matches!(
            chain.append_block(wrong_nonce),
            Err(ChainError::InvalidNonce {
                expected: 0,
                actual: 1,
                ..
            })
        ));
        assert_eq!(chain.balance_of("alice"), 100);
        assert_eq!(chain.blocks().len(), 1);
    }

    #[test]
    fn block_application_is_atomic_if_later_transaction_fails() {
        let mut chain = chain();
        let block = chain
            .build_block(
                1,
                vec![
                    transfer("alice", "bob", 20, 0),
                    transfer("alice", "carol", 1, 0),
                ],
            )
            .expect("candidate block");

        assert!(matches!(
            chain.append_block(block),
            Err(ChainError::InvalidNonce { .. })
        ));
        assert_eq!(chain.blocks().len(), 1);
        assert_eq!(chain.balance_of("alice"), 100);
        assert_eq!(chain.balance_of("bob"), 0);
        assert_eq!(chain.next_nonce("alice"), 0);
    }

    #[test]
    fn rejects_duplicate_and_invalid_genesis_allocations() {
        assert_eq!(
            Chain::new(vec![
                GenesisAllocation {
                    recipient: "alice".to_owned(),
                    amount: 1,
                },
                GenesisAllocation {
                    recipient: "alice".to_owned(),
                    amount: 2,
                },
            ])
            .unwrap_err(),
            ChainError::InvalidTransaction("duplicate genesis recipient")
        );
        assert!(Chain::new(vec![GenesisAllocation {
            recipient: "alice".to_owned(),
            amount: 0,
        }])
        .is_err());
    }

    #[test]
    fn rejects_genesis_allocation_after_genesis() {
        let mut chain = chain();
        let block = chain
            .build_block(
                1,
                vec![Transaction::GenesisAllocation {
                    recipient: "bob".to_owned(),
                    amount: 20,
                }],
            )
            .expect("candidate block");

        assert_eq!(
            chain.append_block(block),
            Err(ChainError::InvalidTransaction(
                "genesis allocations are only valid in genesis"
            ))
        );
    }

    #[test]
    fn rejects_balance_overflow() {
        let mut chain = Chain::new(vec![
            GenesisAllocation {
                recipient: "alice".to_owned(),
                amount: 1,
            },
            GenesisAllocation {
                recipient: "bob".to_owned(),
                amount: u64::MAX,
            },
        ])
        .expect("valid genesis fixture");
        let block = chain
            .build_block(1, vec![transfer("alice", "bob", 1, 0)])
            .expect("candidate block");

        assert_eq!(chain.append_block(block), Err(ChainError::BalanceOverflow));
        assert_eq!(chain.balance_of("alice"), 1);
        assert_eq!(chain.balance_of("bob"), u64::MAX);
    }
}
