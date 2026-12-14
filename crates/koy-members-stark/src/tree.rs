//! The members' tree: a lean incremental Merkle tree over tagged leaves, as `KoyMembersPQ` keeps
//! it. A client rebuilds it from the `MemberAdded` events.

use crate::poseidon2::{h, zero_digest, Digest, TAG_LEAF, TAG_NK, TAG_NF, TAG_NODE, TAG_PK};

pub fn commitment(sk: &Digest) -> Digest {
    h(sk, &zero_digest(), TAG_PK)
}

pub fn nullifier(sk: &Digest, scope: &Digest) -> Digest {
    h(&h(sk, &zero_digest(), TAG_NK), scope, TAG_NF)
}

pub fn leaf(commitment: &Digest) -> Digest {
    h(commitment, &zero_digest(), TAG_LEAF)
}

/// One level of a path: the sibling and whether it is on the left. `None`: the node passes up.
pub type Step = Option<(Digest, bool)>;

pub fn fold(leaf: Digest, path: &[Step]) -> Digest {
    path.iter().flatten().fold(leaf, |node, (sib, left)| if *left { h(sib, &node, TAG_NODE) } else { h(&node, sib, TAG_NODE) })
}

/// The tree of these commitments: its root, and the path of the member at `index`.
pub fn root_and_path(commitments: &[Digest], index: usize, depth: usize) -> (Digest, Vec<Step>) {
    assert!(index < commitments.len() && commitments.len() <= 1 << depth);
    let mut level: Vec<Digest> = commitments.iter().map(leaf).collect();
    let mut at = index;
    let mut path = Vec::with_capacity(depth);
    for _ in 0..depth {
        path.push(level.get(at ^ 1).map(|s| (*s, at & 1 == 1)));
        level = level.chunks(2).map(|c| if c.len() == 2 { h(&c[0], &c[1], TAG_NODE) } else { c[0] }).collect();
        at >>= 1;
    }
    (level[0], path)
}
