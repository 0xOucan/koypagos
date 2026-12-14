//! The trace, the prover and the verifier. The proof is the exact calldata the contract reads.

use crate::air::{pv, MembersAir, EMPTY, HEIGHT, IN, NODE, PHASE, RIGHT, SBOX};
use crate::config::{calldata, Proof, Val, AIR_ID, PARAMS};
use crate::poseidon2::{h_input, permute_trace, zero_digest, Digest, F, TAG_LEAF, TAG_NF, TAG_NK, TAG_NODE, TAG_PK, WIDTH};
use crate::tree::{self, Step};
use p00r_stark::zk;
use p3_field::AbstractField;
use p3_matrix::dense::RowMajorMatrix;
use rand::rngs::OsRng;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Public {
    pub root: Digest,
    pub scope: Digest,
    pub nullifier: Digest,
}

impl Public {
    pub fn to_vec(&self) -> Vec<Val> {
        let v = [self.root, self.scope, self.nullifier].concat();
        debug_assert_eq!(v.len(), pv::LEN);
        v
    }
}

#[derive(Clone)]
pub struct Witness {
    pub sk: Digest,
    pub path: Vec<Step>,
}

/// What an honest member proves about themself, for the tree of `commitments`.
pub fn statement(sk: Digest, commitments: &[Digest], scope: Digest, depth: usize) -> Option<(Witness, Public)> {
    let me = tree::commitment(&sk);
    let index = commitments.iter().position(|c| *c == me)?;
    let (root, path) = tree::root_and_path(commitments, index, depth);
    Some((Witness { sk, path }, Public { root, scope, nullifier: tree::nullifier(&sk, &scope) }))
}

/// Fills the trace from the witness as given, checking nothing: a wrong witness makes a trace that
/// breaks a constraint, and the verifier refuses the proof made from it.
pub fn trace(air: &MembersAir, w: &Witness, scope: &Digest) -> RowMajorMatrix<Val> {
    assert_eq!(w.path.len(), air.depth);
    let width = air.width();
    let rows = air.rows();
    let mut t = vec![F::zero(); HEIGHT * width];
    let mut perm = |r: usize, input: [F; WIDTH]| -> Digest {
        let (out, cols) = permute_trace(input);
        let row = &mut t[r * width..(r + 1) * width];
        row[IN..SBOX].copy_from_slice(&input);
        row[SBOX..NODE].copy_from_slice(&cols);
        row[PHASE + r] = F::one();
        core::array::from_fn(|i| out[i])
    };
    let zero = zero_digest();
    let nk = perm(0, h_input(&w.sk, &zero, TAG_NK));
    perm(1, h_input(&nk, scope, TAG_NF));
    let pk = perm(2, h_input(&w.sk, &zero, TAG_PK));
    let mut node = perm(3, h_input(&pk, &zero, TAG_LEAF));
    let mut nodes = vec![node];
    for (i, step) in w.path.iter().enumerate() {
        let input = match step {
            Some((sib, true)) => h_input(sib, &node, TAG_NODE),
            Some((sib, false)) => h_input(&node, sib, TAG_NODE),
            None => h_input(&node, &zero, TAG_NODE),
        };
        let out = perm(4 + i, input);
        if step.is_some() {
            node = out;
        }
        nodes.push(node);
    }
    t[width + NODE..width + NODE + 8].copy_from_slice(&w.sk);
    for (i, step) in w.path.iter().enumerate() {
        let row = &mut t[(4 + i) * width..(5 + i) * width];
        row[NODE..NODE + 8].copy_from_slice(&nodes[i]);
        row[RIGHT] = F::from_bool(matches!(step, Some((_, true))));
        row[EMPTY] = F::from_bool(step.is_none());
    }
    // Blinding rows: uniform everywhere but the phase.
    for row in t[rows * width..].chunks_mut(width) {
        for x in &mut row[..PHASE] {
            *x = zk::random_val(&mut OsRng);
        }
    }
    RowMajorMatrix::new(t, width)
}

/// The proof's calldata for any trace and statement, honest or not.
pub fn prove_trace(air: &MembersAir, trace: RowMajorMatrix<Val>, public: &[Val]) -> Vec<u8> {
    let proof: Proof = zk::prove_zk(PARAMS, AIR_ID, air, trace, public, &mut OsRng);
    calldata::to_calldata_zk(&proof, PARAMS, AIR_ID, air.width(), public)
}

pub fn prove(air: &MembersAir, w: &Witness, public: &Public) -> Vec<u8> {
    prove_trace(air, trace(air, w, &public.scope), &public.to_vec())
}

/// The verdict the contract reaches on the same bytes. Safe on a proof from someone else.
pub fn verify(air: &MembersAir, public: &[Val], proof: &[u8]) -> Result<(), String> {
    if public.len() != pv::LEN {
        return Err("public values".into());
    }
    let (next, quotient) = (split(air).next.len(), quotient_width(air));
    let (p, raw) = calldata::read_calldata_zk(proof, PARAMS, AIR_ID, public, air.width(), next, quotient)?;
    if p.degree_bits != HEIGHT.trailing_zeros() as usize {
        return Err("height".into());
    }
    zk::verify_zk_raw(PARAMS, AIR_ID, air, &p, public, raw)
}

pub fn split(air: &MembersAir) -> zk::TraceSplit {
    zk::TraceSplit::of(air, pv::LEN)
}

pub fn quotient_width(air: &MembersAir) -> usize {
    zk::quotient_width(log_quotient(air))
}

pub fn log_quotient(air: &MembersAir) -> usize {
    p3_uni_stark::get_log_quotient_degree::<Val, _>(air, 0, pv::LEN)
}
