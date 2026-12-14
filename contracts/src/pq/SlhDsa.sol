// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

/// @notice Verifies SLH-DSA-SHA2-128s signatures (FIPS 205), NIST's stateless hash-based scheme.
/// Security rests on SHA-256 alone: no elliptic curve, no pairing, no lattice.
/// @dev n=16, h=63, d=7, h'=9, a=12, k=14, w=16. A signature has 7,856 bytes. Unaudited.
/// The public key is one word: PK.seed in the high 16 bytes, PK.root in the low 16.
library SlhDsa {
    uint256 internal constant SIGNATURE_LENGTH = 7856;
    uint256 private constant FORS_LENGTH = 2912;
    uint256 private constant XMSS_LENGTH = 704;

    /// @notice Pure signature with an empty context over a 32-byte message.
    function verify(bytes32 publicKey, bytes32 message, bytes calldata signature) internal view returns (bool) {
        return verifyEncoded(publicKey, abi.encodePacked(uint16(0), message), signature);
    }

    /// @param encoded M' of FIPS 205, section 10.2: 0x00, the context's length, the context and the message.
    function verifyEncoded(bytes32 publicKey, bytes memory encoded, bytes calldata signature)
        internal
        view
        returns (bool)
    {
        if (signature.length != SIGNATURE_LENGTH) return false;
        // H_msg: MGF1-SHA-256(R || seed || SHA-256(R || seed || root || M'), 30).
        bytes32 r = bytes32(signature[:16]);
        bytes32 inner = sha256(abi.encodePacked(bytes16(r), publicKey, encoded));
        uint256 digest = uint256(sha256(abi.encodePacked(bytes16(r), bytes16(publicKey), inner, uint32(0))));
        uint256 tree = (digest >> 32) & ((1 << 54) - 1);
        uint256 leaf = (digest >> 16) & 0x1ff;

        uint256 start;
        uint256 buffer;
        uint256 wide;
        // Two hash inputs that begin with PK.seed and 48 zero bytes: one for short messages, one for
        // the 14 FORS roots or the 35 WOTS+ chain ends.
        assembly ("memory-safe") {
            start := signature.offset
            buffer := mload(0x40)
            wide := add(buffer, 0xa0)
            mstore(0x40, add(wide, 0x2a0))
            let seed := and(publicKey, not(0xffffffffffffffffffffffffffffffff))
            mstore(buffer, seed)
            mstore(add(buffer, 0x20), 0)
            mstore(wide, seed)
            mstore(add(wide, 0x20), 0)
        }
        bytes32 node = _fors(start + 16, buffer, wide, digest >> 88, (tree << 184) | (leaf << 144));
        for (uint256 layer; layer < 7; ++layer) {
            node = _xmss(start + 16 + FORS_LENGTH + layer * XMSS_LENGTH, buffer, wide, node, leaf, (layer << 248) | (tree << 184));
            leaf = tree & 0x1ff;
            tree >>= 9;
        }
        return node == publicKey << 128;
    }

    /// @dev The FORS public key. `indices` holds 14 indices of 12 bits; `adrs` the tree and key pair.
    function _fors(uint256 sig, uint256 buffer, uint256 wide, uint256 indices, uint256 adrs)
        private
        view
        returns (bytes32 node)
    {
        assembly ("memory-safe") {
            let high := not(0xffffffffffffffffffffffffffffffff)
            let base := or(adrs, shl(176, 3)) // FORS_TREE
            let ends := add(wide, 86)
            for { let i := 0 } lt(i, 14) { i := add(i, 1) } {
                // The leaf's index within all 14 trees.
                let idx := or(shl(12, i), and(shr(mul(12, sub(13, i)), indices), 0xfff))
                mstore(add(buffer, 64), or(base, shl(80, idx)))
                mstore(add(buffer, 86), and(calldataload(sig), high))
                if iszero(staticcall(gas(), 2, buffer, 102, 0, 32)) { revert(0, 0) }
                node := and(mload(0), high)
                sig := add(sig, 16)
                for { let z := 1 } lt(z, 13) { z := add(z, 1) } {
                    let sibling := and(calldataload(sig), high)
                    mstore(add(buffer, 64), or(base, or(shl(112, z), shl(80, shr(1, idx)))))
                    switch and(idx, 1)
                    case 0 {
                        mstore(add(buffer, 86), node)
                        mstore(add(buffer, 102), sibling)
                    }
                    default {
                        mstore(add(buffer, 86), sibling)
                        mstore(add(buffer, 102), node)
                    }
                    if iszero(staticcall(gas(), 2, buffer, 118, 0, 32)) { revert(0, 0) }
                    node := and(mload(0), high)
                    idx := shr(1, idx)
                    sig := add(sig, 16)
                }
                mstore(add(ends, shl(4, i)), node)
            }
            // FORS_ROOTS. The address ends where the roots begin, so it is written without touching them.
            let first := mload(ends)
            mstore(add(wide, 64), or(adrs, shl(176, 4)))
            mstore(ends, first)
            if iszero(staticcall(gas(), 2, wide, 310, 0, 32)) { revert(0, 0) }
            node := and(mload(0), high)
        }
    }

    /// @dev The root of one XMSS tree: the WOTS+ key that signed `message`, then 9 levels.
    function _xmss(uint256 sig, uint256 buffer, uint256 wide, bytes32 message, uint256 leaf, uint256 adrs)
        private
        view
        returns (bytes32 node)
    {
        assembly ("memory-safe") {
            let high := not(0xffffffffffffffffffffffffffffffff)
            // 32 digits of the message and 3 of its checksum, the first digit in the highest bits.
            let digits := shr(128, message)
            let sum := 480
            for { let i := 0 } lt(i, 128) { i := add(i, 4) } { sum := sub(sum, and(shr(i, digits), 15)) }
            digits := or(shl(12, digits), sum)

            let base := or(adrs, shl(144, leaf)) // WOTS_HASH
            let ends := add(wide, 86)
            for { let i := 0 } lt(i, 35) { i := add(i, 1) } {
                node := and(calldataload(sig), high)
                let chain := or(base, shl(112, i))
                for { let j := and(shr(mul(4, sub(34, i)), digits), 15) } lt(j, 15) { j := add(j, 1) } {
                    mstore(add(buffer, 64), or(chain, shl(80, j)))
                    mstore(add(buffer, 86), node)
                    if iszero(staticcall(gas(), 2, buffer, 102, 0, 32)) { revert(0, 0) }
                    node := and(mload(0), high)
                }
                mstore(add(ends, shl(4, i)), node)
                sig := add(sig, 16)
            }
            let first := mload(ends)
            mstore(add(wide, 64), or(base, shl(176, 1))) // WOTS_PK
            mstore(ends, first)
            if iszero(staticcall(gas(), 2, wide, 646, 0, 32)) { revert(0, 0) }
            node := and(mload(0), high)

            base := or(adrs, shl(176, 2)) // TREE
            for { let z := 1 } lt(z, 10) { z := add(z, 1) } {
                let sibling := and(calldataload(sig), high)
                mstore(add(buffer, 64), or(base, or(shl(112, z), shl(80, shr(1, leaf)))))
                switch and(leaf, 1)
                case 0 {
                    mstore(add(buffer, 86), node)
                    mstore(add(buffer, 102), sibling)
                }
                default {
                    mstore(add(buffer, 86), sibling)
                    mstore(add(buffer, 102), node)
                }
                if iszero(staticcall(gas(), 2, buffer, 118, 0, 32)) { revert(0, 0) }
                node := and(mload(0), high)
                leaf := shr(1, leaf)
                sig := add(sig, 16)
            }
        }
    }
}
