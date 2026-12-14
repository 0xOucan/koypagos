// SPDX-License-Identifier: MIT OR Apache-2.0
pragma solidity 0.8.28;

import {Test} from "forge-std/Test.sol";
import {Pausable} from "@openzeppelin/contracts/utils/Pausable.sol";
import {Ownable} from "@openzeppelin/contracts/access/Ownable.sol";
import {KoyAttestations as K} from "../src/KoyAttestations.sol";
import {KoyIssuers} from "../src/KoyIssuers.sol";

abstract contract Signs is Test {
    /// Independent EIP-712 digest: it does not call into the contract under test.
    function digest(string memory name, address target, uint256 chainId, bytes32 structHash)
        internal
        pure
        returns (bytes32)
    {
        bytes32 domain = keccak256(
            abi.encode(
                keccak256("EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)"),
                keccak256(bytes(name)),
                keccak256("1"),
                chainId,
                target
            )
        );
        return keccak256(abi.encodePacked("\x19\x01", domain, structHash));
    }

    function sign(uint256 key, bytes32 d) internal pure returns (bytes memory) {
        (uint8 v, bytes32 r, bytes32 s) = vm.sign(key, d);
        return abi.encodePacked(r, s, v);
    }

    function structHash(K.Attestation memory a) internal pure returns (bytes32) {
        return keccak256(
            abi.encode(
                keccak256("Attestation(bytes32 uid,bytes32 subject,uint8 kind,uint64 issuedAt)"),
                a.uid,
                a.subject,
                uint8(a.kind),
                a.issuedAt
            )
        );
    }
}

contract KoyAttestationsTest is Signs {
    uint256 constant KEY = 0xA11CE;
    address owner = makeAddr("owner");
    address issuer = vm.addr(KEY);
    K k;

    function setUp() public {
        vm.warp(1_800_000_000);
        k = new K(owner, issuer);
    }

    function sample() internal view returns (K.Attestation memory) {
        return K.Attestation(keccak256("uid"), keccak256("subject"), K.Kind.GoodsCompleted, uint64(block.timestamp));
    }

    function signed(K.Attestation memory a) internal view returns (bytes memory) {
        return sign(KEY, digest("KOY", address(k), block.chainid, structHash(a)));
    }

    function testFuzz_anyoneCanSubmitASignedFactExactlyOnce(address caller, bytes32 uid, bytes32 subject, uint8 kind)
        public
    {
        K.Attestation memory a = K.Attestation(uid, subject, K.Kind(bound(kind, 0, 5)), uint64(block.timestamp));
        bytes memory sig = signed(a);
        vm.expectEmit(address(k));
        emit K.Attested(uid, subject, a.kind, a.issuedAt, issuer);
        vm.prank(caller);
        k.attest(a, issuer, sig);
        vm.expectRevert(abi.encodeWithSelector(K.AlreadyAttested.selector, uid));
        k.attest(a, issuer, sig);
    }

    function testFuzz_anyAlteredFieldInvalidatesTheSignature(uint8 field) public {
        K.Attestation memory a = sample();
        bytes memory sig = signed(a);
        field = uint8(bound(field, 0, 3));
        if (field == 0) a.uid = keccak256("x");
        if (field == 1) a.subject = keccak256("x");
        if (field == 2) a.kind = K.Kind.UnresolvedRequest;
        if (field == 3) a.issuedAt -= 1;
        vm.expectRevert(abi.encodeWithSelector(KoyIssuers.NotIssuer.selector, issuer));
        k.attest(a, issuer, sig);
    }

    function test_signatureIsBoundToContractAndChain() public {
        K.Attestation memory a = sample();
        bytes memory sig = signed(a);
        K other = new K(owner, issuer);
        vm.expectRevert(abi.encodeWithSelector(KoyIssuers.NotIssuer.selector, issuer));
        other.attest(a, issuer, sig);
        vm.chainId(8453);
        vm.expectRevert(abi.encodeWithSelector(KoyIssuers.NotIssuer.selector, issuer));
        k.attest(a, issuer, sig);
    }

    function testFuzz_unauthorizedSignerIsRejected(uint256 key) public {
        key = bound(key, 1, type(uint128).max);
        vm.assume(key != KEY);
        K.Attestation memory a = sample();
        bytes memory sig = sign(key, digest("KOY", address(k), block.chainid, structHash(a)));
        vm.expectRevert(abi.encodeWithSelector(KoyIssuers.NotIssuer.selector, vm.addr(key)));
        k.attest(a, vm.addr(key), sig);
        vm.expectRevert(abi.encodeWithSelector(KoyIssuers.NotIssuer.selector, issuer));
        k.attest(a, issuer, sig);
    }

    function test_issuerRotation() public {
        uint256 newKey = 0xB0B;
        K.Attestation memory a = sample();
        bytes memory oldSig = signed(a);
        vm.startPrank(owner);
        k.setIssuer(issuer, false);
        k.setIssuer(vm.addr(newKey), true);
        vm.stopPrank();
        vm.expectRevert(abi.encodeWithSelector(KoyIssuers.NotIssuer.selector, issuer));
        k.attest(a, issuer, oldSig);
        k.attest(a, vm.addr(newKey), sign(newKey, digest("KOY", address(k), block.chainid, structHash(a))));
        assertEq(k.issuerOf(a.uid), vm.addr(newKey));
    }

    function test_revocationNeedsTheOriginalFactAndUpdatesTheProfile() public {
        K.Attestation memory a = sample();
        bytes memory sig = signed(a);
        vm.prank(issuer);
        vm.expectRevert(abi.encodeWithSelector(K.UnknownAttestation.selector, a.uid));
        k.revoke(a, sig);
        k.attest(a, issuer, sig);
        vm.expectRevert(abi.encodeWithSelector(KoyIssuers.NotIssuer.selector, address(this)));
        k.revoke(a, sig);
        // Another subject cannot lose a fact that was never theirs.
        K.Attestation memory wrong = sample();
        wrong.subject = keccak256("victim");
        vm.prank(issuer);
        vm.expectRevert(abi.encodeWithSelector(KoyIssuers.NotIssuer.selector, issuer));
        k.revoke(wrong, sig);
        // A retired issuer's facts can still be corrected.
        vm.startPrank(owner);
        k.setIssuer(issuer, false);
        k.revoke(a, sig);
        vm.expectRevert(abi.encodeWithSelector(K.AlreadyRevoked.selector, a.uid));
        k.revoke(a, sig);
        vm.stopPrank();
        assertTrue(k.isRevoked(a.uid));
        assertEq(k.issuerOf(a.uid), issuer);
        assertEq(k.countsOf(a.subject)[uint8(a.kind)], 0);
    }

    /// The packed slot must match a plain count for any order of facts and revocations.
    function testFuzz_countersMatchAnIndependentCount(uint8[24] calldata kinds, uint24 revokeMask) public {
        uint32[6] memory expected;
        for (uint256 i; i < kinds.length; ++i) {
            uint8 kind = kinds[i] % 6;
            K.Attestation memory a =
                K.Attestation(bytes32(i + 1), keccak256("subject"), K.Kind(kind), uint64(block.timestamp));
            bytes memory sig = signed(a);
            k.attest(a, issuer, sig);
            if ((revokeMask >> i) & 1 == 1) {
                vm.prank(issuer);
                k.revoke(a, sig);
            } else {
                expected[kind]++;
            }
        }
        uint32[6] memory got = k.countsOf(keccak256("subject"));
        for (uint256 i; i < 6; ++i) {
            assertEq(got[i], expected[i]);
        }
        assertEq(k.countsOf(keccak256("someone else"))[0], 0);
    }

    function testFuzz_clockSkewBoundary(uint64 ahead) public {
        K.Attestation memory a = sample();
        ahead = uint64(bound(ahead, 0, 365 days));
        a.issuedAt += ahead;
        bytes memory sig = signed(a);
        if (ahead > 10 minutes) vm.expectRevert(abi.encodeWithSelector(K.IssuedInFuture.selector, a.issuedAt));
        k.attest(a, issuer, sig);
    }

    function test_pauseStopsNewFactsOnly() public {
        K.Attestation memory a = sample();
        vm.expectRevert(abi.encodeWithSelector(Ownable.OwnableUnauthorizedAccount.selector, address(this)));
        k.pause();
        vm.prank(owner);
        k.pause();
        bytes memory sig = signed(a);
        vm.expectRevert(Pausable.EnforcedPause.selector);
        k.attest(a, issuer, sig);
        vm.prank(owner);
        k.unpause();
        k.attest(a, issuer, sig);
    }
}
