# Black Chain transaction crypto prototype

This experimental crate signs a canonical transfer message with Ed25519 and verifies the signature strictly. The signed message is domain-separated and includes the 32-byte chain ID, sender public key, recipient, amount, and nonce.

## Run

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

## Security boundary

This crate is not yet wired into the core chain's block/state transition logic. It does not manage private keys, serialize network transactions, prevent nonce reuse at the chain-state layer, or establish consensus. Never place private keys in source code or browser storage. Use a maintained cryptographic library; do not invent a signature scheme. Independent review is required before production use.
