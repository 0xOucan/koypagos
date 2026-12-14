#!/usr/bin/env bash
# Usage: KOY_API_URL=http://localhost:8080/v1 KOY_API_KEY=koysk_... ./cobro.sh 15000 "Pedido 1042" pedido-1042
set -euo pipefail
: "${KOY_API_URL:?}" "${KOY_API_KEY:?}"
BODY=$(python3 -I -c 'import json,sys; print(json.dumps({"amountCentavos": int(sys.argv[1]), "concept": sys.argv[2]}))' "$1" "$2")
# The header goes through stdin so the key does not show up in the process list.
call() { curl -fsS -H @- "$@" <<< "Authorization: Bearer $KOY_API_KEY"; }
P=$(call "$KOY_API_URL/payments" -H "Idempotency-Key: $3" -H "Content-Type: application/json" -d "$BODY")
ID=$(python3 -I -c 'import json,sys; print(json.loads(sys.argv[1])["id"])' "$P")
call "$KOY_API_URL/payments/$ID"; echo
