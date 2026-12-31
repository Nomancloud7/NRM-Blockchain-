# Black Chain network prototype

**Experimental local networking scaffold only.** This crate provides bounded TCP framing, a versioned chain-ID handshake, and small Ping/Pong/Status messages.

## Run

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

## Safety and scope

- Frames are length-prefixed and capped at 128 bytes before payload allocation.
- A peer must present the expected protocol version and 32-byte chain ID.
- Read and write timeouts are configured by the caller.
- The loopback tests cover a matching handshake and rejection of a different chain.
- **There is no cryptographic peer authentication, encryption, peer discovery, gossip, transaction propagation, consensus, validator logic, anti-spam policy, or production DoS protection.**
- A chain ID handshake is not proof of identity. Do not expose this prototype as a public production node or send secrets over it.

The next stages require authenticated peer identities, robust peer scoring and rate limits, transaction signature verification, block synchronization, deterministic consensus, adversarial network tests, and independent security review.
