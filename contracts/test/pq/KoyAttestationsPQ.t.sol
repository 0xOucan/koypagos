// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {KoyAttestationsPQ as K} from "../../src/pq/KoyAttestationsPQ.sol";
import {KoyIssuersPQ as I} from "../../src/pq/KoyIssuersPQ.sol";
import {Signs} from "./Signs.sol";

contract KoyAttestationsPQTest is Signs {
    uint256 constant OWNER = 1;
    uint256 constant ISSUER = 2;
    uint256 constant OTHER = 3;
    bytes32 owner = _public(OWNER);
    bytes32 issuer = _public(ISSUER);
    bytes32 other = _public(OTHER);
    K k;

    function setUp() public {
        vm.warp(1_800_000_000);
        k = new K(owner, issuer);
    }

    function _fact(uint256 i, K.Kind kind) internal view returns (K.Attestation memory) {
        return K.Attestation(bytes32(i), keccak256("subject"), kind, uint64(block.timestamp));
    }

    function _signed(uint256 key, K.Attestation memory a) internal returns (bytes memory) {
        bytes32 t = keccak256("Attestation(bytes32 uid,bytes32 subject,uint8 kind,uint64 issuedAt)");
        return _by(key, keccak256(abi.encode(t, a.uid, a.subject, uint8(a.kind), a.issuedAt)));
    }

    function _by(uint256 key, bytes32 structHash) internal returns (bytes memory) {
        return _sign(key, _digest("KOY PQ", address(k), structHash));
    }

    function _setIssuer(bytes32 who, bool allowed, uint256 nonce) internal pure returns (bytes32) {
        return
            keccak256(
                abi.encode(keccak256("SetIssuer(bytes32 issuer,bool allowed,uint256 nonce)"), who, allowed, nonce)
            );
    }

    function _setPaused(bool paused, uint256 nonce) internal pure returns (bytes32) {
        return keccak256(abi.encode(keccak256("SetPaused(bool paused,uint256 nonce)"), paused, nonce));
    }

    function test_anyone_submits_a_signed_fact_once() public {
        K.Attestation memory a = _fact(1, K.Kind.GoodsCompleted);
        bytes memory sig = _signed(ISSUER, a);
        vm.expectEmit(address(k));
        emit K.Attested(a.uid, a.subject, a.kind, a.issuedAt, issuer);
        vm.prank(makeAddr("anyone"));
        uint256 gas = gasleft();
        k.attest(a, issuer, sig);
        emit log_named_uint("attest gas, without the transaction's calldata", gas - gasleft());
        assertEq(k.countsOf(a.subject)[3], 1);
        vm.expectRevert(abi.encodeWithSelector(K.AlreadyAttested.selector, a.uid));
        k.attest(a, issuer, sig);
    }

    function test_every_field_chain_and_contract_is_signed() public {
        K.Attestation memory a = _fact(1, K.Kind.GoodsCompleted);
        bytes memory sig = _signed(ISSUER, a);
        bytes memory refused = abi.encodeWithSelector(I.InvalidSignature.selector, issuer);
        for (uint256 i; i < 4; ++i) {
            K.Attestation memory b = _fact(1, K.Kind.GoodsCompleted);
            if (i == 0) b.uid = keccak256("x");
            if (i == 1) b.subject = keccak256("x");
            if (i == 2) b.kind = K.Kind.UnresolvedRequest;
            if (i == 3) b.issuedAt -= 1;
            vm.expectRevert(refused);
            k.attest(b, issuer, sig);
        }
        K twin = new K(owner, issuer);
        vm.expectRevert(refused);
        twin.attest(a, issuer, sig);
        vm.chainId(8453);
        vm.expectRevert(refused);
        k.attest(a, issuer, sig);
    }

    function test_only_an_issuer_key_attests() public {
        K.Attestation memory a = _fact(1, K.Kind.GoodsCompleted);
        bytes memory sig = _signed(OTHER, a);
        vm.expectRevert(abi.encodeWithSelector(I.NotIssuer.selector, other));
        k.attest(a, other, sig);
        vm.expectRevert(abi.encodeWithSelector(I.InvalidSignature.selector, issuer));
        k.attest(a, issuer, sig);
        // The owner decides who signs; it does not sign facts.
        sig = _signed(OWNER, a);
        vm.expectRevert(abi.encodeWithSelector(I.NotIssuer.selector, owner));
        k.attest(a, owner, sig);
    }

    function test_future_facts_are_refused() public {
        K.Attestation memory a = _fact(1, K.Kind.GoodsCompleted);
        a.issuedAt += 601;
        bytes memory sig = _signed(ISSUER, a);
        vm.expectRevert(abi.encodeWithSelector(K.IssuedInFuture.selector, a.issuedAt));
        k.attest(a, issuer, sig);
    }

    function test_counters_follow_facts_and_revocations() public {
        for (uint256 i; i < 6; ++i) {
            for (uint256 n; n <= i; ++n) {
                K.Attestation memory a = _fact(i * 10 + n + 1, K.Kind(i));
                k.attest(a, issuer, _signed(ISSUER, a));
            }
        }
        K.Attestation memory wrong = _fact(21, K.Kind.UnresolvedRequest);
        bytes32 revoke = keccak256(abi.encode(keccak256("Revoke(bytes32 uid)"), wrong.uid));
        bytes memory bad = _by(OTHER, revoke);
        vm.expectRevert(abi.encodeWithSelector(I.NotIssuer.selector, other));
        k.revoke(wrong, other, bad);
        bytes memory sig = _by(ISSUER, revoke);
        K.Attestation memory lie = _fact(21, K.Kind.ReviewReceived);
        vm.expectRevert(abi.encodeWithSelector(K.UnknownAttestation.selector, lie.uid));
        k.revoke(lie, issuer, sig);
        k.revoke(wrong, issuer, sig);
        vm.expectRevert(abi.encodeWithSelector(K.AlreadyRevoked.selector, wrong.uid));
        k.revoke(wrong, issuer, sig);
        uint32[6] memory c = k.countsOf(keccak256("subject"));
        for (uint256 i; i < 6; ++i) {
            assertEq(c[i], i == 2 ? 2 : i + 1);
        }
        // A revoked fact cannot come back.
        bytes memory again = _signed(ISSUER, wrong);
        vm.expectRevert(abi.encodeWithSelector(K.AlreadyAttested.selector, wrong.uid));
        k.attest(wrong, issuer, again);
    }

    function test_owner_rotates_issuers_with_single_use_signatures() public {
        bytes memory stranger = _by(OTHER, _setIssuer(other, true, 0));
        vm.expectRevert(abi.encodeWithSelector(I.InvalidSignature.selector, owner));
        k.setIssuer(other, true, stranger);
        assertEq(k.nonce(), 0);

        bytes memory add = _by(OWNER, _setIssuer(other, true, 0));
        k.setIssuer(other, true, add);
        k.setIssuer(issuer, false, _by(OWNER, _setIssuer(issuer, false, 1)));
        k.setIssuer(other, false, _by(OWNER, _setIssuer(other, false, 2)));
        // The first signature does not bring the key back.
        vm.expectRevert(abi.encodeWithSelector(I.InvalidSignature.selector, owner));
        k.setIssuer(other, true, add);
        assertFalse(k.isIssuer(other));

        K.Attestation memory a = _fact(1, K.Kind.GoodsCompleted);
        bytes memory sig = _signed(ISSUER, a);
        vm.expectRevert(abi.encodeWithSelector(I.NotIssuer.selector, issuer));
        k.attest(a, issuer, sig);
    }

    function test_owner_pauses_and_resumes() public {
        K.Attestation memory a = _fact(1, K.Kind.GoodsCompleted);
        bytes memory sig = _signed(ISSUER, a);
        k.setPaused(true, _by(OWNER, _setPaused(true, 0)));
        vm.expectRevert(abi.encodeWithSignature("EnforcedPause()"));
        k.attest(a, issuer, sig);
        k.setPaused(false, _by(OWNER, _setPaused(false, 1)));
        k.attest(a, issuer, sig);
    }

    function test_owner_moves_only_if_both_keys_sign() public {
        bytes32 move = keccak256(abi.encode(keccak256("SetOwner(bytes32 owner,uint256 nonce)"), other, 0));
        (bytes memory old, bytes memory next) = (_by(OWNER, move), _by(OTHER, move));
        vm.expectRevert(abi.encodeWithSelector(I.InvalidSignature.selector, other));
        k.setOwner(other, old, old);
        vm.expectRevert(abi.encodeWithSelector(I.InvalidSignature.selector, owner));
        k.setOwner(other, next, next);
        k.setOwner(other, old, next);
        assertEq(k.owner(), other);
        bytes memory late = _by(OWNER, _setPaused(true, 1));
        vm.expectRevert(abi.encodeWithSelector(I.InvalidSignature.selector, other));
        k.setPaused(true, late);
    }

    function test_owner_and_issuer_differ() public {
        vm.expectRevert(I.SameKey.selector);
        new K(owner, owner);
    }
}
