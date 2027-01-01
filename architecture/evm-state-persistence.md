# NRM EVM persistent state design

Status: design gate for the persistent EVM state implementation. This document is not a claim that the backend is implemented.

## Goal

Replace the EVM runtime's test-only in-memory database with a durable state backend that can be replayed, verified, and committed atomically with an accepted NRM block.

## Revm integration boundary

The pinned Revm 43.0.3 database interface reads:
- account basic information (nonce, balance, code hash),
- bytecode by code hash,
- contract storage by account and 256-bit slot,
- historical block hashes.

The commit interface receives the set of modified accounts after successful EVM execution. NRM must adapt both interfaces to a versioned persistent state store. Revm API references:
- https://bluealloy.github.io/revm/docs/revm/trait.Database.html
- https://bluealloy.github.io/revm/docs/revm/trait.DatabaseCommit.html

## State model

Persist canonical records for:
- account address -> nonce, balance, code hash, account lifecycle status;
- code hash -> bytecode;
- (account address, storage slot) -> 256-bit storage value;
- NRM block height -> EVM-visible block hash and execution context metadata;
- state schema version and last committed NRM block hash/height.

Values must use canonical fixed-width hexadecimal or binary encoding. JSON is acceptable for the first inspectable snapshot format, but it is not the long-term high-throughput database design.

## Atomic block execution

1. Load the last finalized EVM state root/version.
2. Create an isolated transaction overlay; never mutate finalized state while a transaction is still executing.
3. Decode and validate the Ethereum transaction, including chain ID, signature recovery, nonce, intrinsic gas and fee rules.
4. Execute transactions in deterministic block order using the NRM block environment.
5. Collect the EVM state changes and receipts.
6. Validate the complete NRM block and its consensus/finality conditions.
7. Persist the new EVM state version and block metadata atomically. A crash before the durable commit must leave the prior finalized state readable.
8. Publish receipts, logs and the new block height only after durable commit.

A failed transaction may consume gas and produce a failed receipt according to Ethereum execution rules, but its reverted contract state changes must not leak into the next transaction. A failed block must not partially advance finalized EVM state.

## Storage safety requirements

- Single-writer or explicit concurrency control for canonical state.
- Bounded input sizes and strict schema/version validation.
- Atomic durable writes or a transactional embedded database.
- Checksums now; authenticated state roots/Merkle commitments before public testnet.
- Snapshot restore and deterministic replay tests.
- Corruption, truncation, unsupported-version and crash-recovery tests.
- No secret keys in state files or logs.
- State migration must be explicit and versioned; never silently reinterpret old data.

## Acceptance tests before integration

- Reopen the database and recover balances, nonces, code and storage slots exactly.
- Apply an EVM storage write, restart, and read the new value.
- Reject corrupted or truncated persisted records without silently resetting state.
- Simulate a failed transaction and prove finalized state is unchanged except protocol-defined fee effects.
- Simulate a failed block commit and prove the previous finalized version remains intact.
- Replay the same ordered block sequence and obtain identical state commitment.
- Reject a wrong chain ID and invalid signature before execution.
- Enforce maximum snapshot/database and transaction sizes.

## Explicit non-goals at this stage

This design does not create an RPC endpoint, public testnet, consensus, bridge, wallet connection or mainnet. Those require later integration and security review. Never expose an unauthenticated development database or RPC service to the public internet.
