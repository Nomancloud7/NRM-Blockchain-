// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {NRMAsset} from "../src/NRMAsset.sol";
import {NRMAssetFactory} from "../src/NRMAssetFactory.sol";

interface Vm {
    function prank(address sender) external;
    function expectRevert() external;
    function expectRevert(bytes4 revertData) external;
    function expectRevert(bytes calldata revertData) external;
}

contract NRMAssetTest {
    Vm private constant vm = Vm(address(uint160(uint256(keccak256("hevm cheat code")))));

    function testInitialSupplyAndDecimals() external {
        NRMAsset token = new NRMAsset("NRM Dollar", "NRMD", 6, 1_000, address(this));
        require(token.decimals() == 6, "decimals");
        require(token.totalSupply() == 1_000_000_000, "supply");
        require(token.balanceOf(address(this)) == 1_000_000_000, "owner balance");
    }

    function testTransferAndAllowanceFlow() external {
        NRMAsset token = new NRMAsset("NRM Asset", "NRMA", 18, 500, address(this));
        address alice = address(0xA11CE);
        address bob = address(0xB0B);

        token.transfer(alice, 100 ether);
        require(token.balanceOf(alice) == 100 ether, "transfer");

        vm.prank(alice);
        token.approve(address(this), 40 ether);
        token.transferFrom(alice, bob, 25 ether);

        require(token.balanceOf(bob) == 25 ether, "transferFrom recipient");
        require(token.balanceOf(alice) == 75 ether, "transferFrom sender");
        require(token.allowance(alice, address(this)) == 15 ether, "allowance");
    }

    function testOnlyOwnerCanMint() external {
        NRMAsset token = new NRMAsset("NRM Asset", "NRMA", 2, 10, address(this));
        address alice = address(0xA11CE);

        token.mint(alice, 5);
        require(token.balanceOf(alice) == 500, "mint amount");

        vm.expectRevert();
        vm.prank(alice);
        token.mint(alice, 1);
    }

    function testRejectsDecimalsAboveEighteen() external {
        vm.expectRevert(abi.encodeWithSelector(NRMAsset.InvalidDecimals.selector, uint8(19)));
        new NRMAsset("Bad", "BAD", 19, 1, address(this));
    }

    function testFactoryCreatesIndependentAssetOwnedByCreator() external {
        NRMAssetFactory factory = new NRMAssetFactory();
        address assetAddress = factory.createAsset("Community Token", "COMM", 4, 2_500);
        NRMAsset token = NRMAsset(assetAddress);

        require(token.owner() == address(this), "creator is not owner");
        require(token.decimals() == 4, "factory decimals");
        require(token.totalSupply() == 25_000_000, "factory supply");
        require(token.balanceOf(address(this)) == 25_000_000, "creator allocation");
    }

    function testFactoryRejectsEmptyName() external {
        NRMAssetFactory factory = new NRMAssetFactory();
        vm.expectRevert(NRMAssetFactory.EmptyName.selector);
        factory.createAsset("", "BAD", 18, 1);
    }

    function testFactoryRejectsEmptySymbol() external {
        NRMAssetFactory factory = new NRMAssetFactory();
        vm.expectRevert(NRMAssetFactory.EmptySymbol.selector);
        factory.createAsset("Bad", "", 18, 1);
    }

    function testFactoryRejectsZeroInitialSupply() external {
        NRMAssetFactory factory = new NRMAssetFactory();
        vm.expectRevert(NRMAssetFactory.ZeroInitialSupply.selector);
        factory.createAsset("Zero", "ZERO", 18, 0);
    }
}
