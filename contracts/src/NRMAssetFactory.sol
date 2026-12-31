// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {NRMAsset} from "./NRMAsset.sol";

/// @notice Permissionless factory for standard ERC-20 assets.
/// Anyone may create an asset; its creator receives the initial supply and
/// becomes its owner. Creation is not a listing, audit, or value guarantee.
contract NRMAssetFactory {
    event AssetCreated(
        address indexed creator,
        address indexed asset,
        string name,
        string symbol,
        uint8 decimals,
        uint256 initialSupply
    );

    error EmptyName();
    error EmptySymbol();
    error ZeroInitialSupply();

    function createAsset(
        string calldata name_,
        string calldata symbol_,
        uint8 decimals_,
        uint256 initialSupply_
    ) external returns (address asset) {
        if (bytes(name_).length == 0) revert EmptyName();
        if (bytes(symbol_).length == 0) revert EmptySymbol();
        if (initialSupply_ == 0) revert ZeroInitialSupply();

        NRMAsset token = new NRMAsset(
            name_,
            symbol_,
            decimals_,
            initialSupply_,
            msg.sender
        );
        asset = address(token);
        emit AssetCreated(
            msg.sender,
            asset,
            name_,
            symbol_,
            decimals_,
            initialSupply_
        );
    }
}
