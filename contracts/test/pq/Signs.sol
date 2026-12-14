// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {Test} from "forge-std/Test.sol";

/// Signs with `koy-sign`, the code the API uses. Build it first: cargo build --release -p koy-sign.
/// Key N is the fixed test key `test:N`.
abstract contract Signs is Test {
    /// Independent EIP-712 digest: it does not call into the contract under test.
    function _digest(string memory name, address target, bytes32 structHash) internal view returns (bytes32) {
        bytes32 domain = keccak256(
            abi.encode(
                keccak256("EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)"),
                keccak256(bytes(name)),
                keccak256("1"),
                block.chainid,
                target
            )
        );
        return keccak256(abi.encodePacked(hex"1901", domain, structHash));
    }

    function _run(string memory command, uint256 key, string memory arg) private returns (bytes memory) {
        string[] memory c = new string[](bytes(arg).length == 0 ? 3 : 4);
        c[0] = "../target/release/koy-sign";
        c[1] = command;
        c[2] = string.concat("test:", vm.toString(key));
        if (c.length == 4) c[3] = arg;
        return vm.ffi(c);
    }

    function _public(uint256 key) internal returns (bytes32) {
        return bytes32(_run("public", key, ""));
    }

    function _sign(uint256 key, bytes32 digest) internal returns (bytes memory) {
        return _run("sign", key, vm.toString(digest));
    }
}
