# NRM core prototype

**Local prototype only.** This Rust crate demonstrates a genesis block, basic transfers, SHA-256 transaction and block IDs, in-memory chain storage, and validation. It is not a production blockchain, consensus system, wallet, or financial product; it is not decentralized.

## Run

From this directory:

```sh
cargo test --offline
cargo run --offline
```

SHA-256 is provided by the pinned `sha2` crate. Cargo may need network access the first time it downloads the crate; subsequent runs can use `--offline`.

## Prototype rules

- Genesis allocations are supplied by the local caller as valueless fixtures; they are not an NRM coin or token.
- Transactions have deterministic SHA-256 IDs computed from a domain-separated canonical encoding.
- Blocks use a fixed field encoding (little-endian integers and length-prefixed UTF-8 strings) and SHA-256 IDs over block fields and ordered transaction IDs. Previous-block hashes are linked, and `Chain::verify_integrity` rechecks hashes, links, and replayed account state.
- SHA-256 is a cryptographic hash, but this prototype's use of it does **not** make the chain production-secure. There are no signatures, consensus, peer networking, persistence, or independent validators.
- Transfers require non-empty, distinct accounts, a positive amount, sufficient balance, and the sender's exact next nonce. Nonces start at zero. Failed blocks do not change chain state.
- Timestamps are caller-supplied logical integers; this prototype does not consult a clock or implement timestamp policy beyond non-decreasing block times.
- The chain is held only in process memory. There are no signatures, persistent storage, transaction fees, validator set, networking, or decentralization.

The prototype uses the maintained `sha2` crate instead of implementing hashing itself. Hashing alone does not provide authorization or consensus. Any production protocol requires a separate reviewed design, threat model, maintained cryptographic libraries, and independent security review.
