# NRM Network Console

A static, responsive developer dashboard for connecting to a locally running NRM node.

## Current capabilities

- Connects to a user-supplied JSON-RPC endpoint.
- Performs read-only checks using `eth_chainId`, `eth_blockNumber`, `web3_clientVersion` and `net_version`.
- Displays connection state, chain ID, latest block and client version.
- Does not request or store private keys or seed phrases.

## Preview locally

From the repository root:

```bash
python3 -m http.server 8080
```

Open `http://127.0.0.1:8080/apps/console/`.

On Windows, if `python3` is unavailable, use:

```powershell
py -m http.server 8080
```

## Important integration status

The current NRM Rust prototype does not yet expose an Ethereum JSON-RPC HTTP server. Therefore the dashboard will report that no node is connected until that server is implemented and started. The default `http://127.0.0.1:8545` is a conventional local development endpoint, not an announced NRM endpoint or chain ID.

A browser connection also requires the node's RPC server to allow the dashboard origin through a narrowly configured CORS policy. Do not expose an unauthenticated node control interface to the public internet.

## Next engineering work

1. Implement the durable revm database adapter and atomic block-level state commit.
2. Build the NRM node process and a safe read-only JSON-RPC server.
3. Add a local launcher, configuration file, logs and graceful shutdown.
4. Connect wallet, explorer and transaction submission only after node validation and security testing.

This console is a frontend prototype, not a live blockchain explorer or a node launcher.