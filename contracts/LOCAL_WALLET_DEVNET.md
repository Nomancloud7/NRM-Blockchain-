# Local EVM wallet development network

This is a temporary developer route for exercising the ERC-20 contracts and an EVM wallet before NRM has its own production EVM node and public JSON-RPC endpoint. It is NOT the NRM blockchain, not a public testnet, and not suitable for real funds.

## Requirements

- A desktop or server with Foundry installed (anvil and forge).
- MetaMask or another EVM wallet that lets you add a custom local network.
- OpenZeppelin Contracts v5.1.0 installed at lib/openzeppelin-contracts as described in README.md.

## Start the local node

From the repository root:

    cd contracts
    bash scripts/start-local-anvil.sh

Keep this terminal open. Anvil uses local-only chain ID 31337 and RPC URL http://127.0.0.1:8545.

## Deploy the factory

Open another terminal. Copy one of the throwaway private keys printed by Anvil (never a real wallet key) and run:

    cd contracts
    export ANVIL_PRIVATE_KEY='0x<one-local-anvil-development-private-key>'
    bash scripts/deploy-local-factory.sh

Record the deployed factory address printed by Forge.

## Add the network to MetaMask

Add a custom network with:

- Network name: NRM Local Development (Anvil)
- RPC URL: http://127.0.0.1:8545
- Chain ID: 31337
- Currency symbol: ETH (local test-only gas token)

For a wallet on a different device, 127.0.0.1 points to that device, not the computer running Anvil. A LAN RPC endpoint requires deliberate network configuration and firewall restrictions; do not expose an unauthenticated development node to the public internet.

## Create and import a test token

Use the factory function createAsset(string,string,uint8,uint256) in a contract interaction tool connected to the local network, for example:

- name: NRM Demo Token
- symbol: NRMD
- decimals: 18
- initial supply: 1000000

Read the emitted AssetCreated event to obtain the token contract address. In MetaMask, use the token import flow and paste that contract address if the token is not detected automatically.

## Important limits

- Anvil state is local and normally disappears when the node is restarted unless explicitly persisted.
- Tokens on this local chain have no real-world value and are not listed on exchanges.
- This does not connect MetaMask to NRM's Rust node. Production wallet support still requires NRM's EVM runtime, durable EVM state, Ethereum JSON-RPC, transaction signature recovery, receipts, chain configuration, consensus integration, and security review.
- Never paste a real seed phrase or private key into chat, source code, GitHub, or shell history.
