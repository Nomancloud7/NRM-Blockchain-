#![forbid(unsafe_code)]

//! First EVM execution adapter for NRM.
//!
//! This crate deliberately uses an in-memory database for tests only. Production
//! execution must replace it with a durable, versioned NRM state database and
//! commit EVM state atomically with NRM block acceptance.

use revm::{
    context::{result::ExecutionResult, Context, TxEnv},
    database::InMemoryDB,
    handler::api::ExecuteCommitEvm,
    MainBuilder, MainContext,
};

/// Errors raised before an EVM instance is created.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvmRuntimeError {
    ZeroChainId,
}

impl std::fmt::Display for EvmRuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroChainId => f.write_str("NRM EVM chain ID must be non-zero"),
        }
    }
}

impl std::error::Error for EvmRuntimeError {}

/// Build a mainnet-rule EVM using NRM's configured chain ID and supplied database.
///
/// The returned executor can execute and commit EVM transactions to InMemoryDB.
/// This is a development adapter, not yet connected to NRM's persistent ledger,
/// block producer, consensus, or JSON-RPC server.
pub fn build_mainnet_evm(
    db: InMemoryDB,
    chain_id: u64,
) -> Result<
    impl ExecuteCommitEvm<Tx = TxEnv, ExecutionResult = ExecutionResult, Error: std::fmt::Debug>,
    EvmRuntimeError,
> {
    if chain_id == 0 {
        return Err(EvmRuntimeError::ZeroChainId);
    }

    let context = Context::mainnet()
        .with_db(db)
        .modify_cfg_chained(|cfg| cfg.chain_id = chain_id);

    Ok(context.build_mainnet())
}

#[cfg(test)]
mod tests {
    use super::*;
    use revm::{
        bytecode::Bytecode,
        primitives::{Address, Bytes, U256},
        state::AccountInfo,
        ExecuteEvm,
    };

    const TEST_CHAIN_ID: u64 = 31_337;

    fn address(last_byte: u8) -> Address {
        let mut bytes = [0_u8; 20];
        bytes[19] = last_byte;
        Address::from(bytes)
    }

    #[test]
    fn rejects_zero_chain_id() {
        assert!(matches!(
            build_mainnet_evm(InMemoryDB::default(), 0),
            Err(EvmRuntimeError::ZeroChainId)
        ));
    }

    #[test]
    fn executes_evm_bytecode_on_configured_chain() {
        // Runtime bytecode: store 42 at memory[0], then return 32 bytes.
        let code = Bytes::from_static(&[
            0x60, 0x2a, // PUSH1 42
            0x60, 0x00, // PUSH1 0
            0x52, // MSTORE
            0x60, 0x20, // PUSH1 32
            0x60, 0x00, // PUSH1 0
            0xf3, // RETURN
        ]);

        let caller = address(1);
        // Address 0x02 is the SHA-256 precompile; use a normal contract address.
        let contract = address(0x10);
        let mut db = InMemoryDB::default();
        db.insert_account_info(
            caller,
            AccountInfo::from_balance(U256::from(1_000_000_000_u64)),
        );
        db.insert_account_info(
            contract,
            AccountInfo::from_bytecode(Bytecode::new_legacy(code)),
        );

        let mut evm = build_mainnet_evm(db, TEST_CHAIN_ID).unwrap();
        let tx = TxEnv::builder()
            .caller(caller)
            .call(contract)
            .gas_limit(100_000)
            .gas_price(0)
            .nonce(0)
            .chain_id(Some(TEST_CHAIN_ID))
            .build_fill();

        let outcome = evm
            .transact(tx)
            .unwrap_or_else(|_| panic!("valid local EVM call failed"));
        match outcome.result {
            ExecutionResult::Success {
                output: revm::context::result::Output::Call(bytes),
                ..
            } => {
                assert_eq!(bytes.len(), 32);
                assert_eq!(bytes[31], 42);
            }
            other => panic!("expected successful EVM return, got {other:?}"),
        }
    }

    #[test]
    fn rejects_transaction_for_a_different_chain_id() {
        let mut evm = build_mainnet_evm(InMemoryDB::default(), TEST_CHAIN_ID).unwrap();
        let tx = TxEnv::builder()
            .caller(address(1))
            .call(address(0x10))
            .gas_limit(100_000)
            .gas_price(0)
            .nonce(0)
            .chain_id(Some(TEST_CHAIN_ID + 1))
            .build_fill();

        assert!(evm.transact(tx).is_err());
    }
}
