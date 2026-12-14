//! The browser's side. Digests cross as 32 bytes: the contract's `uint256`, big-endian.

use crate::solidity::{from_word, to_word};
use crate::{prover, tree, MembersAir, DEPTH};
use crate::poseidon2::F;
use p3_field::{AbstractField, PrimeField32};
use wasm_bindgen::prelude::*;

fn word(b: &[u8]) -> Result<crate::Digest, JsError> {
    b.try_into().ok().and_then(|w| from_word(&w)).ok_or_else(|| JsError::new("not a digest"))
}

/// The member's key from 64 bytes of secret key material (derive them; never reuse the account's).
fn key(seed: &[u8]) -> Result<crate::Digest, JsError> {
    if seed.len() != 64 {
        return Err(JsError::new("the seed is 64 bytes"));
    }
    Ok(core::array::from_fn(|i| {
        let w = u64::from_be_bytes(seed[8 * i..8 * i + 8].try_into().unwrap());
        F::from_canonical_u32((w % F::ORDER_U32 as u64) as u32)
    }))
}

#[wasm_bindgen]
pub fn commitment(seed: &[u8]) -> Result<Vec<u8>, JsError> {
    Ok(to_word(&tree::commitment(&key(seed)?)).to_vec())
}

#[wasm_bindgen]
pub struct Endorsement {
    root: Vec<u8>,
    nullifier: Vec<u8>,
    proof: Vec<u8>,
}

#[wasm_bindgen]
impl Endorsement {
    #[wasm_bindgen(getter)]
    pub fn root(&self) -> Vec<u8> {
        self.root.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn nullifier(&self) -> Vec<u8> {
        self.nullifier.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn proof(&self) -> Vec<u8> {
        self.proof.clone()
    }
}

/// `commitments`: every `MemberAdded` commitment, 32 bytes each, in order.
#[wasm_bindgen]
pub fn endorse(seed: &[u8], commitments: &[u8], scope: &[u8]) -> Result<Endorsement, JsError> {
    let all = commitments.chunks(32).map(word).collect::<Result<Vec<_>, _>>()?;
    let (w, p) = prover::statement(key(seed)?, &all, word(scope)?, DEPTH).ok_or_else(|| JsError::new("not a member"))?;
    let proof = prover::prove(&MembersAir::default(), &w, &p);
    Ok(Endorsement { root: to_word(&p.root).to_vec(), nullifier: to_word(&p.nullifier).to_vec(), proof })
}
