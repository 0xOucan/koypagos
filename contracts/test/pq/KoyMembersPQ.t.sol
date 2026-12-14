// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {Test} from "forge-std/Test.sol";
import {IStarkVerifier, KoyMembersPQ} from "../../src/pq/KoyMembersPQ.sol";

abstract contract PqTest is Test {
    string constant DIR = "test/fixtures/pq/";

    /// The verifier and the hasher are built with their own compiler settings: deployed, not imported.
    function _verifier() internal returns (IStarkVerifier) {
        return IStarkVerifier(deployCode("KoyMembersVerifier.sol:KoyMembersVerifier"));
    }

    function _hasher() internal returns (address) {
        return deployCode("Poseidon2BB24Hasher.sol:Poseidon2BB24Hasher");
    }
}

/// The same proofs and mutations, judged by the Rust verifier and by the contract.
contract KoyMembersVerifierTest is PqTest {
    function test_rust_and_solidity_agree() public {
        IStarkVerifier verifier = _verifier();
        bytes memory raw = vm.readFileBinary(string.concat(DIR, "corpus.bin"));
        (uint256 n, uint256 o) = _read(raw, 0);
        uint256[][] memory pvs = new uint256[][](n);
        bytes[] memory proofs = new bytes[](n);
        for (uint256 i; i < n; ++i) {
            pvs[i] = new uint256[](24);
            for (uint256 k; k < 24; ++k) {
                (pvs[i][k], o) = _read(raw, o);
            }
            uint256 len;
            (len, o) = _read(raw, o);
            proofs[i] = _slice(raw, o, len);
            o += len;
        }
        (n, o) = _read(raw, o);
        uint256 accepted;
        uint256 most;
        for (uint256 i; i < n; ++i) {
            uint256 h;
            uint256 a;
            uint256 b;
            (h, o) = _read(raw, o);
            (a, o) = _read(raw, o);
            (b, o) = _read(raw, o);
            (uint256[] memory pv, bytes memory proof) = _edit(pvs, proofs, h >> 16, h & 0xff, a, b);
            uint256 gas = gasleft();
            (bool ok,) = address(verifier).staticcall(abi.encodeCall(IStarkVerifier.verify, (proof, pv)));
            gas -= gasleft();
            if (ok && gas > most) most = gas;
            assertEq(ok, (h >> 8) & 0xff == 1, string.concat("case ", vm.toString(i)));
            if (ok) ++accepted;
        }
        emit log_named_uint("cases", n);
        emit log_named_uint("accepted", accepted);
        emit log_named_uint("most gas to accept", most);
        assertEq(accepted, 4);
        assertGt(n, 500);
    }

    function _read(bytes memory raw, uint256 o) internal pure returns (uint256 v, uint256 next) {
        assembly ("memory-safe") {
            v := shr(224, mload(add(add(raw, 32), o)))
        }
        next = o + 4;
    }

    function _slice(bytes memory raw, uint256 from, uint256 len) internal pure returns (bytes memory out) {
        out = new bytes(len);
        assembly ("memory-safe") {
            mcopy(add(out, 32), add(add(raw, 32), from), len)
        }
    }

    function _edit(uint256[][] memory pvs, bytes[] memory proofs, uint256 base, uint256 op, uint256 a, uint256 b)
        internal
        pure
        returns (uint256[] memory pv, bytes memory proof)
    {
        uint256[] memory from = pvs[op == 5 ? a : base];
        uint256 count = op == 7 ? a : 24;
        pv = new uint256[](count);
        for (uint256 k; k < count; ++k) {
            pv[k] = from[k];
        }
        proof = _slice(proofs[base], 0, op == 2 ? a : proofs[base].length);
        if (op == 1) proof[a] ^= bytes1(uint8(b));
        if (op == 3) proof = bytes.concat(proof, hex"00");
        if (op == 4) pv[a] = b;
        if (op == 6) {
            for (uint256 k; k < 4; ++k) {
                proof[a + k] = bytes1(uint8(b >> (24 - 8 * k)));
            }
        }
    }
}

contract KoyMembersPQTest is PqTest {
    /// The fixtures are proofs for a contract at this address on chain 84532.
    address constant AT = 0x00000000000000000000000000000000004b4f59;
    bytes32 constant CAFE = bytes32(uint256(0xCAFE));
    bytes32 constant PARK = bytes32(uint256(0x9A4C));

    KoyMembersPQ members;
    address owner = makeAddr("owner");
    uint256 issuerKey = 0xA11CE;
    address issuer = vm.addr(issuerKey);

    function setUp() public {
        vm.chainId(84532);
        deployCodeTo("KoyMembersPQ.sol:KoyMembersPQ", abi.encode(owner, issuer, _verifier(), _hasher()), AT);
        members = KoyMembersPQ(AT);
    }

    function _sign(uint256 key, bytes32 memberKey, uint256 commitment) internal view returns (bytes memory) {
        (, string memory name, string memory version, uint256 chainId, address at,,) = members.eip712Domain();
        bytes32 domain = keccak256(
            abi.encode(
                keccak256("EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)"),
                keccak256(bytes(name)),
                keccak256(bytes(version)),
                chainId,
                at
            )
        );
        bytes32 message =
            keccak256(abi.encode(keccak256("Member(bytes32 memberKey,uint256 commitment)"), memberKey, commitment));
        (uint8 v, bytes32 r, bytes32 s) = vm.sign(key, keccak256(abi.encodePacked(hex"1901", domain, message)));
        return abi.encodePacked(r, s, v);
    }

    function _add(uint256 commitment) internal {
        bytes32 key = keccak256(abi.encode(commitment));
        members.addMember(key, commitment, issuer, _sign(issuerKey, key, commitment));
    }

    function _load(string memory name) internal view returns (uint256[] memory w, bytes memory proof) {
        bytes memory raw = vm.readFileBinary(string.concat(DIR, name, "/words.bin"));
        w = new uint256[](raw.length / 32);
        for (uint256 i; i < w.length; ++i) {
            assembly ("memory-safe") {
                mstore(add(add(w, 32), mul(i, 32)), mload(add(add(raw, 32), mul(i, 32))))
            }
        }
        proof = vm.readFileBinary(string.concat(DIR, name, "/proof.bin"));
    }

    /// Adds the fixture's members; the tree's root must be the one the Rust client computed.
    function _join(string memory name) internal returns (uint256 root, uint256 nullifier, bytes memory proof) {
        uint256[] memory w;
        (w, proof) = _load(name);
        for (uint256 i = 2 + members.size(); i < w.length; ++i) {
            _add(w[i]);
        }
        (root, nullifier) = (w[0], w[1]);
        assertEq(members.root(), root);
    }

    function test_member_endorses_once_per_topic() public {
        (uint256 root, uint256 nf, bytes memory proof) = _join("cafe");
        vm.expectEmit(true, true, true, true);
        emit KoyMembersPQ.Endorsed(CAFE, nf);
        uint256 gas = gasleft();
        members.endorse(CAFE, root, nf, proof);
        emit log_named_uint("endorse gas, without the transaction's calldata", gas - gasleft());
        emit log_named_uint("proof bytes", proof.length);
        assertTrue(members.isUsed(CAFE, nf));

        vm.expectRevert(abi.encodeWithSelector(KoyMembersPQ.AlreadyEndorsed.selector, CAFE, nf));
        members.endorse(CAFE, root, nf, proof);

        // Another proof by the same member, made after the group grew: the same nullifier.
        (uint256 root2, uint256 nf2, bytes memory proof2) = _join("cafe-again");
        assertTrue(root2 != root && keccak256(proof2) != keccak256(proof));
        assertEq(nf2, nf);
        vm.expectRevert(abi.encodeWithSelector(KoyMembersPQ.AlreadyEndorsed.selector, CAFE, nf));
        members.endorse(CAFE, root2, nf2, proof2);

        // The member may endorse another topic, and nothing ties the two.
        (uint256 root3, uint256 nf3, bytes memory proof3) = _join("park");
        assertTrue(nf3 != nf);
        members.endorse(PARK, root3, nf3, proof3);
    }

    function test_a_proof_serves_no_other_topic_nullifier_or_root() public {
        (uint256 root, uint256 nf, bytes memory proof) = _join("cafe");
        vm.expectRevert();
        members.endorse(PARK, root, nf, proof);
        vm.expectRevert();
        members.endorse(CAFE, root, nf + 1, proof);
        // The same nullifier written with a lane above the field is not a second one.
        vm.expectRevert();
        members.endorse(CAFE, root, nf + 2013265921, proof);
        vm.expectRevert(abi.encodeWithSelector(KoyMembersPQ.UnknownRoot.selector, root + 1));
        members.endorse(CAFE, root + 1, nf, proof);
        vm.expectRevert(abi.encodeWithSelector(KoyMembersPQ.UnknownRoot.selector, 0));
        members.endorse(CAFE, 0, nf, proof);
        proof[proof.length / 2] ^= 0x01;
        vm.expectRevert();
        members.endorse(CAFE, root, nf, proof);
        assertFalse(members.isUsed(CAFE, nf));
        assertFalse(members.isUsed(PARK, nf));
    }

    function test_a_proof_serves_no_other_contract_or_chain() public {
        (uint256 root, uint256 nf, bytes memory proof) = _join("cafe");
        vm.chainId(1);
        vm.expectRevert();
        members.endorse(CAFE, root, nf, proof);
        vm.chainId(84532);
        members.endorse(CAFE, root, nf, proof);
    }

    function test_a_replaced_root_expires() public {
        (uint256 root, uint256 nf, bytes memory proof) = _join("cafe");
        _add(1);
        uint256 until = block.timestamp + members.ROOT_DURATION();
        vm.warp(until + 1);
        vm.expectRevert(abi.encodeWithSelector(KoyMembersPQ.UnknownRoot.selector, root));
        members.endorse(CAFE, root, nf, proof);
        vm.warp(until);
        members.endorse(CAFE, root, nf, proof);
        // The current root never expires.
        vm.warp(until + 3650 days);
        assertTrue(members.isValidRoot(members.root()));
    }

    function test_the_issuer_decides_who_joins() public {
        bytes memory sig = _sign(0xBAD, CAFE, 1);
        vm.expectRevert(abi.encodeWithSignature("NotIssuer(address)", issuer));
        members.addMember(CAFE, 1, issuer, sig);
        address bad = vm.addr(0xBAD);
        vm.expectRevert(abi.encodeWithSignature("NotIssuer(address)", bad));
        members.addMember(CAFE, 1, bad, sig);
        sig = _sign(issuerKey, CAFE, 1);
        members.addMember(CAFE, 1, issuer, sig);
        vm.expectRevert(abi.encodeWithSelector(KoyMembersPQ.AlreadyRegistered.selector, CAFE));
        members.addMember(CAFE, 1, issuer, sig);
        // A commitment that is not eight field lanes cannot enter the tree.
        sig = _sign(issuerKey, PARK, type(uint256).max);
        vm.expectRevert(KoyMembersPQ.HashFailed.selector);
        members.addMember(PARK, type(uint256).max, issuer, sig);
    }

    function test_pause_stops_joining_but_not_endorsing() public {
        (uint256 root, uint256 nf, bytes memory proof) = _join("cafe");
        vm.prank(owner);
        members.pause();
        vm.expectRevert(abi.encodeWithSignature("EnforcedPause()"));
        members.addMember(CAFE, 1, issuer, "");
        members.endorse(CAFE, root, nf, proof);
    }

    function test_an_empty_group_has_no_root() public view {
        assertFalse(members.isValidRoot(0));
    }

    /// The tree grows as the reference does: every leaf's level-by-level fold, rebuilt from scratch.
    function test_tree_matches_a_rebuild() public {
        uint256[] memory leaves = new uint256[](0);
        uint256 most;
        for (uint256 i = 1; i <= 33; ++i) {
            uint256 gas = gasleft();
            _add(i);
            gas -= gasleft();
            if (gas > most) most = gas;
            uint256[] memory grown = new uint256[](i);
            for (uint256 k; k + 1 < i; ++k) {
                grown[k] = leaves[k];
            }
            grown[i - 1] = _h(i, 0, 8);
            leaves = grown;
            uint256[] memory level = leaves;
            while (level.length > 1) {
                uint256[] memory up = new uint256[]((level.length + 1) / 2);
                for (uint256 k; k < up.length; ++k) {
                    up[k] = 2 * k + 1 < level.length ? _h(level[2 * k], level[2 * k + 1], 1) : level[2 * k];
                }
                level = up;
            }
            assertEq(members.root(), level[0]);
            assertEq(members.size(), i);
        }
        emit log_named_uint("most gas to join, with the test's signing", most);
    }

    function _h(uint256 a, uint256 b, uint256 tag) internal view returns (uint256) {
        (bool ok, bytes memory out) = members.hasher().staticcall(abi.encodePacked(a, b, tag));
        assertTrue(ok);
        return abi.decode(out, (uint256));
    }
}
