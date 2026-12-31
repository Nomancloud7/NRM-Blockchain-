#![forbid(unsafe_code)]

//! Versioned, atomic JSON snapshot storage for the local chain prototype.
//! This is single-process local storage, not a distributed database.

use std::error::Error;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use nrm_core_prototype::{Block, Chain, ChainError, GenesisAllocation, Transaction};
use serde::{Deserialize, Serialize};

const FORMAT_VERSION: u32 = 1;
const MAX_STORE_BYTES: u64 = 64 * 1024 * 1024;
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
    Json(serde_json::Error),
    UnsupportedVersion(u32),
    StoreTooLarge,
    EmptyChain,
    InvalidChain(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "storage I/O error: {error}"),
            Self::Json(error) => write!(f, "invalid storage JSON: {error}"),
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported storage format version: {version}")
            }
            Self::StoreTooLarge => write!(f, "storage file exceeds the 64 MiB limit"),
            Self::EmptyChain => write!(f, "stored chain has no genesis block"),
            Self::InvalidChain(reason) => write!(f, "stored chain is invalid: {reason}"),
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
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredChain {
    format_version: u32,
    blocks: Vec<StoredBlock>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct StoredBlock {
    height: u64,
    timestamp: u64,
    previous_hash: String,
    transactions: Vec<StoredTransaction>,
    hash: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum StoredTransaction {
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

impl From<&Transaction> for StoredTransaction {
    fn from(transaction: &Transaction) -> Self {
        match transaction {
            Transaction::Transfer {
                sender,
                recipient,
                amount,
                nonce,
            } => Self::Transfer {
                sender: sender.clone(),
                recipient: recipient.clone(),
                amount: *amount,
                nonce: *nonce,
            },
            Transaction::GenesisAllocation { recipient, amount } => Self::GenesisAllocation {
                recipient: recipient.clone(),
                amount: *amount,
            },
        }
    }
}

impl From<&Block> for StoredBlock {
    fn from(block: &Block) -> Self {
        Self {
            height: block.height,
            timestamp: block.timestamp,
            previous_hash: block.previous_hash.clone(),
            transactions: block
                .transactions
                .iter()
                .map(StoredTransaction::from)
                .collect(),
            hash: block.hash.clone(),
        }
    }
}

impl StoredBlock {
    fn into_block(self) -> Block {
        let transactions = self
            .transactions
            .into_iter()
            .map(|transaction| match transaction {
                StoredTransaction::Transfer {
                    sender,
                    recipient,
                    amount,
                    nonce,
                } => Transaction::Transfer {
                    sender,
                    recipient,
                    amount,
                    nonce,
                },
                StoredTransaction::GenesisAllocation { recipient, amount } => {
                    Transaction::GenesisAllocation { recipient, amount }
                }
            })
            .collect();

        Block {
            height: self.height,
            timestamp: self.timestamp,
            previous_hash: self.previous_hash,
            transactions,
            hash: self.hash,
        }
    }
}

/// Save a verified chain as a versioned JSON snapshot using a same-directory rename.
///
/// The temporary file is created exclusively and synced before replacement. The parent
/// directory must already exist. This API is intended for one local writer at a time.
pub fn save_chain(path: impl AsRef<Path>, chain: &Chain) -> Result<(), StoreError> {
    chain
        .verify_integrity()
        .map_err(|error: ChainError| StoreError::InvalidChain(error.to_string()))?;

    let snapshot = StoredChain {
        format_version: FORMAT_VERSION,
        blocks: chain.blocks().iter().map(StoredBlock::from).collect(),
    };
    let bytes = serde_json::to_vec(&snapshot)?;
    if bytes.len() as u64 > MAX_STORE_BYTES {
        return Err(StoreError::StoreTooLarge);
    }

    let path = path.as_ref();
    let temporary = temporary_path(path);
    let write_result = (|| -> Result<(), StoreError> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        Ok(())
    })();

    if write_result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    write_result
}

/// Load a snapshot and replay every block through the core validator before returning it.
pub fn load_chain(path: impl AsRef<Path>) -> Result<Chain, StoreError> {
    let path = path.as_ref();
    let metadata = fs::metadata(path)?;
    if metadata.len() > MAX_STORE_BYTES {
        return Err(StoreError::StoreTooLarge);
    }

    let mut file = OpenOptions::new().read(true).open(path)?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_STORE_BYTES {
        return Err(StoreError::StoreTooLarge);
    }

    let stored: StoredChain = serde_json::from_slice(&bytes)?;
    if stored.format_version != FORMAT_VERSION {
        return Err(StoreError::UnsupportedVersion(stored.format_version));
    }
    let mut blocks = stored.blocks.into_iter();
    let stored_genesis = blocks.next().ok_or(StoreError::EmptyChain)?;
    let genesis = stored_genesis.clone().into_block();

    let allocations = genesis
        .transactions
        .iter()
        .map(|transaction| match transaction {
            Transaction::GenesisAllocation { recipient, amount } => Ok(GenesisAllocation {
                recipient: recipient.clone(),
                amount: *amount,
            }),
            Transaction::Transfer { .. } => Err(StoreError::InvalidChain(
                "genesis contains a transfer transaction".to_owned(),
            )),
        })
        .collect::<Result<Vec<_>, _>>()?;

    let mut chain =
        Chain::new(allocations).map_err(|error| StoreError::InvalidChain(error.to_string()))?;
    if chain.blocks().first() != Some(&genesis) {
        return Err(StoreError::InvalidChain(
            "genesis block hash or canonical contents do not match".to_owned(),
        ));
    }

    for stored_block in blocks {
        chain
            .append_block(stored_block.into_block())
            .map_err(|error| StoreError::InvalidChain(error.to_string()))?;
    }
    chain
        .verify_integrity()
        .map_err(|error| StoreError::InvalidChain(error.to_string()))?;
    Ok(chain)
}

fn temporary_path(path: &Path) -> PathBuf {
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let suffix = format!("tmp-{}-{sequence}", std::process::id());
    path.with_extension(suffix)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn test_path() -> PathBuf {
        let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "nrm-block-store-{}-{sequence}.json",
            std::process::id()
        ))
    }

    fn sample_chain() -> Chain {
        let mut chain = Chain::new(vec![GenesisAllocation {
            recipient: "alice".to_owned(),
            amount: 100,
        }])
        .unwrap();
        let block = chain
            .build_block(
                1,
                vec![Transaction::Transfer {
                    sender: "alice".to_owned(),
                    recipient: "bob".to_owned(),
                    amount: 25,
                    nonce: 0,
                }],
            )
            .unwrap();
        chain.append_block(block).unwrap();
        chain
    }

    #[test]
    fn saves_and_reloads_chain_with_verified_state() {
        let path = test_path();
        let original = sample_chain();
        save_chain(&path, &original).unwrap();
        let loaded = load_chain(&path).unwrap();

        assert_eq!(loaded.blocks(), original.blocks());
        assert_eq!(loaded.balance_of("alice"), 75);
        assert_eq!(loaded.balance_of("bob"), 25);
        assert_eq!(loaded.next_nonce("alice"), 1);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rejects_tampered_block_contents() {
        let path = test_path();
        save_chain(&path, &sample_chain()).unwrap();
        let mut stored: StoredChain = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        stored.blocks[1].transactions[0] = StoredTransaction::Transfer {
            sender: "alice".to_owned(),
            recipient: "bob".to_owned(),
            amount: 26,
            nonce: 0,
        };
        fs::write(&path, serde_json::to_vec(&stored).unwrap()).unwrap();

        assert!(matches!(
            load_chain(&path),
            Err(StoreError::InvalidChain(_))
        ));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rejects_unknown_format_version() {
        let path = test_path();
        let mut stored: StoredChain = serde_json::from_slice(
            &serde_json::to_vec(&StoredChain {
                format_version: FORMAT_VERSION,
                blocks: sample_chain()
                    .blocks()
                    .iter()
                    .map(StoredBlock::from)
                    .collect(),
            })
            .unwrap(),
        )
        .unwrap();
        stored.format_version = FORMAT_VERSION + 1;
        fs::write(&path, serde_json::to_vec(&stored).unwrap()).unwrap();

        assert!(matches!(
            load_chain(&path),
            Err(StoreError::UnsupportedVersion(2))
        ));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rejects_empty_snapshot() {
        let path = test_path();
        let stored = StoredChain {
            format_version: FORMAT_VERSION,
            blocks: Vec::new(),
        };
        fs::write(&path, serde_json::to_vec(&stored).unwrap()).unwrap();

        assert!(matches!(load_chain(&path), Err(StoreError::EmptyChain)));
        fs::remove_file(path).unwrap();
    }
}
