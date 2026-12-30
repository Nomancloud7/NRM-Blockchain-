# NRM blockchain explorer

Reserved workspace for a future read-only explorer. This folder contains no indexing service, RPC client, or connection to an NRM network.

## Initial scope

- Begin with a data model and threat model for untrusted node and indexer responses.
- Keep indexing and presentation separate from consensus and validator operations.
- Label source network and indexing completeness; distinguish unavailable data from an empty result.
- Bound queries, validate external input, and avoid exposing administrative or signing endpoints.
- Document retention, privacy, accessibility, and deployment assumptions before serving a public network.

Start with static sample data only. Do not display simulated balances, transactions, or validator statistics as live network data.
