// SPDX-License-Identifier: MIT OR Apache-2.0
pragma solidity 0.8.28;

import {Script, console} from "forge-std/Script.sol";
import {KoyAttestations} from "../src/KoyAttestations.sol";
import {KoyMembers} from "../src/KoyMembers.sol";
import {ISemaphore} from "../src/ISemaphore.sol";

/// Signing uses `--account <keystore>`; no key is ever read from a file or variable.
contract Deploy is Script {
    /// @dev Semaphore v4 on Base Sepolia, from @semaphore-protocol/utils 4.14.5.
    address constant SEMAPHORE = 0xC10E5102A2Cc077BE3B9740Fc0Ad7e27Ff8E0245;

    function run() external {
        require(block.chainid == 84532, "KOY v0.1 deploys to Base Sepolia only");
        require(SEMAPHORE.code.length > 0, "Semaphore missing");
        address owner = vm.envAddress("CONTRACT_OWNER");
        address attester = vm.envAddress("ATTESTER_ADDRESS");
        require(owner != attester, "owner and attester must differ");
        vm.startBroadcast();
        KoyAttestations attestations = new KoyAttestations(owner, attester);
        KoyMembers members = new KoyMembers(owner, attester, ISemaphore(SEMAPHORE));
        vm.stopBroadcast();
        console.log("ATTESTATION_REGISTRY_ADDRESS=%s", address(attestations));
        console.log("MEMBERS_ADDRESS=%s", address(members));
    }
}
