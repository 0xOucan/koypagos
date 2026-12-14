// SPDX-License-Identifier: MIT OR Apache-2.0
pragma solidity 0.8.28;

import {Ownable, Ownable2Step} from "@openzeppelin/contracts/access/Ownable2Step.sol";
import {Pausable} from "@openzeppelin/contracts/utils/Pausable.sol";
import {EIP712} from "@openzeppelin/contracts/utils/cryptography/EIP712.sol";
import {SignatureChecker} from "@openzeppelin/contracts/utils/cryptography/SignatureChecker.sol";

/// @notice Issuer set shared by the KOY contracts. The owner rotates issuers and can
/// pause new entries; it can never rewrite, delete or move what is already recorded.
abstract contract KoyIssuers is EIP712, Ownable2Step, Pausable {
    mapping(address => bool) public isIssuer;

    event IssuerSet(address indexed issuer, bool allowed);

    error NotIssuer(address account);

    constructor(string memory name, address owner, address issuer) EIP712(name, "1") Ownable(owner) {
        _setIssuer(issuer, true);
    }

    function setIssuer(address issuer, bool allowed) external onlyOwner {
        _setIssuer(issuer, allowed);
    }

    function pause() external onlyOwner {
        _pause();
    }

    function unpause() external onlyOwner {
        _unpause();
    }

    function _setIssuer(address issuer, bool allowed) private {
        isIssuer[issuer] = allowed;
        emit IssuerSet(issuer, allowed);
    }

    /// @dev The EIP-712 domain binds every signature to this chain and contract.
    function _checkIssuer(address issuer, bytes32 structHash, bytes calldata signature) internal view {
        if (!isIssuer[issuer] || !SignatureChecker.isValidSignatureNow(issuer, _hashTypedDataV4(structHash), signature))
        {
            revert NotIssuer(issuer);
        }
    }
}
