use koy_members_stark::{evalgen, solidity};
fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contracts/src/pq/");
    std::fs::write(format!("{root}KoyMembersVerifier.sol"), evalgen::verifier_contract()).unwrap();
    std::fs::write(format!("{root}vendor/Poseidon2BB24Hasher.sol"), solidity::hasher_contract()).unwrap();
}
