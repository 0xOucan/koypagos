#!/usr/bin/env bash
# Builds the membership prover for the browser into packages/crypto/wasm (committed, so building
# the app does not need Rust). Needs the wasm32 target and wasm-bindgen-cli 0.2.129.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$PWD=/koy"$'\x1f'"--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"$'\x1f'"--remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup"
(cd crates/koy-members-stark && cargo build --release --locked --lib --target wasm32-unknown-unknown)
wasm-bindgen --target web --out-dir packages/crypto/wasm crates/koy-members-stark/target/wasm32-unknown-unknown/release/koy_members_stark.wasm
rm -f packages/crypto/wasm/*_bg.wasm.d.ts
ls -la packages/crypto/wasm
