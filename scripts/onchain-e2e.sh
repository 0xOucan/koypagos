#!/usr/bin/env bash
# Browser -> API -> relayer -> contracts, on a local fork of Base Sepolia.
# Signatures (SLH-DSA) and proofs (STARK) are real. No real funds, throwaway keys.
set -euo pipefail
cd "$(dirname "$0")/.."
BASE=${TEST_DATABASE_URL:-postgres://koy:koy@127.0.0.1:55432/koy}
DB="chain_$(date +%s)"; TMP=$(mktemp -d); PIDS=()
cleanup() { kill "${PIDS[@]}" 2>/dev/null || true; wait 2>/dev/null || true; psql -q "$BASE" -c "DROP DATABASE IF EXISTS $DB WITH (FORCE)"; rm -rf "$TMP"; }
trap cleanup EXIT
export RPC=http://127.0.0.1:8549
anvil --fork-url "${FORK_RPC_URL:-https://sepolia.base.org}" --chain-id 84532 --port 8549 --silent & PIDS+=($!)
until cast chain-id --rpc-url $RPC >/dev/null 2>&1; do sleep 0.5; done
# New keys on every run: the well-known Anvil keys have delegated code on Base Sepolia.
key() { cast wallet new --json | python3 -I -c 'import json,sys; d=json.load(sys.stdin); w=d[0]; print(w["address"], w["private_key"])'; }
read -r OWNER OWNER_KEY < <(key); read -r REL REL_KEY < <(key)
cargo build -q --release -p koy-sign
for k in owner issuer; do target/release/koy-sign keygen "$TMP/$k.key" >/dev/null; done
for a in "$OWNER" "$REL"; do cast rpc --rpc-url $RPC anvil_setBalance "$a" 0xde0b6b3a7640000 >/dev/null; done
(cd contracts && FOUNDRY_PROFILE=pq PQ_OWNER=$(../target/release/koy-sign public "$TMP/owner.key") PQ_ISSUER=$(../target/release/koy-sign public "$TMP/issuer.key") forge script script/pq/DeployPQ.s.sol --rpc-url $RPC --private-key "$OWNER_KEY" --broadcast) > "$TMP/deploy.log" 2>&1 || { cat "$TMP/deploy.log"; exit 1; }
export ATTESTATION_REGISTRY_ADDRESS=$(grep -oP 'ATTESTATION_REGISTRY_ADDRESS=\K0x\w+' "$TMP/deploy.log" | head -1) MEMBERS_ADDRESS=$(grep -oP 'MEMBERS_ADDRESS=\K0x\w+' "$TMP/deploy.log" | head -1)
echo "registry $ATTESTATION_REGISTRY_ADDRESS members $MEMBERS_ADDRESS"
psql -q "$BASE" -c "CREATE DATABASE $DB"
cargo build -q -p koy-api -p koy-relayer
export RELAYER_AUTH_SECRET=$(openssl rand -hex 32) EVM_CHAIN_ID=84532 RUST_LOG=warn
RELAYER_DB="$TMP/relayer.db" EVM_RPC_URL=$RPC ATTESTER_PUBLIC_KEY=$(target/release/koy-sign public "$TMP/issuer.key") RELAYER_PRIVATE_KEY=$REL_KEY target/debug/koy-relayer & PIDS+=($!)
PAYMENT_MODE=demo DATABASE_URL="${BASE%/*}/$DB" IDENTITY_ISSUER_SECRET=$(openssl rand -hex 32) ATTESTER_PRIVATE_KEY=$(cat "$TMP/issuer.key") RELAYER_INTERNAL_URL=http://127.0.0.1:8090 target/debug/koy-api & PIDS+=($!)
pnpm --filter @koy/web build >/dev/null
pnpm --filter @koy/web exec vite preview >/dev/null & PIDS+=($!)
for u in http://localhost:8090/readyz http://localhost:8080/readyz http://localhost:4173; do curl -sf --retry 40 --retry-delay 1 --retry-all-errors -o /dev/null "$u"; done
pnpm exec playwright test tests/e2e/onchain.spec.ts
