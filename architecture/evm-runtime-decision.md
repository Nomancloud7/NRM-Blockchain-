# NRM EVM runtime decision

Status: proposed implementation direction; not yet integrated or production-ready.

## Decision

Embed the maintained `revm` Rust EVM as the execution engine inside an NRM-specific execution/state-transition layer. Pin the dependency to an exact reviewed release in the implementation PR (the current documentation lookup reports `revm 43.0.3`). Keep NRM's chain identity, genesis, native-asset rules, block format, consensus, fork choice and validator policy outside the EVM library.

Do not write a custom EVM interpreter. Do not assume that importing `revm` alone creates an Ethereum-compatible node or RPC service.

## Why an embedded EVM

- NRM intends to keep its own Layer-1 protocol and consensus rather than become an Ethereum node.
- `revm` is a Rust EVM implementation designed to execute transactions against a host-provided state database and block context.
- This keeps the execution engine replaceable while NRM controls chain-level rules and state persistence.

## Reth comparison

Reth is a production-ready, modular Ethereum execution-layer client. It is a strong option if NRM chooses to adopt a much larger Ethereum execution-client architecture. It is not the same as dropping an EVM library into the existing prototype. Recent Reth releases have also changed internal EVM dependencies/APIs, so any direct Reth integration must be pinned to a specific release and evaluated against its current execution stack.

For the current NRM architecture, begin with embedded `revm`; revisit Reth if operating a complete Ethereum-style execution client becomes the better fit.

## Required adapter work

1. Define an NRM EVM state database adapter backed by durable, versioned state.
2. Define NRM chain ID, genesis, native token denomination, gas schedule and fork activation rules before public testnet.
3. Implement canonical Ethereum transaction decoding and signature recovery.
4. Execute transactions with NRM block environment values and deterministic hardfork rules.
5. Persist account/storage changes atomically with block acceptance; revert all changes on invalid blocks.
6. Produce Ethereum-compatible receipts, logs, transaction hashes and block hashes where specified.
7. Implement and test the required Ethereum JSON-RPC methods.
8. Run Ethereum execution-spec tests, differential tests and adversarial fuzzing before testnet.
9. Keep private keys in user wallets; never accept seed phrases or private keys in the NRM website.

## Non-goals of this decision

- It does not select or implement NRM consensus.
- It does not define a production chain ID or publish an RPC endpoint.
- It does not provide MetaMask, Trust Wallet or Binance Web3 Wallet connectivity yet.
- It does not provide a bridge to other chains.
- It is not a security audit or mainnet approval.
