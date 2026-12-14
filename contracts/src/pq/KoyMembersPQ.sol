// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {KoyIssuers} from "../KoyIssuers.sol";

interface IStarkVerifier {
    /// @dev Reverts, or returns true, for a proof of these public values.
    function verify(bytes calldata proof, uint256[] calldata publicValues) external view returns (bool);
}

/// @notice `KoyMembers` with a hash-based proof (STARK) in place of the pairing-based one: a member
/// endorses a topic once, without revealing which member.
/// @dev Testnet experiment, unaudited. Only the membership proof avoids elliptic curves: the
/// issuer's and the owner's signatures, and the chain itself, still use ECDSA. Anonymity is only as
/// large as the group. Digests are eight BabyBear lanes of 32 bits, lane 0 in the lowest bits.
contract KoyMembersPQ is KoyIssuers {
    bytes32 private constant TYPEHASH = keccak256("Member(bytes32 memberKey,uint256 commitment)");
    uint256 private constant FIELD = 2013265921;
    uint256 private constant TAG_NODE = 1;
    uint256 private constant TAG_LEAF = 8;
    /// @dev A root stays valid this long after new members replace it.
    uint256 public constant ROOT_DURATION = 1 days;
    uint256 public constant DEPTH = 20;

    IStarkVerifier public immutable verifier;
    address public immutable hasher;

    uint256 public root;
    uint256 public size;
    /// @dev The last left node at each level, waiting for its sibling.
    uint256[DEPTH + 1] private _side;

    /// @notice One membership per account. The key is a keyed hash made by the issuer.
    mapping(bytes32 memberKey => bool) public isRegistered;
    /// @notice When a past root was replaced; 0 for the current root and for unknown ones.
    mapping(uint256 root => uint256) public replacedAt;
    mapping(bytes32 topic => mapping(uint256 nullifier => bool)) public isUsed;

    /// @dev Lets clients rebuild the Merkle tree in insertion order.
    event MemberAdded(uint256 commitment);
    event Endorsed(bytes32 indexed topic, uint256 nullifier);

    error AlreadyRegistered(bytes32 memberKey);
    error TreeFull();
    error UnknownRoot(uint256 root);
    error AlreadyEndorsed(bytes32 topic, uint256 nullifier);
    error InvalidProof();
    error HashFailed();

    constructor(address owner, address issuer, IStarkVerifier verifier_, address hasher_)
        KoyIssuers("KOY Members PQ", owner, issuer)
    {
        verifier = verifier_;
        hasher = hasher_;
    }

    function addMember(bytes32 memberKey, uint256 commitment, address issuer, bytes calldata signature)
        external
        whenNotPaused
    {
        if (isRegistered[memberKey]) revert AlreadyRegistered(memberKey);
        if (!isIssuer[issuer]) revert NotIssuer(issuer);
        _checkSignature(issuer, keccak256(abi.encode(TYPEHASH, memberKey, commitment)), signature);
        isRegistered[memberKey] = true;
        emit MemberAdded(commitment);
        _insert(commitment);
    }

    /// @notice Scope a proof must use. Bound to chain, contract and topic.
    function scopeOf(bytes32 topic) public view returns (uint256 scope) {
        uint256 digest = uint256(keccak256(abi.encode(block.chainid, address(this), topic)));
        for (uint256 i; i < 256; i += 32) {
            scope |= (uint32(digest >> i) % FIELD) << i;
        }
    }

    /// @notice Anyone may submit a proof, and the owner cannot pause this path.
    function endorse(bytes32 topic, uint256 root_, uint256 nullifier, bytes calldata proof) external {
        if (!isValidRoot(root_)) revert UnknownRoot(root_);
        if (isUsed[topic][nullifier]) revert AlreadyEndorsed(topic, nullifier);
        isUsed[topic][nullifier] = true;
        emit Endorsed(topic, nullifier);

        uint256[] memory publicValues = new uint256[](24);
        uint256[3] memory digests = [root_, scopeOf(topic), nullifier];
        for (uint256 i; i < 24; ++i) {
            // Lanes the field does not hold are refused by the verifier, so a nullifier has one form.
            publicValues[i] = uint32(digests[i / 8] >> (32 * (i % 8)));
        }
        if (!verifier.verify(proof, publicValues)) revert InvalidProof();
    }

    function isValidRoot(uint256 root_) public view returns (bool) {
        if (root_ == root) return size != 0;
        uint256 at = replacedAt[root_];
        return at != 0 && block.timestamp <= at + ROOT_DURATION;
    }

    /// @dev Lean incremental Merkle tree: a node without a sibling passes up unchanged. The leaf is
    /// hashed here, under its own tag, so nobody can register an inner node as one member.
    function _insert(uint256 commitment) private {
        uint256 index = size;
        if (index >= 1 << DEPTH) revert TreeFull();
        uint256 node = _hash(commitment, 0, TAG_LEAF);
        uint256 level;
        for (; (index >> level) & 1 == 1; ++level) {
            node = _hash(_side[level], node, TAG_NODE);
        }
        _side[level] = node;
        // The new node is the last one of its level; above it, only left nodes are waiting.
        for (++level; (index >> level) != 0; ++level) {
            if ((index >> level) & 1 == 1) node = _hash(_side[level], node, TAG_NODE);
        }
        if (index != 0) replacedAt[root] = block.timestamp;
        root = node;
        size = index + 1;
    }

    function _hash(uint256 a, uint256 b, uint256 tag) private view returns (uint256) {
        (bool ok, bytes memory out) = hasher.staticcall(abi.encodePacked(a, b, tag));
        if (!ok || out.length != 32) revert HashFailed();
        return abi.decode(out, (uint256));
    }
}
