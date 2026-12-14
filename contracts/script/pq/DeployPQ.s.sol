// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {Script, console} from "forge-std/Script.sol";
import {KoyAttestationsPQ} from "../../src/pq/KoyAttestationsPQ.sol";
import {IStarkVerifier, KoyMembersPQ} from "../../src/pq/KoyMembersPQ.sol";

/// `--account <keystore>` only pays the gas: it gets no power over the contracts. Their owner and
/// issuer are SLH-DSA public keys, printed by `koy-sign keygen FILE`.
contract DeployPQ is Script {
    function run() external {
        require(block.chainid == 84532, "KOY v0.1 deploys to Base Sepolia only");
        bytes32 owner = vm.envBytes32("PQ_OWNER");
        bytes32 issuer = vm.envBytes32("PQ_ISSUER");
        vm.startBroadcast();
        address hasher = _create("Poseidon2BB24Hasher.sol:Poseidon2BB24Hasher");
        address verifier = _create("KoyMembersVerifier.sol:KoyMembersVerifier");
        KoyMembersPQ members = new KoyMembersPQ(owner, issuer, IStarkVerifier(verifier), hasher);
        KoyAttestationsPQ attestations = new KoyAttestationsPQ(owner, issuer);
        vm.stopBroadcast();
        console.log("HASHER=%s", hasher);
        console.log("VERIFIER=%s", verifier);
        console.log("ATTESTATION_REGISTRY_ADDRESS=%s", address(attestations));
        console.log("MEMBERS_ADDRESS=%s", address(members));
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
