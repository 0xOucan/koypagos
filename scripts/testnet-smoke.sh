#!/usr/bin/env bash
# Runs the real containers (Podman) against Base Sepolia and drives them from a browser.
# Spends testnet ETH from the relayer wallet. Keys are read from ~/.config/koy-testnet.
set -euo pipefail
cd "$(dirname "$0")/.."
K=${KOY_TESTNET_DIR:-$HOME/.config/koy-testnet}; D=contracts/deployments/84532.json
TMP=$(mktemp -d); WEB=
field() { python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))[sys.argv[2]])' $D "$1"; }
cleanup() {
  podman logs koy-smoke-relayer 2>&1 | tail -5 || true
  podman pod rm -f -t 2 koy-smoke >/dev/null 2>&1 || true
  [ -z "$WEB" ] || kill "$WEB" 2>/dev/null || true
  rm -rf "$TMP"
}
trap cleanup EXIT
export ATTESTER_PUBLIC_KEY=$(field issuerKey)
export EVM_CHAIN_ID=84532 RUST_LOG=info RPC=${EVM_RPC_URL:-https://sepolia.base.org}
export RELAYER_AUTH_SECRET=$(openssl rand -hex 32) IDENTITY_ISSUER_SECRET=$(openssl rand -hex 32)
export RELAYER_PRIVATE_KEY=$(cat "$K/relayer.key") ATTESTER_PRIVATE_KEY=$(cat "$K/pq-attester.key") EVM_RPC_URL=$RPC
# Simulated payments must not reach the official registry, and a test member would break the official
# group (proofs need the full member list): use throwaway contracts with the same keys and verifier.
create() { (cd contracts && forge create "src/pq/$1.sol:$1" --rpc-url "$RPC" --keystore "$K/keystore/deployer" --password-file "$K/pass" --broadcast --json --constructor-args "${@:2}" | grep -oP '"deployedTo":\s*"\K0x\w+'); }
export ATTESTATION_REGISTRY_ADDRESS=$(create KoyAttestationsPQ "$(field ownerKey)" "$ATTESTER_PUBLIC_KEY")
sleep 4 # public nodes may still answer with the previous nonce
export MEMBERS_ADDRESS=$(create KoyMembersPQ "$(field ownerKey)" "$ATTESTER_PUBLIC_KEY" "$(field KoyMembersVerifier)" "$(field Poseidon2BB24Hasher)")
echo "throwaway registry $ATTESTATION_REGISTRY_ADDRESS members $MEMBERS_ADDRESS"
PG=$(openssl rand -hex 12); export POSTGRES_PASSWORD=$PG DATABASE_URL=postgres://koy:$PG@127.0.0.1:5432/koy
podman pod create --name koy-smoke -p 127.0.0.1:8080:8080 -p 127.0.0.1:8090:8090 >/dev/null
podman run -d --pod koy-smoke --name koy-smoke-db -e POSTGRES_USER=koy -e POSTGRES_DB=koy -e POSTGRES_PASSWORD docker.io/library/postgres:17-alpine >/dev/null
# Each container gets only its own variables: the relayer never sees the attester key or the database.
podman run -d --pod koy-smoke --name koy-smoke-relayer --read-only --tmpfs /data:mode=1777 --cap-drop ALL -e BIND=0.0.0.0:8090 -e RELAYER_DB=/data/relayer.db -e RELAYER_AUTH_SECRET -e EVM_RPC_URL -e EVM_CHAIN_ID -e ATTESTATION_REGISTRY_ADDRESS -e MEMBERS_ADDRESS -e ATTESTER_PUBLIC_KEY -e RELAYER_PRIVATE_KEY -e RUST_LOG "koy-relayer:${TAG:-0.1.0}" >/dev/null
until podman exec koy-smoke-db pg_isready -h 127.0.0.1 -U koy >/dev/null 2>&1; do sleep 1; done
podman run -d --pod koy-smoke --name koy-smoke-api --read-only --cap-drop ALL -e BIND=0.0.0.0:8080 -e PAYMENT_MODE=demo -e DATABASE_URL -e IDENTITY_ISSUER_SECRET -e ATTESTER_PRIVATE_KEY -e ATTESTATION_REGISTRY_ADDRESS -e MEMBERS_ADDRESS -e EVM_CHAIN_ID -e RELAYER_INTERNAL_URL=http://127.0.0.1:8090 -e RELAYER_AUTH_SECRET -e RUST_LOG "koy-api:${TAG:-0.1.0}" >/dev/null
pnpm --filter @koy/web build >/dev/null
(cd apps/web && exec node_modules/.bin/vite preview >/dev/null) & WEB=$!
for u in http://localhost:8090/readyz http://localhost:8080/readyz http://localhost:4173; do curl -sf --retry 40 --retry-delay 1 --retry-all-errors -o /dev/null "$u"; done
pnpm exec playwright test tests/e2e/onchain.spec.ts tests/e2e/koy.spec.ts -g "respaldo|ver un contacto"
echo "waiting for the reputation facts"
for _ in $(seq 60); do [ "$(podman exec koy-smoke-db psql -U koy -qAt -c "SELECT count(*) FILTER (WHERE relay_status='CONFIRMED') >= 2 FROM reputation_events")" = t ] && break; sleep 2; done
podman exec koy-smoke-db psql -U koy -qAt -c "SELECT kind, relay_status, tx_hash FROM reputation_events"
podman exec koy-smoke-db psql -U koy -qAt -c "SELECT 'member', relay_status, tx_hash FROM members UNION ALL SELECT 'endorsement', relay_status, tx_hash FROM endorsements"
# The profile counters in contract state must match the database.
OK=1
for a in $(podman exec koy-smoke-db psql -U koy -qAt -c "SELECT DISTINCT subject_id FROM reputation_events WHERE relay_status='CONFIRMED'"); do
  R=$(curl -sf "http://localhost:8080/v1/reputation/$a")
  SUBJECT=$(python3 -I -c 'import json,sys; s=json.loads(sys.argv[1])["subject"]; print("0x"+s.removeprefix("0x"))' "$R")
  CHAIN=$(cast call "$ATTESTATION_REGISTRY_ADDRESS" 'countsOf(bytes32)(uint32[6])' "$SUBJECT" --rpc-url "$RPC")
  python3 -I - "$R" "$CHAIN" <<'PY' || OK=0
import json, sys
kinds = ["CONTACT_REVEALED", "REFUND_CONFIRMED", "UNRESOLVED_REQUEST", "GOODS_COMPLETED", "SERVICE_COMPLETED", "REVIEW_RECEIVED"]
db = [json.loads(sys.argv[1])["counts"].get(k, 0) for k in kinds]
chain = json.loads(sys.argv[2])
print("profile counters: database", db, "contract", chain, "OK" if db == chain else "MISMATCH")
sys.exit(db != chain)
PY
done
[ $OK = 1 ]
