use crate::{Block, Chain, ChainError, GenesisAllocation, Transaction};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::{Path, PathBuf}};

const FORMAT_VERSION:u32=1;
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
pub struct GenesisConfig { pub chain_name:String, pub chain_id:u64, pub allocations:Vec<GenesisAllocation> }
impl GenesisConfig {
 pub fn validate(&self)->Result<(),StorageError>{
  if self.chain_name.trim().is_empty(){return Err(StorageError::InvalidConfig("chain name cannot be empty"));}
  if self.chain_id==0{return Err(StorageError::InvalidConfig("chain id must be nonzero"));}
  Chain::new(self.allocations.clone()).map_err(StorageError::InvalidChain)?;Ok(())
 }
 pub fn build_chain(&self)->Result<Chain,StorageError>{self.validate()?;Chain::new(self.allocations.clone()).map_err(StorageError::InvalidChain)}
}
#[derive(Serialize,Deserialize)]
struct ChainFile{format_version:u32,blocks:Vec<Block>}
/// Writes a verified chain to JSON using a temporary sibling file and rename.
/// This is a local prototype file format, not a production database.
pub fn save_chain<P:AsRef<Path>>(path:P,chain:&Chain)->Result<(),StorageError>{
 chain.verify_integrity().map_err(StorageError::InvalidChain)?;
 let bytes=serde_json::to_vec_pretty(&ChainFile{format_version:FORMAT_VERSION,blocks:chain.blocks().to_vec()}).map_err(StorageError::Json)?;
 let target=path.as_ref();let temp=temporary_path(target);fs::write(&temp,bytes).map_err(StorageError::Io)?;
 if let Err(e)=fs::rename(&temp,target){let _=fs::remove_file(&temp);return Err(StorageError::Io(e));}Ok(())
}
/// Loads blocks and replays transactions from genesis; invalid or corrupt chains fail closed.
pub fn load_chain<P:AsRef<Path>>(path:P)->Result<Chain,StorageError>{
 let bytes=fs::read(path).map_err(StorageError::Io)?;let file:ChainFile=serde_json::from_slice(&bytes).map_err(StorageError::Json)?;
 if file.format_version!=FORMAT_VERSION{return Err(StorageError::UnsupportedVersion(file.format_version));}
 let genesis=file.blocks.first().ok_or(StorageError::InvalidChain(ChainError::InvalidBlock("chain file is empty")))?;
 let allocations=genesis.transactions.iter().map(|tx|match tx{
  Transaction::GenesisAllocation{recipient,amount}=>Ok(GenesisAllocation{recipient:recipient.clone(),amount:*amount}),
  _=>Err(StorageError::InvalidChain(ChainError::InvalidTransaction("genesis may contain only allocations"))),
 }).collect::<Result<Vec<_>,_>>()?;
 let mut chain=Chain::new(allocations).map_err(StorageError::InvalidChain)?;
 if chain.blocks()[0]!=*genesis{return Err(StorageError::InvalidChain(ChainError::InvalidBlock("genesis reconstruction mismatch")));}
 for block in file.blocks.into_iter().skip(1){chain.append_block(block).map_err(StorageError::InvalidChain)?;}
 chain.verify_integrity().map_err(StorageError::InvalidChain)?;Ok(chain)
}
fn temporary_path(path:&Path)->PathBuf{let mut p=path.as_os_str().to_owned();p.push(".tmp");PathBuf::from(p)}
#[derive(Debug)]
pub enum StorageError{Io(io::Error),Json(serde_json::Error),UnsupportedVersion(u32),InvalidConfig(&'static str),InvalidChain(ChainError)}
impl std::fmt::Display for StorageError{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{match self{
 Self::Io(e)=>write!(f,"storage I/O error: {e}"),Self::Json(e)=>write!(f,"invalid chain JSON: {e}"),Self::UnsupportedVersion(v)=>write!(f,"unsupported storage version: {v}"),Self::InvalidConfig(e)=>write!(f,"invalid genesis config: {e}"),Self::InvalidChain(e)=>write!(f,"invalid stored chain: {e}")}}}
impl std::error::Error for StorageError{}
#[cfg(test)]mod tests{
 use super::*;use std::time::{SystemTime,UNIX_EPOCH};
 fn path()->PathBuf{std::env::temp_dir().join(format!("nrm-store-{}.json",SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()))}
 fn fixture()->Chain{let mut c=Chain::new(vec![GenesisAllocation{recipient:"alice".into(),amount:50}]).unwrap();let b=c.build_block(1,vec![Transaction::Transfer{sender:"alice".into(),recipient:"bob".into(),amount:7,nonce:0}]).unwrap();c.append_block(b).unwrap();c}
 #[test]fn save_load_restores_balances_and_blocks(){let p=path();let c=fixture();save_chain(&p,&c).unwrap();let loaded=load_chain(&p).unwrap();assert_eq!(loaded.blocks(),c.blocks());assert_eq!(loaded.balance_of("alice"),43);assert_eq!(loaded.balance_of("bob"),7);let _=fs::remove_file(p);}
 #[test]fn corrupted_json_is_rejected(){let p=path();fs::write(&p,b"{oops").unwrap();assert!(matches!(load_chain(&p),Err(StorageError::Json(_))));let _=fs::remove_file(p);}
 #[test]fn tampered_saved_transaction_is_rejected(){let p=path();let c=fixture();let mut f=ChainFile{format_version:1,blocks:c.blocks().to_vec()};f.blocks[1].transactions[0]=Transaction::Transfer{sender:"alice".into(),recipient:"bob".into(),amount:8,nonce:0};fs::write(&p,serde_json::to_vec(&f).unwrap()).unwrap();assert!(load_chain(&p).is_err());let _=fs::remove_file(p);}
 #[test]fn unsupported_format_is_rejected(){let p=path();let f=ChainFile{format_version:77,blocks:fixture().blocks().to_vec()};fs::write(&p,serde_json::to_vec(&f).unwrap()).unwrap();assert!(matches!(load_chain(&p),Err(StorageError::UnsupportedVersion(77))));let _=fs::remove_file(p);}
 #[test]fn genesis_config_checks_id_and_builds(){let c=GenesisConfig{chain_name:"NRM local".into(),chain_id:1,allocations:vec![GenesisAllocation{recipient:"alice".into(),amount:20}]};assert_eq!(c.build_chain().unwrap().balance_of("alice"),20);let bad=GenesisConfig{chain_id:0,..c};assert!(bad.validate().is_err());}
}