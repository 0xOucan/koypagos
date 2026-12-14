//! "I am a member, and this is my only endorsement of this topic", as a STARK: hashes only, no
//! pairing and no elliptic curve. Unaudited; testnet only.
//!
//! Public: the members' tree root, the topic's scope and a nullifier. Secret: the member's key
//! `sk` and its place in the tree. The proof shows that
//!
//! - `commitment = h(sk, 0, PK)` and `leaf = h(commitment, 0, LEAF)` is in the tree with that root;
//! - `nullifier = h(h(sk, 0, NK), scope, NF)`: one per member and scope, and it names neither.
//!
//! The contract wraps the commitment into the leaf itself. Without that tag a member could
//! register `h(leaf1, leaf2, NODE)` and own a whole subtree of memberships.
//!
//! The STARK (`p00r-stark`), Poseidon2 and the Solidity generator come from the p00rtal audit kit
//! (see `crates/vendor/README.md`); the statement, its AIR and the tests are KOY's.

pub mod air;
pub mod evalgen;
pub mod poseidon2;
pub mod prover;
pub mod solidity;
#[cfg(test)]
mod tests;
pub mod tree;
pub mod words;
#[cfg(target_arch = "wasm32")]
pub mod wasm;

pub use air::{MembersAir, DEPTH};
pub use poseidon2::Digest;
pub use prover::{Public, Witness};

/// The proof configuration: `p00r_stark`'s P2 (BabyBear^5, blowup 16, 46 queries, 20 grinding bits).
pub mod config {
    pub use p00r_stark::{calldata, Challenge, Params, Val, EXT_DEGREE};
    pub type Proof = p00r_stark::zk::ZkProof;
    pub const PARAMS: Params = p00r_stark::PARAMS_P2;
    /// The AIR's id in the transcript header: ASCII "kmb1".
    pub const AIR_ID: u32 = 0x6b6d_6231;
}
