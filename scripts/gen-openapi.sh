#!/usr/bin/env bash
# Regenerates the OpenAPI file and the SDK types from the API source.
set -euo pipefail
cd "$(dirname "$0")/.."
PAYMENT_MODE=demo IDENTITY_ISSUER_SECRET=$(printf '0%.0s' {1..32}) DATABASE_URL=postgres://x/x cargo run -q -p koy-api openapi > packages/sdk-ts/openapi.json
pnpm --filter @koy/sdk generate
pnpm --filter @koy/sdk build
