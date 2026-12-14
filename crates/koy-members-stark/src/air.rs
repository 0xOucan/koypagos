//! One Poseidon2 permutation per row, on a fixed schedule pinned by a one-hot phase:
//!
//! `NK, NF, PK, LEAF, PATH x DEPTH`, then blinding rows up to [`HEIGHT`].
//!
//! | columns | what |
//! |---|---|
//! | `IN` 24 | the permutation's input |
//! | `SBOX` 213 | every S-box output; the permutation's output is linear in them |
//! | `PHASE` | one-hot row index of the scheduled rows; zero on the blinding rows |
//! | `NODE` 8 | on `NF`, the key `sk` on its way to `PK`; on `PATH`, the running tree node |
//! | `RIGHT`, `EMPTY` | a level's direction, and "no sibling: pass up" (LeanIMT) |
//!
//! Every constraint is gated by the phase, so the blinding rows can be uniformly random: they give
//! each column enough freedom to hide the witness from the openings (`p00r_stark::zk`). The last
//! row has no phase, and the verifiers pin the height, so the blinding rows cannot be left out.

use crate::poseidon2::{permute_with, pow7, F, SBOX_COLS, TAG_LEAF, TAG_NF, TAG_NK, TAG_NODE, TAG_PK, WIDTH};
use p3_air::{Air, AirBuilder, AirBuilderWithPublicValues, BaseAir};
use p3_field::AbstractField;
use p3_matrix::Matrix;

/// Levels of the members' tree (capacity 2^20). `KoyMembersPQ.DEPTH` on chain.
pub const DEPTH: usize = 20;
/// Trace rows. 2 x (46 + 2 x 5) = 112 of them must be blinding rows, so 128 would be too few.
pub const HEIGHT: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Nk,
    Nf,
    Pk,
    Leaf,
    Path,
}

impl Role {
    fn tag(self) -> u32 {
        match self {
            Role::Nk => TAG_NK,
            Role::Nf => TAG_NF,
            Role::Pk => TAG_PK,
            Role::Leaf => TAG_LEAF,
            Role::Path => TAG_NODE,
        }
    }
}

/// Offsets of the public values: root, scope, nullifier (8 lanes each).
pub mod pv {
    pub const ROOT: usize = 0;
    pub const SCOPE: usize = 8;
    pub const NULLIFIER: usize = 16;
    pub const LEN: usize = 24;
}

pub const IN: usize = 0;
pub const SBOX: usize = IN + WIDTH;
pub const NODE: usize = SBOX + SBOX_COLS;
pub const RIGHT: usize = NODE + 8;
pub const EMPTY: usize = RIGHT + 1;
pub const PHASE: usize = EMPTY + 1;

pub struct MembersAir {
    pub depth: usize,
    pub roles: Vec<Role>,
}

impl Default for MembersAir {
    fn default() -> Self {
        Self::new(DEPTH)
    }
}

impl MembersAir {
    pub fn new(depth: usize) -> Self {
        assert!(depth > 0);
        let mut roles = vec![Role::Nk, Role::Nf, Role::Pk, Role::Leaf];
        roles.resize(4 + depth, Role::Path);
        assert!(HEIGHT - roles.len() >= p00r_stark::zk::random_rows_needed(crate::config::PARAMS));
        MembersAir { depth, roles }
    }
    pub fn rows(&self) -> usize {
        self.roles.len()
    }
    pub fn width(&self) -> usize {
        PHASE + self.rows()
    }
}

impl<Fx> BaseAir<Fx> for MembersAir {
    fn width(&self) -> usize {
        MembersAir::width(self)
    }
}

impl<AB: AirBuilderWithPublicValues<F = F>> Air<AB> for MembersAir {
    fn eval(&self, b: &mut AB) {
        let rows = self.rows();
        let main = b.main();
        let local: Vec<AB::Var> = main.row_slice(0).to_vec();
        let next: Vec<AB::Var> = main.row_slice(1).to_vec();
        let public: Vec<AB::Expr> = b.public_values().iter().map(|x| (*x).into()).collect();
        let l = |i: usize| -> AB::Expr { local[i].into() };
        let n = |i: usize| -> AB::Expr { next[i].into() };
        let one = AB::Expr::one();

        let active = (1..rows).fold(l(PHASE), |a, r| a + l(PHASE + r));
        // A row's flag: the first row with that role, or every row of the path.
        let at = |r: usize| l(PHASE + r);
        let (nk, nf, pk, leaf) = (at(0), at(1), at(2), at(3));
        let path = (5..rows).fold(at(4), |a, r| a + at(r));
        let last = at(rows - 1);

        // ---- the permutation.
        let mut sbox = Vec::with_capacity(SBOX_COLS);
        let out = permute_with(core::array::from_fn(|i| l(IN + i)), |col, x| {
            let v = l(SBOX + col);
            sbox.push((v.clone(), pow7(x)));
            v
        });
        for (v, x7) in sbox {
            b.assert_zero(active.clone() * (v - x7));
        }
        let tag = self.roles.iter().enumerate().fold(AB::Expr::zero(), |t, (r, role)| t + at(r) * F::from_canonical_u32(role.tag()));
        b.assert_zero(active.clone() * l(IN + 16) - tag);
        for i in 17..WIDTH {
            b.assert_zero(active.clone() * l(IN + i));
        }

        // ---- the schedule.
        b.when_first_row().assert_one(at(0));
        for r in 1..rows {
            b.when_first_row().assert_zero(at(r));
        }
        b.when_transition().assert_zero(n(PHASE));
        for r in 1..rows {
            b.when_transition().assert_eq(n(PHASE + r), at(r - 1));
        }
        b.when_last_row().assert_zero(active.clone());

        for col in [RIGHT, EMPTY] {
            b.assert_zero(active.clone() * l(col) * (l(col) - one.clone()));
        }
        for j in 0..8 {
            let lo = l(IN + j);
            let hi = l(IN + 8 + j);
            let node = l(NODE + j);
            let up = node.clone() + (one.clone() - l(EMPTY)) * (out[j].clone() - node.clone());

            // The second half of NK, PK and LEAF is zero; of NF, the scope.
            b.assert_zero((nk.clone() + pk.clone() + leaf.clone()) * hi.clone());
            b.assert_zero(nf.clone() * (hi.clone() - public[pv::SCOPE + j].clone()));
            b.assert_zero(nf.clone() * (out[j].clone() - public[pv::NULLIFIER + j].clone()));
            // NK -> NF (the nullifier key) and, through NODE, the same sk to PK.
            b.when_transition().assert_zero(nk.clone() * (n(IN + j) - out[j].clone()));
            b.when_transition().assert_zero(nk.clone() * (n(NODE + j) - lo.clone()));
            b.when_transition().assert_zero(nf.clone() * (n(IN + j) - node.clone()));
            // PK -> LEAF -> the path's first node.
            b.when_transition().assert_zero(pk.clone() * (n(IN + j) - out[j].clone()));
            b.when_transition().assert_zero(leaf.clone() * (n(NODE + j) - out[j].clone()));
            // PATH: the node is the left or the right half; it ends at the root.
            b.assert_zero(path.clone() * (one.clone() - l(RIGHT)) * (lo - node.clone()));
            b.assert_zero(path.clone() * l(RIGHT) * (hi - node));
            b.when_transition().assert_zero((path.clone() - last.clone()) * (n(NODE + j) - up.clone()));
            b.assert_zero(last.clone() * (up - public[pv::ROOT + j].clone()));
        }
    }
}
