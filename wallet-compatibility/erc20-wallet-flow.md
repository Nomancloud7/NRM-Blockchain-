# ERC-20 wallet transaction flow

1. User connects an EIP-1193 wallet to the NRM dApp.
2. dApp requests the configured NRM chain using `wallet_addEthereumChain`
   only after the real RPC, chain ID, currency and explorer are available.
3. Wallet signs a transaction locally; the dApp never asks for a seed phrase
   or private key.
4. The signed raw transaction is submitted to NRM using
   `eth_sendRawTransaction`.
5. Node validates chain ID, signature, nonce, gas and balance, executes the EVM
   transaction and returns a transaction hash.
6. Explorer indexes the transaction, receipt, logs and ERC-20 Transfer events.
7. User imports the ERC-20 contract address in wallets that do not discover
   the token automatically.

For WalletConnect, use a maintained WalletConnect/Reown SDK and a project ID
stored in deployment configuration. Never hard-code private credentials.

## Wallet requirements

A wallet can show and transfer an ERC-20 token only when it supports the NRM
EVM network (or the asset exists on a network it already supports). Token
bridges are separate audited systems; a token on NRM does not automatically
appear as the same asset on Ethereum, BNB Smart Chain or another chain.
