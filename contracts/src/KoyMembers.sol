// SPDX-License-Identifier: MIT OR Apache-2.0
pragma solidity 0.8.28;

import {KoyIssuers} from "./KoyIssuers.sol";
import {ISemaphore} from "./ISemaphore.sol";

/// @notice Semaphore group of payment-activated KOY accounts. A member can endorse a
/// topic (for example a public meeting point) once, without revealing which member.
/// @dev A proof shows membership, not that a payment happened: the issuer vouches for
/// that. Anonymity is only as large as the group.
contract KoyMembers is KoyIssuers {
    bytes32 private constant TYPEHASH = keccak256("Member(bytes32 memberKey,uint256 commitment)");
    /// @dev Roots stay valid this long after new members join.
    uint256 private constant ROOT_DURATION = 1 days;

    ISemaphore public immutable semaphore;
    uint256 public immutable groupId;

    /// @notice One membership per account. The key is a keyed hash made by the issuer.
    mapping(bytes32 memberKey => bool) public isRegistered;

    /// @dev Lets clients rebuild the Merkle tree in insertion order.
    event MemberAdded(uint256 commitment);
    event Endorsed(bytes32 indexed topic, uint256 nullifier);

    error AlreadyRegistered(bytes32 memberKey);
    error WrongScope(uint256 expected, uint256 actual);
    error WrongMessage();

    constructor(address owner, address issuer, ISemaphore semaphore_) KoyIssuers("KOY Members", owner, issuer) {
        semaphore = semaphore_;
        groupId = semaphore_.createGroup(address(this), ROOT_DURATION);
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
        semaphore.addMember(groupId, commitment);
    }

    /// @notice Scope a proof must use. Bound to chain, contract and topic.
    function scopeOf(bytes32 topic) public view returns (uint256) {
        return uint256(keccak256(abi.encode(block.chainid, address(this), topic)));
    }

    /// @notice Anyone may submit a proof, and the owner cannot pause this path.
    /// Semaphore rejects a second proof from the same member for the same topic.
    function endorse(bytes32 topic, ISemaphore.SemaphoreProof calldata proof) external {
        uint256 scope = scopeOf(topic);
        if (proof.scope != scope) revert WrongScope(scope, proof.scope);
        if (proof.message != 1) revert WrongMessage();
        emit Endorsed(topic, proof.nullifier);
        semaphore.validateProof(groupId, proof);
    }
}
