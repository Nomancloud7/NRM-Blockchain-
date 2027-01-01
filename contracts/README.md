# NRM EVM asset contracts

Solidity sources use OpenZeppelin Contracts 5.x and Solidity 0.8.24.
Build and test with Foundry; the CI workflow fetches OpenZeppelin Contracts tag v5.1.0 and uses Solidity 0.8.24.

- `NRMAsset.sol`: ERC-20 asset with configurable decimals and owner mint.
- `NRMAssetFactory.sol`: permissionless creation of individual ERC-20 assets.
- `test/NRMAsset.t.sol`: tests for supply/decimals, ERC-20 transfer and allowance, owner-only mint, and factory validation/ownership.

Run locally from this directory with `forge build --sizes` and `forge test -vvv` after installing OpenZeppelin Contracts v5.1.0 under `lib/openzeppelin-contracts`.

Do not deploy to a public network until dependency versions are pinned,
compilation and unit tests pass, bytecode is verified, and an independent
security review is complete. The factory is intentionally not yet deployed.
