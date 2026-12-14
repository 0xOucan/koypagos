#!/usr/bin/env bash
# Runs every integration example against a demo API.
set -euo pipefail
cd "$(dirname "$0")/.."
BASE=${TEST_DATABASE_URL:-postgres://koy:koy@127.0.0.1:55432/koy}; DB="ex_$(date +%s)"; PIDS=()
trap 'kill "${PIDS[@]}" 2>/dev/null || true; wait 2>/dev/null || true; psql -q "$BASE" -c "DROP DATABASE IF EXISTS $DB WITH (FORCE)"' EXIT
psql -q "$BASE" -c "CREATE DATABASE $DB"
cargo build -q -p koy-api; cargo build -q --manifest-path examples/rust-cli/Cargo.toml
PAYMENT_MODE=demo BIND=127.0.0.1:8081 DATABASE_URL="${BASE%/*}/$DB" IDENTITY_ISSUER_SECRET=$(openssl rand -hex 32) RUST_LOG=warn target/debug/koy-api & PIDS+=($!)
curl -sf --retry 20 --retry-delay 1 --retry-all-errors -o /dev/null http://localhost:8081/readyz
export KOY_API_URL=http://localhost:8081/v1
KOY_API_KEY=$(pnpm --silent --filter @koy/crypto exec tsx scripts/demo-key.ts); export KOY_API_KEY
# Pays every pending demo charge, playing the customer.
payer() { while :; do psql -qAt "${BASE%/*}/$DB" -c "SELECT checkout_token FROM payments WHERE status='PENDING'" | while read -r t; do curl -sf -XPOST -H 'content-type: application/json' -d '{}' "$KOY_API_URL/demo/checkout/$t/pay" || true; done; sleep 1; done; }
echo "== curl"; examples/curl/cobro.sh 15000 "Pedido 1" pedido-1 | grep -o '"status":"[A-Z]*"'
payer & PIDS+=($!)
echo "== external POS"; python3 examples/external-pos/koy_pos.py TICKET-88 15000
echo "== Rust CLI"; examples/rust-cli/target/debug/koy-cli 15000 "Pedido 2" pedido-2
echo "== Node merchant"; PORT=3009 node examples/node-merchant/server.js & PIDS+=($!); sleep 1
A=$(curl -sf -XPOST localhost:3009/orders/1042/pay); B=$(curl -sf -XPOST localhost:3009/orders/1042/pay); [ "$A" = "$B" ] && echo "double click: one charge"
sleep 3; curl -sf localhost:3009/orders/1042/status; echo
echo "== React checkout"; pnpm --silent --filter @koy/example-react-checkout build | tail -n 1
