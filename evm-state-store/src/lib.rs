#![forbid(unsafe_code)]
//! Durable local EVM state snapshot prototype.
//! This is not yet connected to revm or NRM block acceptance.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    error::Error,
    fmt,
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const VERSION: u32 = 1;
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_BLOCKS: usize = 1_000_000;
static TEMP: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Version(u32),
    TooLarge,
    Exists,
    Invalid(String),
    WrongHeight,
    WrongParent,
    Limit,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O: {e}"),
            Self::Json(e) => write!(f, "JSON: {e}"),
            Self::Version(v) => write!(f, "unsupported state version {v}"),
            Self::TooLarge => f.write_str("snapshot exceeds 64 MiB"),
            Self::Exists => f.write_str("snapshot already exists"),
            Self::Invalid(s) => write!(f, "invalid state: {s}"),
            Self::WrongHeight => f.write_str("unexpected block height"),
            Self::WrongParent => f.write_str("parent hash mismatch"),
            Self::Limit => f.write_str("state item limit exceeded"),
        }
    }
}

impl Error for StoreError {}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountRecord {
    pub balance: String,
    pub nonce: u64,
    pub code_hash: String,
    pub storage: BTreeMap<String, String>,
}

impl AccountRecord {
    fn validate(&self) -> Result<(), StoreError> {
        word(&self.balance)?;
        word(&self.code_hash)?;
        if self.storage.len() > 1_000_000 {
            return Err(StoreError::Limit);
        }
        for (k, v) in &self.storage {
            word(k)?;
            word(v)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateChanges {
    pub accounts: BTreeMap<String, Option<AccountRecord>>,
    pub code: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    version: u32,
    chain_id: String,
    height: u64,
    tip: String,
    accounts: BTreeMap<String, AccountRecord>,
    code: BTreeMap<String, String>,
    blocks: BTreeMap<u64, String>,
}

pub struct EvmStateStore {
    path: PathBuf,
    state: Snapshot,
}

impl EvmStateStore {
    pub fn create(path: impl AsRef<Path>, chain_id: String) -> Result<Self, StoreError> {
        word(&chain_id)?;
        let path = path.as_ref().to_path_buf();
        if path.exists() {
            return Err(StoreError::Exists);
        }
        let state = Snapshot {
            version: VERSION,
            chain_id,
            height: 0,
            tip: format!("0x{}", "00".repeat(32)),
            accounts: BTreeMap::new(),
            code: BTreeMap::new(),
            blocks: BTreeMap::new(),
        };
        let store = Self { path, state };
        store.persist(&store.state)?;
        Ok(store)
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let path = path.as_ref().to_path_buf();
        if fs::metadata(&path)?.len() > MAX_BYTES {
            return Err(StoreError::TooLarge);
        }
        let mut bytes = Vec::new();
        OpenOptions::new()
            .read(true)
            .open(&path)?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(StoreError::TooLarge);
        }
        let state: Snapshot = serde_json::from_slice(&bytes)?;
        validate(&state)?;
        Ok(Self { path, state })
    }

    pub fn height(&self) -> u64 {
        self.state.height
    }

    pub fn chain_id(&self) -> &str {
        &self.state.chain_id
    }

    pub fn tip_hash(&self) -> &str {
        &self.state.tip
    }

    pub fn account(&self, address: &str) -> Option<&AccountRecord> {
        self.state.accounts.get(address)
    }

    pub fn code(&self, hash: &str) -> Option<&str> {
        self.state.code.get(hash).map(String::as_str)
    }

    /// Return a stored storage word for an account, if present.
    pub fn storage(&self, address: &str, key: &str) -> Option<&str> {
        self.state\n            .accounts\n            .get(address)?\n            .storage\n            .get(key)\n            .map(String::as_str)
    }

    /// Return a canonical block hash by height. Height zero is the genesis parent hash.
    pub fn block_hash(&self, height: u64) -> Option<&str> {
        if height == 0 {
            Some("0x0000000000000000000000000000000000000000000000000000000000000000")
        } else {
            self.state.blocks.get(&height).map(String::as_str)
        }
    }

    /// Persist state changes for the next already-validated NRM block.
    /// EVM execution and consensus validation are the caller's responsibility.
    pub fn commit_block(
        &mut self,
        height: u64,
        parent: &str,
        hash: &str,
        changes: StateChanges,
    ) -> Result<(), StoreError> {
        if height != self.state.height.checked_add(1).ok_or(StoreError::Limit)? {
            return Err(StoreError::WrongHeight);
        }
        if parent != self.state.tip {
            return Err(StoreError::WrongParent);
        }
        word(hash)?;
        if self.state.blocks.len() >= MAX_BLOCKS {
            return Err(StoreError::Limit);
        }
        let mut next = self.state.clone();
        for (address, account) in changes.accounts {
            address20(&address)?;
            match account {
                Some(a) => {
                    a.validate()?;
                    next.accounts.insert(address, a);
                }
                None => {
                    next.accounts.remove(&address);
                }
            }
        }
        for (code_hash, bytes) in changes.code {
            word(&code_hash)?;
            hex_bytes(&bytes)?;
            next.code.insert(code_hash, bytes);
        }
        next.height = height;
        next.tip = hash.to_owned();
        next.blocks.insert(height, hash.to_owned());
        validate(&next)?;
        self.persist(&next)?;
        self.state = next;
        Ok(())
    }

    fn persist(&self, state: &Snapshot) -> Result<(), StoreError> {
        let bytes = serde_json::to_vec(state)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(StoreError::TooLarge);
        }
        let name = self
            .path
            .file_name()
            .ok_or_else(|| StoreError::Invalid("empty path".into()))?
            .to_string_lossy();
        let n = TEMP.fetch_add(1, Ordering::Relaxed);
        let tmp = self
            .path
            .with_file_name(format!(".{name}.tmp-{}-{n}", std::process::id()));
        let result = (|| -> Result<(), StoreError> {
            let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
            drop(f);
            fs::rename(&tmp, &self.path)?;
            if let Some(p) = self.path.parent() {
                if let Ok(d) = OpenOptions::new().read(true).open(p) {
                    let _ = d.sync_all();
                }
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

fn validate(s: &Snapshot) -> Result<(), StoreError> {
    if s.version != VERSION {
        return Err(StoreError::Version(s.version));
    }
    word(&s.chain_id)?;
    word(&s.tip)?;
    if s.blocks.len() > MAX_BLOCKS {
        return Err(StoreError::Invalid("block index/height mismatch".into()));
    }
    for (expected_height, (actual_height, hash)) in s.blocks.iter().enumerate() {
        let expected_height = expected_height as u64 + 1;
        if *actual_height != expected_height {
            return Err(StoreError::Invalid("non-contiguous block index".into()));
        }
        word(hash)?;
    }
    if s.blocks.len() as u64 != s.height {
        return Err(StoreError::Invalid("block index/height mismatch".into()));
    }
    let expected = if s.height == 0 {
        format!("0x{}", "00".repeat(32))
    } else {
        s.blocks
            .get(&s.height)
            .ok_or_else(|| StoreError::Invalid("tip missing".into()))?
            .clone()
    };
    if expected != s.tip {
        return Err(StoreError::Invalid("tip mismatch".into()));
    }
    for (a, v) in &s.accounts {
        address20(a)?;
        v.validate()?;
    }
    for (h, b) in &s.code {
        word(h)?;
        hex_bytes(b)?;
    }
    for (expected_height, (actual_height, hash)) in s.blocks.iter().enumerate() {
        let expected_height = expected_height as u64 + 1;
        if *actual_height != expected_height {
            return Err(StoreError::Invalid("non-contiguous block index".into()));
        }
        word(hash)?;
    }
    Ok(())
}

fn word(s: &str) -> Result<(), StoreError> {
    if s.len() != 66 || !s.starts_with("0x") || !lower_hex(&s[2..]) {
        return Err(StoreError::Invalid("expected 32-byte lowercase hex".into()));
    }
    Ok(())
}

fn address20(s: &str) -> Result<(), StoreError> {
    if s.len() != 42 || !s.starts_with("0x") || !lower_hex(&s[2..]) {
        return Err(StoreError::Invalid(
            "expected 20-byte lowercase address".into(),
        ));
    }
    Ok(())
}

fn hex_bytes(s: &str) -> Result<(), StoreError> {
    if !s.starts_with("0x") || s.len() % 2 != 0 || !lower_hex(&s[2..]) || (s.len() - 2) / 2 > 24_576
    {
        return Err(StoreError::Invalid(
            "invalid or oversized bytecode hex".into(),
        ));
    }
    Ok(())
}

fn lower_hex(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        env, fs,
        sync::atomic::{AtomicU64, Ordering},
    };

    static N: AtomicU64 = AtomicU64::new(0);

    fn path() -> PathBuf {
        env::temp_dir().join(format!(
            "nrm-evm-{}-{}.json",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn w(c: char) -> String {
        format!("0x{}", c.to_string().repeat(64))
    }

    fn addr() -> String {
        format!("0x{}", "ab".repeat(20))
    }

    fn account() -> AccountRecord {
        AccountRecord {
            balance: w('0'),
            nonce: 7,
            code_hash: w('1'),
            storage: BTreeMap::from([(w('2'), w('3'))]),
        }
    }

    #[test]
    fn persists_and_reloads_account_code_storage() {
        let p = path();
        let mut s = EvmStateStore::create(&p, w('a')).unwrap();
        let parent = s.tip_hash().to_owned();
        let mut c = StateChanges::default();
        c.accounts.insert(addr(), Some(account()));
        c.code.insert(w('1'), "0x6001600055".into());
        s.commit_block(1, &parent, &w('b'), c).unwrap();
        drop(s);
        let s = EvmStateStore::open(&p).unwrap();
        assert_eq!(s.height(), 1);
        assert_eq!(s.account(&addr()).unwrap().nonce, 7);
        assert_eq!(
            s.account(&addr()).unwrap().storage.get(&w('2')),
            Some(&w('3'))
        );
        assert_eq!(s.code(&w('1')), Some("0x6001600055"));
        fs::remove_file(p).unwrap();
    }

    #[test]
    fn rejects_bad_height_parent_and_address_without_mutation() {
        let p = path();
        let mut s = EvmStateStore::create(&p, w('a')).unwrap();
        let parent = s.tip_hash().to_owned();
        assert!(matches!(
            s.commit_block(2, &parent, &w('b'), StateChanges::default()),
            Err(StoreError::WrongHeight)
        ));
        assert!(matches!(
            s.commit_block(1, &w('f'), &w('b'), StateChanges::default()),
            Err(StoreError::WrongParent)
        ));
        let mut c = StateChanges::default();
        c.accounts.insert("0x12".into(), Some(account()));
        assert!(s.commit_block(1, &parent, &w('b'), c).is_err());
        assert_eq!(s.height(), 0);
        drop(s);
        assert_eq!(EvmStateStore::open(&p).unwrap().height(), 0);
        fs::remove_file(p).unwrap();
    }

    #[test]
    fn rejects_non_contiguous_block_index() {
        let p = path();
        let mut store = EvmStateStore::create(&p, w('a')).unwrap();
        let parent = store.tip_hash().to_owned();
        store
            .commit_block(1, &parent, &w('b'), StateChanges::default())
            .unwrap();
        drop(store);

        let mut snapshot: Snapshot = serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();
        let hash = snapshot.blocks.remove(&1).unwrap();
        snapshot.blocks.insert(2, hash);
        fs::write(&p, serde_json::to_vec(&snapshot).unwrap()).unwrap();

        assert!(matches!(
            EvmStateStore::open(&p),
            Err(StoreError::Invalid(message)) if message == "non-contiguous block index"
        ));
        fs::remove_file(p).unwrap();
    }

    #[test]
    fn rejects_unsupported_version() {
        let p = path();
        drop(EvmStateStore::create(&p, w('a')).unwrap());
        let mut v: Snapshot = serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();
        v.version += 1;
        fs::write(&p, serde_json::to_vec(&v).unwrap()).unwrap();
        assert!(matches!(
            EvmStateStore::open(&p),
            Err(StoreError::Version(2))
        ));
        fs::remove_file(p).unwrap();
    }
    #[test]
    fn exposes_storage_and_block_hash_reads() {
        let p = path();
        let mut store = EvmStateStore::create(&p, w('a')).unwrap();
        let parent = store.tip_hash().to_owned();
        let mut changes = StateChanges::default();
        changes.accounts.insert(addr(), Some(account()));
        store.commit_block(1, &parent, &w('b'), changes).unwrap();

        assert_eq!(store.storage(&addr(), &w('2')), Some(w('3')).as_deref());
        assert_eq!(store.storage(&addr(), &w('4')), None);
        assert_eq!(
            store.block_hash(0),
            Some("0x0000000000000000000000000000000000000000000000000000000000000000")
        );
        assert_eq!(store.block_hash(1), Some(w('b').as_str()));
        assert_eq!(store.block_hash(2), None);
        drop(store);
        fs::remove_file(p).unwrap();
    }

}
