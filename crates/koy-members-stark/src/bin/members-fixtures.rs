//! Writes what the contracts' tests read, in contracts/test/fixtures/pq/:
//!
//!   members-fixtures corpus            proofs and mutations with this verifier's verdict on each
//!   members-fixtures endorse DIR CHAIN_ID CONTRACT TOPIC N INDEX [SEED]
//!                                      one member's proof for that contract, from a test group
//!
//! corpus.bin, big-endian: u32 bases; per base 24 x u32 public values, u32 length, proof; then u32
//! cases: u16 base, u8 accepted, u8 operation, u32 a, u32 b. Operations: 0 none; 1 proof byte a ^= b;
//! 2 proof cut to a bytes; 3 a zero byte added; 4 public value a = b; 5 public values of base a;
//! 6 the 4 bytes at a replaced by b; 7 public values cut to a.

use koy_members_stark::config::{calldata, Proof, Val, AIR_ID, PARAMS};
use koy_members_stark::poseidon2::{zero_digest, Digest, F};
use koy_members_stark::prover::{self, prove, prove_trace, quotient_width, split, statement, trace, verify};
use koy_members_stark::solidity::{from_word, to_word};
use koy_members_stark::{tree, MembersAir, DEPTH};
use p3_field::{AbstractField, PrimeField32};
use rand::rngs::{OsRng, StdRng};
use rand::{Rng, SeedableRng};
use tiny_keccak::{Hasher, Keccak};

const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contracts/test/fixtures/pq/");
const P: u32 = F::ORDER_U32;

/// Test keys only: a real member's key comes from their own secret.
fn key(seed: u64) -> Digest {
    let mut r = StdRng::seed_from_u64(seed);
    core::array::from_fn(|_| F::from_canonical_u32(r.gen_range(0..P)))
}

fn group(seed: u64, n: u64) -> Vec<Digest> {
    (0..n).map(|i| tree::commitment(&key(seed + i))).collect()
}

struct Case {
    base: usize,
    op: u8,
    a: u32,
    b: u32,
}

fn corpus() {
    let air = MembersAir::default();
    let mut bases: Vec<(Vec<Val>, Vec<u8>)> = vec![];
    for (n, i, s) in [(1, 0, 900), (5, 4, 901), (9, 3, 902)] {
        let (w, p) = statement(key(i), &group(0, n), key(s), DEPTH).unwrap();
        bases.push((p.to_vec(), prove(&air, &w, &p)));
    }
    let honest = bases.len();
    let mut cases: Vec<Case> = (0..honest).map(|base| Case { base, op: 0, a: 0, b: 0 }).collect();

    // A prover may commit opened words as v + p in its own trees: both verifiers take it.
    let (w, p) = statement(key(2), &group(0, 6), key(903), DEPTH).unwrap();
    let rule: p00r_stark::salted::TwinRule = |_, _, w| w % 3 == 0;
    let v = p.to_vec();
    let proof: Proof = p00r_stark::zk::prove_zk_twin(PARAMS, AIR_ID, &air, trace(&air, &w, &p.scope), &v, &mut OsRng, rule);
    let mut cd = calldata::to_calldata_zk(&proof, PARAMS, AIR_ID, air.width(), &v);
    let lay = calldata::layout_of_zk(&cd, PARAMS, AIR_ID, &v, air.width(), split(&air).next.len(), quotient_width(&air)).unwrap();
    calldata::twin_words(&mut cd, &lay, rule);
    cases.push(Case { base: bases.len(), op: 0, a: 0, b: 0 });
    bases.push((v, cd));

    // Dishonest provers: the proof is well formed, the statement is false.
    let (w, good) = statement(key(1), &group(0, 5), key(904), DEPTH).unwrap();
    let mut outsider = w.clone();
    outsider.sk = key(50);
    let mut claims = vec![(trace(&air, &outsider, &good.scope), prover::Public { nullifier: tree::nullifier(&key(50), &good.scope), ..good.clone() })];
    claims.push((trace(&air, &w, &good.scope), prover::Public { nullifier: key(51), ..good.clone() }));
    claims.push((trace(&air, &w, &good.scope), prover::Public { root: key(52), ..good.clone() }));
    claims.push((trace(&air, &w, &key(53)), good.clone()));
    let mut skipped = w.clone();
    skipped.path[0] = None;
    claims.push((trace(&air, &skipped, &good.scope), good.clone()));
    let mut zero = trace(&air, &w, &good.scope);
    zero.values.iter_mut().for_each(|x| *x = F::zero());
    claims.push((zero, prover::Public { nullifier: zero_digest(), ..good }));
    for (t, p) in claims {
        cases.push(Case { base: bases.len(), op: 0, a: 0, b: 0 });
        bases.push((p.to_vec(), prove_trace(&air, t, &p.to_vec())));
    }

    let mut r = StdRng::seed_from_u64(20261214);
    for base in 0..honest {
        let len = bases[base].1.len() as u32;
        // The header and the opened values densely, then the rest of the proof.
        let head = 65 + 20 * (air.width() + split(&air).next.len() + quotient_width(&air)) as u32 + 8 * 32 + 24;
        for k in 0..120 {
            let a = if k < 10 { [0, 1, 33, 65, 64, head - 1, head - 4, head - 24, head, len - 1][k] } else if k < 50 { r.gen_range(0..head) } else { r.gen_range(head..len) };
            cases.push(Case { base, op: 1, a, b: r.gen_range(1..256) });
        }
        // Words rewritten as v + p, where a word is an opened value: one value, one encoding.
        for _ in 0..8 {
            let a = 65 + 4 * r.gen_range(0..(head - 65 - 8 * 32 - 24) / 4);
            let v = u32::from_be_bytes(bases[base].1[a as usize..a as usize + 4].try_into().unwrap());
            cases.push(Case { base, op: 6, a, b: v + P });
        }
        for a in 0..24 {
            let v = bases[base].0[a as usize].as_canonical_u32();
            cases.push(Case { base, op: 4, a, b: (v + r.gen_range(1..P)) % P });
            cases.push(Case { base, op: 4, a, b: v + P });
        }
        for a in [0, 1, 64, head - 1, head, len / 2, len - 1] {
            cases.push(Case { base, op: 2, a, b: 0 });
        }
        cases.push(Case { base, op: 3, a: 0, b: 0 });
        cases.push(Case { base, op: 7, a: 23, b: 0 });
        cases.push(Case { base, op: 7, a: 0, b: 0 });
        cases.push(Case { base, op: 5, a: ((base + 1) % honest) as u32, b: 0 });
    }

    let mut out = (bases.len() as u32).to_be_bytes().to_vec();
    for (v, proof) in &bases {
        v.iter().for_each(|x| out.extend(x.as_canonical_u32().to_be_bytes()));
        out.extend((proof.len() as u32).to_be_bytes());
        out.extend(proof);
    }
    out.extend((cases.len() as u32).to_be_bytes());
    let mut accepted = 0;
    for c in &cases {
        let mut proof = bases[c.base].1.clone();
        let mut v: Vec<u32> = bases[c.base].0.iter().map(|x| x.as_canonical_u32()).collect();
        let a = c.a as usize;
        match c.op {
            1 => proof[a] ^= c.b as u8,
            2 => proof.truncate(a),
            3 => proof.push(0),
            4 => v[a] = c.b,
            5 => v = bases[a].0.iter().map(|x| x.as_canonical_u32()).collect(),
            6 => proof[a..a + 4].copy_from_slice(&c.b.to_be_bytes()),
            7 => v.truncate(a),
            _ => {}
        }
        let ok = v.iter().all(|x| *x < P) && verify(&air, &v.iter().map(|x| F::from_canonical_u32(*x)).collect::<Vec<_>>(), &proof).is_ok();
        // Only the untouched proofs of true statements may pass.
        assert_eq!(ok, c.op == 0 && c.base <= honest, "base {} op {} a {} b {}", c.base, c.op, c.a, c.b);
        accepted += ok as usize;
        out.extend((c.base as u16).to_be_bytes());
        out.extend([ok as u8, c.op]);
        out.extend(c.a.to_be_bytes());
        out.extend(c.b.to_be_bytes());
    }
    std::fs::create_dir_all(OUT).unwrap();
    std::fs::write(format!("{OUT}corpus.bin"), &out).unwrap();
    println!("{} proofs, {} cases, {accepted} accepted; a proof is {} bytes", bases.len(), cases.len(), bases[0].1.len());
}

fn keccak(data: &[u8]) -> [u8; 32] {
    let mut k = Keccak::v256();
    k.update(data);
    let mut out = [0; 32];
    k.finalize(&mut out);
    out
}

/// `KoyMembersPQ.scopeOf`.
fn scope_of(chain_id: u64, contract: &[u8], topic: &[u8; 32]) -> Digest {
    let mut data = [0u8; 96];
    data[24..32].copy_from_slice(&chain_id.to_be_bytes());
    data[44..64].copy_from_slice(contract);
    data[64..].copy_from_slice(topic);
    let mut d = keccak(&data);
    for w in d.chunks_mut(4) {
        let v = u32::from_be_bytes(w.try_into().unwrap()) % P;
        w.copy_from_slice(&v.to_be_bytes());
    }
    from_word(&d).unwrap()
}

fn unhex(s: &str) -> Vec<u8> {
    let s = s.strip_prefix("0x").unwrap_or(s);
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex")).collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn endorse(a: &[String]) {
    let (dir, chain, contract, topic) = (&a[0], a[1].parse().unwrap(), unhex(&a[2]), unhex(&a[3]));
    let (n, index): (u64, u64) = (a[4].parse().unwrap(), a[5].parse().unwrap());
    let seed = a.get(6).map_or(0, |s| s.parse().unwrap());
    let g = group(seed, n);
    let (w, p) = statement(key(seed + index), &g, scope_of(chain, &contract, &topic.try_into().unwrap()), DEPTH).unwrap();
    let t = std::time::Instant::now();
    let proof = prove(&MembersAir::default(), &w, &p);
    eprintln!("proved in {:?}, {} bytes", t.elapsed(), proof.len());
    let t = std::time::Instant::now();
    verify(&MembersAir::default(), &p.to_vec(), &proof).unwrap();
    eprintln!("checked in {:?}", t.elapsed());
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(format!("{dir}/proof.bin"), &proof).unwrap();
    // Words: root, nullifier, then the commitments in order.
    let mut out = [to_word(&p.root), to_word(&p.nullifier)].concat();
    g.iter().for_each(|c| out.extend(to_word(c)));
    std::fs::write(format!("{dir}/words.bin"), &out).unwrap();
    println!("root 0x{} nullifier 0x{}", hex(&to_word(&p.root)), hex(&to_word(&p.nullifier)));
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("corpus") => corpus(),
        Some("endorse") if a.len() >= 7 => endorse(&a[1..]),
        _ => panic!("usage: members-fixtures corpus | endorse DIR CHAIN_ID CONTRACT TOPIC N INDEX [SEED]"),
    }
}
