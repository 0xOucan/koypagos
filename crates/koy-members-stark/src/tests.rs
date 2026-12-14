use crate::air::{pv, MembersAir, EMPTY, HEIGHT, IN, NODE, PHASE, RIGHT, SBOX};
use crate::poseidon2::{h, h_input, permute_trace, zero_digest, Digest, F, SBOX_COLS, TAG_LEAF, TAG_NF, TAG_NK, TAG_NODE, TAG_PK};
use crate::prover::{self, prove, prove_trace, statement, trace, verify, Public, Witness};
use crate::solidity::{from_word, to_word};
use crate::tree;
use crate::DEPTH;
use p3_field::AbstractField;
use p3_matrix::dense::RowMajorMatrix;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

fn d(seed: u64) -> Digest {
    let mut r = StdRng::seed_from_u64(seed);
    core::array::from_fn(|_| F::from_canonical_u32(r.gen_range(0..2013265921)))
}

fn group(n: u64) -> Vec<Digest> {
    (0..n).map(|i| tree::commitment(&d(i))).collect()
}

/// Proves the trace as it is and returns the verifier's verdict.
fn verdict(air: &MembersAir, t: RowMajorMatrix<F>, p: &Public) -> Result<(), String> {
    verify(air, &p.to_vec(), &prove_trace(air, t, &p.to_vec()))
}

#[test]
fn honest_members_pass_at_every_position() {
    let air = MembersAir::default();
    for (n, i) in [(1, 0), (2, 1), (5, 0), (5, 4), (7, 6), (13, 9)] {
        let (w, p) = statement(d(i), &group(n), d(900), DEPTH).unwrap();
        assert_eq!(tree::fold(tree::leaf(&tree::commitment(&w.sk)), &w.path), p.root);
        assert_eq!(verify(&air, &p.to_vec(), &prove(&air, &w, &p)), Ok(()), "{i} of {n}");
    }
}

#[test]
fn a_shallow_tree_and_a_full_one() {
    // Every slot of a full tree, at the circuit's last level.
    let air = MembersAir::new(2);
    for i in 0..4 {
        let (w, p) = statement(d(i), &group(4), d(900), 2).unwrap();
        assert!(w.path.iter().all(|s| s.is_some()));
        assert_eq!(verify(&air, &p.to_vec(), &prove(&air, &w, &p)), Ok(()));
    }
}

#[test]
fn one_nullifier_per_member_and_scope() {
    let g = group(4);
    let of = |i, s| statement(d(i), &g, d(s), DEPTH).unwrap().1.nullifier;
    assert_eq!(of(1, 900), of(1, 900));
    assert_ne!(of(1, 900), of(1, 901));
    assert_ne!(of(1, 900), of(2, 900));
    // The group may grow: the nullifier stays, so waiting for members is no way to vote twice.
    assert_eq!(of(1, 900), statement(d(1), &group(9), d(900), DEPTH).unwrap().1.nullifier);
    assert!(statement(d(77), &g, d(900), DEPTH).is_none());
}

#[test]
fn every_public_value_is_bound() {
    let air = MembersAir::default();
    let (w, p) = statement(d(1), &group(5), d(900), DEPTH).unwrap();
    let proof = prove(&air, &w, &p);
    for i in 0..pv::LEN {
        let mut v = p.to_vec();
        v[i] += F::one();
        assert!(verify(&air, &v, &proof).is_err(), "public value {i}");
        // And a prover who claims it from the start is refused too.
        assert!(verify(&air, &v, &prove_trace(&air, trace(&air, &w, &p.scope), &v)).is_err(), "claimed public value {i}");
    }
    assert!(verify(&air, &p.to_vec()[..pv::LEN - 1], &proof).is_err());
}

#[test]
fn outsiders_are_refused() {
    let air = MembersAir::default();
    let g = group(5);
    let (w, p) = statement(d(1), &g, d(900), DEPTH).unwrap();
    // Someone else's key on a member's path.
    let sk = d(50);
    let thief = Witness { sk, path: w.path.clone() };
    let claim = Public { nullifier: tree::nullifier(&sk, &p.scope), ..p.clone() };
    assert!(verdict(&air, trace(&air, &thief, &p.scope), &claim).is_err());
    // A wrong sibling, a wrong side, a level left out.
    for change in 0..3 {
        let mut w = w.clone();
        match change {
            0 => w.path[0].as_mut().unwrap().0[3] += F::one(),
            1 => w.path[0].as_mut().unwrap().1 ^= true,
            _ => w.path[0] = None,
        }
        assert!(verdict(&air, trace(&air, &w, &p.scope), &p).is_err(), "path change {change}");
    }
}

/// Without the leaf's tag, a member who registers `h(a, b, NODE)` would hold two memberships.
#[test]
fn a_subtree_cannot_be_registered_as_one_member() {
    let air = MembersAir::default();
    let (a, b) = (d(60), d(61));
    let (la, lb) = (tree::leaf(&tree::commitment(&a)), tree::leaf(&tree::commitment(&b)));
    let smuggled = h(&la, &lb, TAG_NODE);
    let mut g = group(3);
    g.push(smuggled);
    let (root, mut path) = tree::root_and_path(&g, 3, DEPTH);
    path.insert(0, Some((lb, false)));
    path.pop();
    // The untagged tree's fold would reach a root; the real tree's does not.
    assert_ne!(tree::fold(la, &path), root);
    let p = Public { root, scope: d(900), nullifier: tree::nullifier(&a, &d(900)) };
    assert!(verdict(&air, trace(&air, &Witness { sk: a, path }, &p.scope), &p).is_err());
}

/// Rebuilds row `r`'s permutation for another input, leaving the rest of the trace alone.
fn rehash(t: &mut RowMajorMatrix<F>, r: usize, a: &Digest, b: &Digest, tag: u32) -> Digest {
    let input = h_input(a, b, tag);
    let (out, cols) = permute_trace(input);
    let row = t.row_mut(r);
    row[IN..SBOX].copy_from_slice(&input);
    row[SBOX..SBOX + SBOX_COLS].copy_from_slice(&cols);
    core::array::from_fn(|i| out[i])
}

/// The double vote: a second nullifier from a key that is not the leaf's, every row a true hash.
#[test]
fn the_nullifier_key_must_be_the_leafs() {
    let air = MembersAir::default();
    let (w, p) = statement(d(1), &group(5), d(900), DEPTH).unwrap();
    let z = zero_digest();
    let other = d(70);
    // a) NK from another key, PK from the member's; b) NF on a nullifier key of their choosing.
    let mut t = trace(&air, &w, &p.scope);
    let nk = rehash(&mut t, 0, &other, &z, TAG_NK);
    let nf = rehash(&mut t, 1, &nk, &p.scope, TAG_NF);
    let claim = Public { nullifier: nf, ..p.clone() };
    assert!(verdict(&air, t.clone(), &claim).is_err());
    // The same, with the carried key telling the first row's story instead of the third's.
    t.row_mut(1)[NODE..NODE + 8].copy_from_slice(&other);
    assert!(verdict(&air, t, &claim).is_err());
    let mut t = trace(&air, &w, &p.scope);
    let nf = rehash(&mut t, 1, &other, &p.scope, TAG_NF);
    assert!(verdict(&air, t, &Public { nullifier: nf, ..p.clone() }).is_err());
    // c) a key hashed with something in the zero half.
    let mut t = trace(&air, &w, &p.scope);
    let nk = rehash(&mut t, 0, &w.sk, &d(71), TAG_NK);
    let nf = rehash(&mut t, 1, &nk, &p.scope, TAG_NF);
    assert!(verdict(&air, t, &Public { nullifier: nf, ..p.clone() }).is_err());
}

/// Each of these breaks one link of the chain while its rows stay true hashes.
#[test]
fn broken_links_and_tags_are_refused() {
    let air = MembersAir::default();
    let (w, p) = statement(d(1), &group(5), d(900), DEPTH).unwrap();
    let z = zero_digest();
    let pk = tree::commitment(&w.sk);
    let good = || trace(&air, &w, &p.scope);
    let mut bad: Vec<(&str, RowMajorMatrix<F>)> = vec![];
    let mut t = good();
    rehash(&mut t, 2, &d(80), &z, TAG_PK);
    bad.push(("PK from another key", t));
    let mut t = good();
    rehash(&mut t, 3, &d(81), &z, TAG_LEAF);
    bad.push(("LEAF of another commitment", t));
    let mut t = good();
    rehash(&mut t, 3, &pk, &z, TAG_NODE);
    bad.push(("LEAF with the node tag", t));
    for (what, row, col, v) in [
        ("direction is not a bit", 4, RIGHT, F::two()),
        ("pass-up is not a bit", 5, EMPTY, F::two()),
        ("pass-up with a sibling", 4, EMPTY, F::one()),
        ("the path jumps", 6, NODE + 2, F::two()),
        ("an S-box is off", 9, SBOX + 100, F::two()),
        ("a padding lane is used", 10, IN + 20, F::one()),
        ("a second phase bit", 4, PHASE + 9, F::one()),
        ("a blinding row with a phase", HEIGHT - 1, PHASE, F::one()),
        ("no first phase", 0, PHASE, F::zero()),
    ] {
        let mut t = good();
        t.row_mut(row)[col] = v;
        bad.push((what, t));
    }
    for (what, t) in bad {
        assert!(verdict(&air, t, &p).is_err(), "{what}");
    }
    // No scheduled row at all: nothing is constrained, so it must not pass as a proof.
    let mut t = good();
    for r in 0..air.rows() {
        t.row_mut(r)[PHASE + r] = F::zero();
    }
    assert!(verdict(&air, t, &p).is_err());
}

#[test]
fn a_changed_proof_is_refused() {
    let air = MembersAir::default();
    let (w, p) = statement(d(1), &group(5), d(900), DEPTH).unwrap();
    let proof = prove(&air, &w, &p);
    let v = p.to_vec();
    let mut r = StdRng::seed_from_u64(1);
    let step = (proof.len() / 250).max(1);
    for at in (0..proof.len()).step_by(step) {
        let mut x = proof.clone();
        x[at] ^= r.gen_range(1..=255u8);
        assert!(verify(&air, &v, &x).is_err(), "byte {at}");
    }
    assert!(verify(&air, &v, &proof[..proof.len() - 1]).is_err());
    assert!(verify(&air, &v, &[proof.clone(), vec![0]].concat()).is_err());
    assert!(verify(&air, &v, &[]).is_err());
}

/// Two proofs of one member share no opened row and no commitment: salted and blinded afresh.
#[test]
fn proofs_are_randomised() {
    let air = MembersAir::default();
    let (w, p) = statement(d(1), &group(5), d(900), DEPTH).unwrap();
    let (a, b) = (prove(&air, &w, &p), prove(&air, &w, &p));
    let same = a[1..2000].chunks(4).zip(b[1..2000].chunks(4)).filter(|(x, y)| x == y).count();
    assert!(same <= 1, "{same} equal words");
    // The secret does not appear in the clear in the opened values.
    for secret in w.sk.iter().chain(&tree::commitment(&w.sk)) {
        let word = p3_field::PrimeField32::as_canonical_u32(secret).to_be_bytes();
        assert!(!a.windows(4).any(|x| x == word));
    }
}

#[test]
fn words_round_trip() {
    let x = d(3);
    assert_eq!(from_word(&to_word(&x)), Some(x));
    assert_eq!(from_word(&[0xff; 32]), None);
}

#[test]
fn the_statement_is_the_size_we_document() {
    let air = MembersAir::default();
    assert_eq!((air.rows(), air.width(), prover::split(&air).next.len()), (24, 271, 40));
}

/// The committed contracts are this crate's output: `cargo run --release --bin members-gen sol`.
#[test]
fn committed_contracts_match_the_generator() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contracts/src/pq/");
    let read = |f: &str| std::fs::read_to_string(format!("{root}{f}")).unwrap();
    assert!(read("KoyMembersVerifier.sol") == crate::evalgen::verifier_contract(), "regenerate the verifier");
    assert!(read("vendor/Poseidon2BB24Hasher.sol") == crate::solidity::hasher_contract(), "regenerate the hasher");
}
