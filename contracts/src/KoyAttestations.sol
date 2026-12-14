// SPDX-License-Identifier: MIT OR Apache-2.0
pragma solidity 0.8.28;

import {KoyIssuers} from "./KoyIssuers.sol";

/// @notice Append-only log of signed commerce facts about pseudonymous subjects.
/// @dev Facts come from KOY's attester, which trusts Pey for settlement. This is not
/// a bank oracle. Scores are computed offchain from events; nothing here is personal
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

    event Attested(
        bytes32 indexed uid, bytes32 indexed subject, Kind indexed kind, uint64 issuedAt, address issuer
    );
    event Revoked(bytes32 indexed uid, address issuer);

    error AlreadyAttested(bytes32 uid);
    error UnknownAttestation(bytes32 uid);
    error IssuedInFuture(uint64 issuedAt);

    constructor(address owner, address issuer) KoyIssuers("KOY", owner, issuer) {}

    /// @notice Anyone may submit a fact the issuer signed, so the relayer cannot censor it.
    function attest(Attestation calldata a, address issuer, bytes calldata signature) external whenNotPaused {
        if (issuerOf[a.uid] != address(0)) revert AlreadyAttested(a.uid);
        // Tolerates clock skew between the API host and the sequencer.
        if (a.issuedAt > block.timestamp + 10 minutes) revert IssuedInFuture(a.issuedAt);
        _checkIssuer(issuer, keccak256(abi.encode(TYPEHASH, a.uid, a.subject, a.kind, a.issuedAt)), signature);
        issuerOf[a.uid] = issuer;
        emit Attested(a.uid, a.subject, a.kind, a.issuedAt, issuer);
    }

    /// @notice Flags a wrong fact. It stays visible, so corrections are public too.
    function revoke(bytes32 uid) external {
        if (!isIssuer[msg.sender] && msg.sender != owner()) revert NotIssuer(msg.sender);
        if (issuerOf[uid] == address(0)) revert UnknownAttestation(uid);
        isRevoked[uid] = true;
        emit Revoked(uid, msg.sender);
    }
}
