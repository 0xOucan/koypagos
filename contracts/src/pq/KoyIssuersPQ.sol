// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {Pausable} from "@openzeppelin/contracts/utils/Pausable.sol";
import {EIP712} from "@openzeppelin/contracts/utils/cryptography/EIP712.sol";
import {SlhDsa} from "./SlhDsa.sol";

/// @notice Who may write to the KOY contracts, with hash-based signatures only (SLH-DSA, FIPS 205).
/// @dev No address has any power here: the owner and the issuers are SLH-DSA public keys, and anyone
/// may carry their signed messages. A quantum computer that forges the ECDSA signature of a Base
/// account can spend that account's gas, but it cannot write a fact, admit a member or take the
/// contract. The owner rotates issuers and can pause new entries; it cannot rewrite what is recorded.
abstract contract KoyIssuersPQ is EIP712, Pausable {
    bytes32 private constant SET_ISSUER = keccak256("SetIssuer(bytes32 issuer,bool allowed,uint256 nonce)");
    bytes32 private constant SET_PAUSED = keccak256("SetPaused(bool paused,uint256 nonce)");
    bytes32 private constant SET_OWNER = keccak256("SetOwner(bytes32 owner,uint256 nonce)");

    /// @notice SLH-DSA-SHA2-128s public key: PK.seed then PK.root.
    bytes32 public owner;
    /// @notice Number of owner actions so far. Each signature serves once.
    uint256 public nonce;
    mapping(bytes32 publicKey => bool) public isIssuer;

    event IssuerSet(bytes32 indexed issuer, bool allowed);
    event OwnerSet(bytes32 indexed owner);

    error NotIssuer(bytes32 publicKey);
    error InvalidSignature(bytes32 publicKey);
    error SameKey();

    constructor(string memory name, bytes32 owner_, bytes32 issuer) EIP712(name, "1") {
        if (owner_ == issuer) revert SameKey();
        owner = owner_;
        isIssuer[issuer] = true;
        emit OwnerSet(owner_);
        emit IssuerSet(issuer, true);
    }

    function setIssuer(bytes32 issuer, bool allowed, bytes calldata signature) external {
        _checkSignature(owner, keccak256(abi.encode(SET_ISSUER, issuer, allowed, nonce++)), signature);
        isIssuer[issuer] = allowed;
        emit IssuerSet(issuer, allowed);
    }

    function setPaused(bool paused_, bytes calldata signature) external {
        _checkSignature(owner, keccak256(abi.encode(SET_PAUSED, paused_, nonce++)), signature);
        if (paused_) _pause();
        else _unpause();
    }

    /// @notice Both keys sign, so the contract cannot end in a key nobody holds.
    function setOwner(bytes32 owner_, bytes calldata signature, bytes calldata newSignature) external {
        bytes32 structHash = keccak256(abi.encode(SET_OWNER, owner_, nonce++));
        _checkSignature(owner, structHash, signature);
        _checkSignature(owner_, structHash, newSignature);
        owner = owner_;
        emit OwnerSet(owner_);
    }

    function _checkIssuer(bytes32 issuer, bytes32 structHash, bytes calldata signature) internal view {
        if (!isIssuer[issuer]) revert NotIssuer(issuer);
        _checkSignature(issuer, structHash, signature);
    }

    /// @dev The EIP-712 domain binds every signature to this chain and contract.
    function _checkSignature(bytes32 publicKey, bytes32 structHash, bytes calldata signature) internal view {
        if (!SlhDsa.verify(publicKey, _hashTypedDataV4(structHash), signature)) revert InvalidSignature(publicKey);
    }
}
