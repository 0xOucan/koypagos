// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {Script, console} from "forge-std/Script.sol";
import {KoyMembersPQ} from "../../src/pq/KoyMembersPQ.sol";

/// Sends the proof `members-fixtures endorse` left in test/fixtures/pq/live. Anyone may send it.
contract Endorse is Script {
    function run() external {
        KoyMembersPQ members = KoyMembersPQ(vm.envAddress("MEMBERS_PQ"));
        bytes32 topic = vm.envBytes32("TOPIC");
        bytes memory words = vm.readFileBinary("test/fixtures/pq/live/words.bin");
        bytes memory proof = vm.readFileBinary("test/fixtures/pq/live/proof.bin");
        uint256 root;
        uint256 nullifier;
        assembly ("memory-safe") {
            root := mload(add(words, 32))
            nullifier := mload(add(words, 64))
        }
        vm.broadcast();
        members.endorse(topic, root, nullifier, proof);
        require(members.isUsed(topic, nullifier));
        console.log("endorsed");
    }
}
