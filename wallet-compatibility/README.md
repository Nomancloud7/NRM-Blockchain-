# EVM wallet compatibility foundation

## Goal

Make NRM's future execution network usable by EVM-compatible wallets and make
user-created assets standard ERC-20 tokens. Wallet support is not achieved by
adding wallet logos: the NRM node must implement the EVM and Ethereum JSON-RPC.

## Wallet connection target

- MetaMask: injected EIP-1193 provider and `wallet_addEthereumChain`.
- Trust Wallet: EVM custom-network support and standard ERC-20 token metadata.
- Binance Web3 Wallet: EVM network support where the wallet permits custom
  networks; exact availability must be verified against its current release.
- Other EVM wallets: EIP-1193 / WalletConnect-compatible providers.

No wallet can transact on NRM until a reachable, production-grade NRM JSON-RPC
endpoint and an EVM execution client are running.

## Required node compatibility

Implement and test at minimum:

- `eth_chainId`, `net_version`, `eth_blockNumber`
- `eth_getBalance`, `eth_getTransactionCount`
- `eth_call`, `eth_estimateGas`, `eth_gasPrice`
- `eth_sendRawTransaction`, `eth_getTransactionByHash`
- `eth_getTransactionReceipt`, `eth_getBlockByNumber`
- `eth_getCode`, `eth_getLogs`
- EVM execution, canonical transaction encoding/signature recovery,
  nonce handling, gas accounting, receipts, logs and reorg-safe indexing.

Wallets sign transactions locally. NRM RPC receives signed raw transactions;
the node must verify signatures and execute them deterministically.

## Network registration

Do not publish a production chain ID, RPC URL, explorer URL, native ticker,
or token address until those values are allocated, operated and tested.
Use local Anvil/Hardhat chain ID `31337` for development only.

The future wallet network configuration must publish:

- Network name: NRM
- Chain ID: assigned before public testnet
- Native currency: NRM
- RPC URL: HTTPS endpoint (WebSocket endpoint separately)
- Block explorer URL: verified explorer deployment

## Asset contracts

`contracts/src/NRMAsset.sol` is a standard ERC-20 template.
`contracts/src/NRMAssetFactory.sol` lets users deploy their own ERC-20 assets.
ERC-20 balances and transfers are recognized by EVM wallets, but token display
may require importing the contract address and verified token metadata.

The sample token includes owner-controlled minting. It is not suitable for a
fixed-supply promise unless minting is removed or permanently disabled under
an independently reviewed design. Factory creation does not guarantee that an
asset is safe, audited, liquid, or listed by any wallet/exchange.

## Security gates before testnet/mainnet

1. Select and integrate a maintained EVM execution client/runtime.
2. Define chain ID, genesis, gas schedule, fork rules and upgrade governance.
3. Run Ethereum execution-spec tests and cross-client differential tests.
4. Add RPC authentication/rate limits, request-size limits and abuse controls.
5. Add audited bridge strategy only if cross-chain assets are required.
6. Independently audit consensus, execution, contracts, RPC and key management.
7. Publish wallet metadata only after stable public endpoints and explorer exist.

This directory is an interoperability specification and contract starting
point, not an operational EVM chain or a claim of wallet connectivity.
