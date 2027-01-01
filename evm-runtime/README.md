# NRM EVM runtime foundation

This crate embeds the maintained Rust EVM implementation revm (exact version 43.0.3) and creates a mainnet-rule execution context with an explicit NRM chain ID.

## Current scope

- Pinned EVM dependency.
- Explicit, non-zero chain ID configuration.
- In-memory EVM database for isolated development tests.
- CI test that executes real EVM bytecode and verifies its return data.
- CI test that rejects a transaction with a mismatched chain ID.

## Not production-ready

This first adapter is not yet connected to NRM's durable state store or block acceptance path. It does not yet decode and recover signatures from raw Ethereum transactions, implement Ethereum JSON-RPC, select NRM hardfork activation rules, or provide consensus/finality. The in-memory database loses all state on process exit. No public chain ID, RPC URL, gas token denomination, or network endpoint is being announced by this prototype.

Before public testnet, the project must implement and test:

1. A durable EVM state database with atomic block-level commit/revert.
2. Canonical Ethereum transaction decoding and signature recovery.
3. NRM-specific chain configuration, fork schedule, gas policy and genesis.
4. Receipts, logs, block/transaction indexes and required Ethereum JSON-RPC.
5. Ethereum execution-spec tests, differential testing, fuzzing and independent security review.

Private keys and seed phrases must remain inside users' wallets.
