// SPDX-License-Identifier: MIT OR Apache-2.0
pragma solidity 0.8.28;

import {Signs} from "./KoyAttestations.t.sol";
import {KoyMembers} from "../src/KoyMembers.sol";
import {KoyIssuers} from "../src/KoyIssuers.sol";
import {ISemaphore} from "../src/ISemaphore.sol";

/// Real Groth16 proof (packages/crypto/scripts/fixture.ts) checked by the Semaphore
/// contract that is actually deployed on Base Sepolia, at a pinned block.
contract KoyMembersForkTest is Signs {
    uint256 constant KEY = 0xA11CE;
    address constant AT = 0x00000000000000000000000000000000004B6f79;
    address constant SEMAPHORE = 0xC10E5102A2Cc077BE3B9740Fc0Ad7e27Ff8E0245;
    address issuer = vm.addr(KEY);
    address owner = makeAddr("owner");
    KoyMembers k = KoyMembers(AT);
    ISemaphore.SemaphoreProof proof;
    bytes32 topic;
    uint256[] members;

    function setUp() public {
        vm.createSelectFork(vm.envOr("BASE_SEPOLIA_RPC_URL", string("https://sepolia.base.org")), 71_265_000);
        deployCodeTo("KoyMembers.sol:KoyMembers", abi.encode(owner, issuer, SEMAPHORE), AT);
        string memory j = vm.readFile("test/fixtures/endorsement.json");
        topic = vm.parseJsonBytes32(j, ".topic");
        members = vm.parseJsonUintArray(j, ".members");
        uint256[] memory p = vm.parseJsonUintArray(j, ".points");
        proof.merkleTreeDepth = vm.parseJsonUint(j, ".depth");
        proof.merkleTreeRoot = vm.parseJsonUint(j, ".root");
        proof.nullifier = vm.parseJsonUint(j, ".nullifier");
        proof.message = vm.parseJsonUint(j, ".message");
        proof.scope = vm.parseJsonUint(j, ".scope");
        for (uint256 i; i < 8; i++) {
            proof.points[i] = p[i];
        }
    }

    function add(bytes32 key, uint256 commitment, uint256 signer) internal {
        bytes32 h = keccak256(abi.encode(keccak256("Member(bytes32 memberKey,uint256 commitment)"), key, commitment));
        bytes memory sig = sign(signer, digest("KOY Members", AT, block.chainid, h));
        k.addMember(key, commitment, issuer, sig);
    }

    function addAll() internal {
        for (uint256 i; i < members.length; i++) {
            add(bytes32(i + 1), members[i], KEY);
        }
    }

    function test_realProofIsAcceptedOnceAndOwnerCannotPauseIt() public {
        addAll();
        vm.prank(owner);
        k.pause();
        vm.expectEmit(AT);
        emit KoyMembers.Endorsed(topic, proof.nullifier);
        k.endorse(topic, proof);
        vm.expectRevert(bytes4(keccak256("Semaphore__YouAreUsingTheSameNullifierTwice()")));
        k.endorse(topic, proof);
    }

    function test_tamperedProofIsRejected() public {
        addAll();
        proof.nullifier += 1;
        vm.expectRevert(bytes4(keccak256("Semaphore__InvalidProof()")));
        k.endorse(topic, proof);
    }

    function test_proofCannotMoveToAnotherTopicOrMessage() public {
        addAll();
        bytes32 other = keccak256("other");
        vm.expectRevert(abi.encodeWithSelector(KoyMembers.WrongScope.selector, k.scopeOf(other), proof.scope));
        k.endorse(other, proof);
        // Rewriting the scope to fit the other topic breaks the proof itself.
        proof.scope = k.scopeOf(other);
        vm.expectRevert(bytes4(keccak256("Semaphore__InvalidProof()")));
        k.endorse(other, proof);
        proof.message = 2;
        vm.expectRevert(KoyMembers.WrongMessage.selector);
        k.endorse(other, proof);
    }

    function test_proofFromAnotherGroupIsRejected() public {
        add(bytes32(uint256(1)), members[0], KEY);
        vm.expectRevert(bytes4(keccak256("Semaphore__MerkleTreeRootIsNotPartOfTheGroup()")));
        k.endorse(topic, proof);
    }

    function test_membershipNeedsIssuerAndIsUniquePerAccount() public {
        vm.expectRevert(abi.encodeWithSelector(KoyIssuers.NotIssuer.selector, issuer));
        this.addExternal(bytes32(uint256(1)), members[0], 0xBAD);
        add(bytes32(uint256(1)), members[0], KEY);
        vm.expectRevert(abi.encodeWithSelector(KoyMembers.AlreadyRegistered.selector, bytes32(uint256(1))));
        this.addExternal(bytes32(uint256(1)), members[1], KEY);
    }

    function addExternal(bytes32 key, uint256 commitment, uint256 signer) external {
        add(key, commitment, signer);
    }
}
