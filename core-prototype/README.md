# NRM core prototype

**Local prototype only.** This dependency-free Rust crate demonstrates a genesis block, basic transfers, deterministic block IDs, in-memory chain storage, and validation. It is Phase 1 learning code, not a production blockchain, consensus system, wallet, or financial product.

## Run

From this directory:

```sh
cargo test --offline
cargo run --offline
```

There are no third-party Cargo dependencies.

## Prototype rules

- Genesis allocations are supplied by the local caller as valueless fixtures; they are not an NRM coin or token.
- Blocks use a fixed field encoding (little-endian integers and length-prefixed UTF-8 strings) and FNV-1a 64-bit IDs.
- FNV-1a is **not cryptographic** and is collision-prone. The ID is only for deterministic local demonstrations; do not use it for security, signatures, proof of work, networking, or consensus.
- Transfers require non-empty, distinct accounts, a positive amount, sufficient balance, and the sender's exact next nonce. Nonces start at zero. Failed blocks do not change chain state.
- Timestamps are caller-supplied logical integers; this prototype does not consult a clock or implement timestamp policy beyond non-decreasing block times.
- The chain is held only in process memory. There are no signatures, persistent storage, transaction fees, validator set, networking, or decentralization.

The design intentionally avoids implementing cryptography from scratch. Any future cryptographic or production protocol work requires a separate reviewed design and maintained libraries.
