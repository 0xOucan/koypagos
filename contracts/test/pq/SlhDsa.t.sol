// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {SlhDsa} from "../../src/pq/SlhDsa.sol";
import {Signs} from "./Signs.sol";

contract Harness {
    function verify(bytes32 pk, bytes32 message, bytes calldata sig) external view returns (bool) {
        return SlhDsa.verify(pk, message, sig);
    }

    function verifyEncoded(bytes32 pk, bytes calldata encoded, bytes calldata sig) external view returns (bool) {
        return SlhDsa.verifyEncoded(pk, encoded, sig);
    }
}

contract SlhDsaTest is Signs {
    Harness h = new Harness();

    /// NIST's ACVP vectors for SLH-DSA-SHA2-128s verification, pure and internal interfaces.
    function test_nist_vectors() public {
        bytes memory raw = vm.readFileBinary("test/fixtures/pq/slhdsa-acvp.bin");
        uint256 n = _u32(raw, 0);
        uint256 o = 4;
        uint256 valid;
        for (uint256 i; i < n; ++i) {
            bytes32 pk = bytes32(_slice(raw, o, 32));
            (uint256 ok, uint256 m, uint256 s) = (_u32(raw, o + 32), _u32(raw, o + 36), _u32(raw, o + 40));
            o += 44;
            bool got = h.verifyEncoded(pk, _slice(raw, o, m), _slice(raw, o + m, s));
            assertEq(got, ok == 1, vm.toString(i));
            if (got) ++valid;
            o += m + s;
        }
        assertEq(o, raw.length);
        assertEq(n, 28);
        assertEq(valid, 4);
    }

    /// Signatures from an independent implementation (RustCrypto), other keys and messages.
    function test_agrees_with_the_signer() public {
        uint256 most;
        for (uint256 i = 1; i <= 40; ++i) {
            (bytes32 pk, bytes32 m) = (_public(i), keccak256(abi.encode(i)));
            bytes memory sig = _sign(i, m);
            uint256 gas = gasleft();
            bool ok = h.verify(pk, m, sig);
            gas -= gasleft();
            if (gas > most) most = gas;
            assertTrue(ok);
            assertFalse(h.verify(pk, bytes32(uint256(m) ^ 1), sig));
            assertFalse(h.verify(bytes32(uint256(pk) ^ 1), m, sig));
            assertFalse(h.verify(bytes32(uint256(pk) ^ (1 << 255)), m, sig));
        }
        emit log_named_uint("most gas to verify", most);
    }

    /// Every one of the 491 words of 16 bytes matters.
    function test_any_altered_word_is_refused() public {
        (bytes32 pk, bytes32 m) = (_public(1), keccak256("m"));
        bytes memory sig = _sign(1, m);
        assertTrue(h.verify(pk, m, sig));
        for (uint256 i; i < sig.length; i += 16) {
            uint256 at = i + uint256(keccak256(abi.encode(i))) % 16;
            bytes1 was = sig[at];
            sig[at] = was ^ bytes1(uint8(1 << (i / 16 % 8)));
            assertFalse(h.verify(pk, m, sig), vm.toString(at));
            sig[at] = was;
        }
        assertTrue(h.verify(pk, m, sig));
        assertFalse(h.verify(pk, m, bytes.concat(sig, hex"00")));
        assertFalse(h.verify(pk, m, _slice(sig, 0, sig.length - 1)));
        assertFalse(h.verify(pk, m, ""));
    }

    function _u32(bytes memory raw, uint256 o) private pure returns (uint256 v) {
        assembly ("memory-safe") {
            v := shr(224, mload(add(add(raw, 32), o)))
        }
    }

    function _slice(bytes memory raw, uint256 from, uint256 len) private pure returns (bytes memory out) {
        out = new bytes(len);
        assembly ("memory-safe") {
            mcopy(add(out, 32), add(add(raw, 32), from), len)
        }
    }
}
