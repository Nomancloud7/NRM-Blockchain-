// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {ERC20} from "@openzeppelin/contracts/token/ERC20/ERC20.sol";
import {Ownable} from "@openzeppelin/contracts/access/Ownable.sol";

/// @notice Standard ERC-20 asset. Compatible with EVM wallets once deployed
/// to an EVM network that the wallet has added.
contract NRMAsset is ERC20, Ownable {
    uint8 private immutable _assetDecimals;

    error InvalidDecimals(uint8 supplied);

    constructor(
        string memory name_,
        string memory symbol_,
        uint8 decimals_,
        uint256 initialSupply_,
        address initialOwner_
    ) ERC20(name_, symbol_) Ownable(initialOwner_) {
        if (decimals_ > 18) revert InvalidDecimals(decimals_);
        _assetDecimals = decimals_;
        _mint(initialOwner_, initialSupply_ * (10 ** uint256(decimals_)));
    }

    function decimals() public view override returns (uint8) {
        return _assetDecimals;
    }

    /// @notice Owner-controlled minting. Remove this function or use a
    /// governance/minter role if the asset must have a fixed supply.
    function mint(address to, uint256 wholeTokenAmount) external onlyOwner {
        _mint(to, wholeTokenAmount * (10 ** uint256(_assetDecimals)));
    }
}
