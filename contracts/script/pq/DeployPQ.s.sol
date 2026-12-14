// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {Script, console} from "forge-std/Script.sol";
import {IStarkVerifier, KoyMembersPQ} from "../../src/pq/KoyMembersPQ.sol";

/// Signing uses a keystore; no key is ever read from a file or variable here.
contract DeployPQ is Script {
    function run() external {
        require(block.chainid == 84532, "testnet experiment: Base Sepolia only");
        address owner = vm.envAddress("CONTRACT_OWNER");
        address issuer = vm.envAddress("ISSUER_ADDRESS");
        require(owner != issuer, "owner and issuer must differ");
        vm.startBroadcast();
        address hasher = _create("Poseidon2BB24Hasher.sol:Poseidon2BB24Hasher");
        address verifier = _create("KoyMembersVerifier.sol:KoyMembersVerifier");
        KoyMembersPQ members = new KoyMembersPQ(owner, issuer, IStarkVerifier(verifier), hasher);
        vm.stopBroadcast();
        console.log("HASHER=%s", hasher);
        console.log("VERIFIER=%s", verifier);
        console.log("MEMBERS_PQ=%s", address(members));
    }

    /// @dev Built with other compiler settings, so it cannot be imported.
    function _create(string memory artifact) private returns (address at) {
        bytes memory code = vm.getCode(artifact);
        assembly ("memory-safe") {
            at := create(0, add(code, 32), mload(code))
        }
        require(at != address(0), "create failed");
    }
}
