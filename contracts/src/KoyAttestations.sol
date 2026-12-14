// SPDX-License-Identifier: MIT OR Apache-2.0
pragma solidity 0.8.28;

import {KoyIssuers} from "./KoyIssuers.sol";

/// @notice Append-only log of signed commerce facts about pseudonymous subjects.
/// @dev Facts come from KOY's attester, which trusts Pey for settlement. This is not
/// a bank oracle. A profile's counters are contract state, so anyone can check them with
/// one call and no event indexer; scores are computed offchain. Nothing here is personal
/// data, but a stable subject is a pseudonym, not anonymity.
contract KoyAttestations is KoyIssuers {
    /// @dev Order is shared with services/api/src/attest.rs. Append only.
    enum Kind {
        ContactRevealed,
        RefundConfirmed,
        UnresolvedRequest,
        GoodsCompleted,
        ServiceCompleted,
        ReviewReceived
    }

    struct Attestation {
        bytes32 uid;
        bytes32 subject;
        Kind kind;
        uint64 issuedAt;
    }

    bytes32 private constant TYPEHASH =
        keccak256("Attestation(bytes32 uid,bytes32 subject,uint8 kind,uint64 issuedAt)");

    /// @notice Issuer that signed each recorded fact. Zero if it does not exist.
    mapping(bytes32 uid => address) public issuerOf;
    mapping(bytes32 uid => bool) public isRevoked;

    /// @dev One slot per profile: a uint32 for each Kind, lowest bits first.
    mapping(bytes32 subject => uint256) private _counts;

    event Attested(bytes32 indexed uid, bytes32 indexed subject, Kind indexed kind, uint64 issuedAt, address issuer);
    event Revoked(bytes32 indexed uid, address issuer);

    error AlreadyAttested(bytes32 uid);
    error UnknownAttestation(bytes32 uid);
    error AlreadyRevoked(bytes32 uid);
    error IssuedInFuture(uint64 issuedAt);

    constructor(address owner, address issuer) KoyIssuers("KOY", owner, issuer) {}

    /// @notice Anyone may submit a fact the issuer signed, so the relayer cannot censor it.
    function attest(Attestation calldata a, address issuer, bytes calldata signature) external whenNotPaused {
        if (issuerOf[a.uid] != address(0)) revert AlreadyAttested(a.uid);
        // Tolerates clock skew between the API host and the sequencer.
        if (a.issuedAt > block.timestamp + 10 minutes) revert IssuedInFuture(a.issuedAt);
        if (!isIssuer[issuer]) revert NotIssuer(issuer);
        _checkSignature(issuer, _hash(a), signature);
        issuerOf[a.uid] = issuer;
        _counts[a.subject] += _one(a.kind);
        emit Attested(a.uid, a.subject, a.kind, a.issuedAt, issuer);
    }

    /// @notice Flags a wrong fact and takes it out of the counters. Both stay visible as events.
    /// @param signature The one the fact was recorded with. It proves which subject and kind
    /// belong to the uid, even if that issuer was removed since.
    function revoke(Attestation calldata a, bytes calldata signature) external {
        if (!isIssuer[msg.sender] && msg.sender != owner()) revert NotIssuer(msg.sender);
        address issuer = issuerOf[a.uid];
        if (issuer == address(0)) revert UnknownAttestation(a.uid);
        if (isRevoked[a.uid]) revert AlreadyRevoked(a.uid);
        _checkSignature(issuer, _hash(a), signature);
        isRevoked[a.uid] = true;
        _counts[a.subject] -= _one(a.kind);
        emit Revoked(a.uid, msg.sender);
    }

    /// @notice Facts in force for a profile, indexed by Kind.
    function countsOf(bytes32 subject) external view returns (uint32[6] memory counts) {
        uint256 packed = _counts[subject];
        for (uint256 i; i < 6; ++i) {
            // forge-lint: disable-next-line(unsafe-typecast)
            counts[i] = uint32(packed >> (32 * i));
        }
    }

    /// @dev 2^32 facts of one kind for one profile would cost more gas than exists.
    function _one(Kind kind) private pure returns (uint256) {
        // forge-lint: disable-next-line(incorrect-shift)
        return 1 << (32 * uint256(kind));
    }

    function _hash(Attestation calldata a) private pure returns (bytes32) {
        return keccak256(abi.encode(TYPEHASH, a.uid, a.subject, a.kind, a.issuedAt));
    }
}
