# NRM EVM asset contracts

Solidity sources use OpenZeppelin Contracts 5.x and Solidity 0.8.24.
Install dependencies and compile with a pinned toolchain before deployment.

- `NRMAsset.sol`: ERC-20 asset with configurable decimals and owner mint.
- `NRMAssetFactory.sol`: permissionless creation of individual ERC-20 assets.

Do not deploy to a public network until dependency versions are pinned,
compilation and unit tests pass, bytecode is verified, and an independent
security review is complete. The factory is intentionally not yet deployed.
