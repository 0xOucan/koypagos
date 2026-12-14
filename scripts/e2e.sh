#!/usr/bin/env bash
# Full browser tests: real Postgres, real API in demo mode, production web build.
set -euo pipefail
cd "$(dirname "$0")/.."
BASE=${TEST_DATABASE_URL:-postgres://koy:koy@127.0.0.1:55432/koy}
DB="e2e_$(date +%s)"
psql -q "$BASE" -c "CREATE DATABASE $DB"
cargo build -q -p koy-api
pnpm --filter @koy/web build >/dev/null
PAYMENT_MODE=demo DATABASE_URL="${BASE%/*}/$DB" IDENTITY_ISSUER_SECRET=e2e-e2e-e2e-e2e-e2e-e2e-e2e-e2e- RUST_LOG=warn target/debug/koy-api & API=$!
pnpm --filter @koy/web exec vite preview >/dev/null & WEB=$!
trap 'kill $API $WEB 2>/dev/null || true; wait 2>/dev/null || true; psql -q "$BASE" -c "DROP DATABASE IF EXISTS $DB WITH (FORCE)"' EXIT
for u in http://localhost:8080/readyz http://localhost:4173; do curl -sf --retry 40 --retry-delay 1 --retry-all-errors -o /dev/null "$u"; done
pnpm exec playwright test tests/e2e/koy.spec.ts "$@"
