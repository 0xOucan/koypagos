//! For servers: digests as the contract's `uint256`, big-endian, and the check to make before
//! spending gas on someone's proof.

use crate::{poseidon2::Digest, prover, solidity::{from_word, to_word}, tree, MembersAir, DEPTH};

pub type Word = [u8; 32];

/// A commitment the contract can insert: eight canonical lanes, not all zero.
pub fn is_commitment(w: &Word) -> bool {
    *w != [0; 32] && from_word(w).is_some()
}

/// `KoyMembersPQ.scopeOf`, from the keccak digest it reduces.
pub fn scope(keccak: &Word) -> Word {
    let p = <crate::poseidon2::F as p3_field::PrimeField32>::ORDER_U32;
    let mut out = [0; 32];
    for (o, i) in out.chunks_mut(4).zip(keccak.chunks(4)) {
        o.copy_from_slice(&(u32::from_be_bytes(i.try_into().unwrap()) % p).to_be_bytes());
    }
    out
}

/// The root after each of the last `n` joins, the newest first. The contract accepts a replaced
/// root for a day, so a proof made just before someone joined still counts.
pub fn recent_roots(commitments: &[Word], n: usize) -> Option<Vec<Word>> {
    let all = commitments.iter().map(from_word).collect::<Option<Vec<Digest>>>()?;
    Some((0..n.min(all.len())).map(|k| to_word(&tree::root_and_path(&all[..all.len() - k], 0, DEPTH).0)).collect())
}

/// The contract's verdict on the same bytes.
pub fn verify(root: &Word, scope: &Word, nullifier: &Word, proof: &[u8]) -> bool {
    let (Some(root), Some(scope), Some(nullifier)) = (from_word(root), from_word(scope), from_word(nullifier)) else { return false };
    prover::verify(&MembersAir::default(), &prover::Public { root, scope, nullifier }.to_vec(), proof).is_ok()
}

/// A member's proof, native. The browser uses `wasm::endorse`.
pub fn prove(seed: &[u8; 64], commitments: &[Word], scope: &Word) -> Option<(Word, Word, Vec<u8>)> {
    let all = commitments.iter().map(from_word).collect::<Option<Vec<Digest>>>()?;
    let (w, p) = prover::statement(tree::key(seed), &all, from_word(scope)?, DEPTH)?;
    let proof = prover::prove(&MembersAir::default(), &w, &p);
    Some((to_word(&p.root), to_word(&p.nullifier), proof))
}

pub fn commitment(seed: &[u8; 64]) -> Word {
    to_word(&tree::commitment(&tree::key(seed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_accepts_only_what_the_contract_would() {
        let seeds = [[1; 64], [2; 64], [3; 64]];
        let all = seeds.map(|s| commitment(&s));
        assert!(all.iter().all(is_commitment) && !is_commitment(&[0; 32]) && !is_commitment(&[0xff; 32]));
        let s = scope(&[0xee; 32]);
        let (root, nf, proof) = prove(&seeds[1], &all[..2], &s).unwrap();
        // Made before the third member joined.
        let roots = recent_roots(&all, 16).unwrap();
        assert_eq!((roots.len(), roots[1]), (3, root));
        assert!(verify(&root, &s, &nf, &proof));
        assert!(!verify(&roots[0], &s, &nf, &proof));
        assert!(!verify(&root, &scope(&[0xed; 32]), &nf, &proof));
        assert!(!verify(&root, &s, &root, &proof));
        assert!(!verify(&root, &s, &nf, &proof[1..]) && !verify(&root, &s, &nf, b"") && !verify(&[0xff; 32], &s, &nf, &proof));
        assert!(prove(&[9; 64], &all, &s).is_none());
    }
}
