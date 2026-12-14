#!/usr/bin/env bash
# Dumps Postgres on VPS 01 and encrypts it here with age. The plain dump never touches a disk.
# Restore: age -d -i key.txt FILE | ssh HOST 'cd koy && docker compose -f docker-compose.app.yml --env-file infra/app.env exec -T db pg_restore -U koy -d koy --clean --if-exists'
set -euo pipefail
cd "$(dirname "$0")/.."
: "${HOST:?HOST=user@server}" "${AGE_RECIPIENT:?AGE_RECIPIENT=age1...}"
SSH=(-F "${SSH_CONFIG:-$HOME/.ssh/config}")
umask 077; mkdir -p backups; OUT=backups/koy-$(date -u +%Y%m%dT%H%M%SZ).dump.age
ssh "${SSH[@]}" "$HOST" 'cd koy && docker compose -f docker-compose.app.yml --env-file infra/app.env exec -T db pg_dump -U koy -Fc koy' | age -r "$AGE_RECIPIENT" > "$OUT.part"
mv "$OUT.part" "$OUT"; ls -l "$OUT"
