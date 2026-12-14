//! SLH-DSA-SHA2-128s (FIPS 205) for the facts and memberships KOY signs. Deterministic, pure,
//! empty context, over a 32-byte EIP-712 digest: what `contracts/src/pq/SlhDsa.sol` verifies.
use slh_dsa::{signature::{Keypair, Signer, Verifier}, Sha2_128s, Signature, SigningKey, VerifyingKey};

pub const SIGNATURE_LENGTH: usize = 7856;

/// A signing key. The public key is 32 bytes and doubles as the onchain issuer id.
pub struct Key(SigningKey<Sha2_128s>);

impl Key {
    /// From the operating system's randomness.
    pub fn generate() -> Result<Self, String> {
        let mut seed = [0u8; 48];
        getrandom::fill(&mut seed).map_err(|e| e.to_string())?;
        Ok(Self::from_seeds(&seed))
    }
    /// SK.seed, SK.prf and PK.seed, 16 bytes each.
    pub fn from_seeds(s: &[u8; 48]) -> Self {
        Self(SigningKey::slh_keygen_internal(&s[..16], &s[16..32], &s[32..]))
    }
    /// The 64-byte secret key in hex. Never echoes the input in the error.
    pub fn parse(secret: &str) -> Result<Self, String> {
        let bytes = hex::decode(secret.trim().trim_start_matches("0x")).map_err(|_| "not hex".to_string())?;
        SigningKey::try_from(bytes.as_slice()).map(Self).map_err(|_| "not an SLH-DSA-SHA2-128s secret key".to_string())
    }
    pub fn secret_hex(&self) -> String { hex::encode(self.0.to_bytes()) }
    pub fn public(&self) -> [u8; 32] {
        self.0.verifying_key().to_bytes().as_slice().try_into().expect("a 128-bit public key has 32 bytes")
    }
    /// About two million hashes: call it from a blocking thread.
    pub fn sign(&self, digest: &[u8; 32]) -> Vec<u8> { self.0.sign(digest).to_bytes().to_vec() }
}

pub fn verify(public: &[u8; 32], digest: &[u8; 32], signature: &[u8]) -> bool {
    let (Ok(k), Ok(s)) = (VerifyingKey::<Sha2_128s>::try_from(public.as_slice()), Signature::<Sha2_128s>::try_from(signature)) else { return false };
    k.verify(digest, &s).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_verifies_and_round_trips() {
        let k = Key::from_seeds(&[7; 48]);
        let again = Key::parse(&format!("0x{}\n", k.secret_hex())).unwrap();
        assert_eq!(k.public(), again.public());
        let (d, mut s) = ([9; 32], k.sign(&[9; 32]));
        assert_eq!((s.len(), &s), (SIGNATURE_LENGTH, &again.sign(&d)));
        assert!(verify(&k.public(), &d, &s));
        assert!(!verify(&k.public(), &[8; 32], &s));
        assert!(!verify(&Key::from_seeds(&[6; 48]).public(), &d, &s));
        s[4000] ^= 1;
        assert!(!verify(&k.public(), &d, &s));
        assert!(Key::parse("00").is_err() && Key::parse(&"zz".repeat(64)).is_err());
    }
}
