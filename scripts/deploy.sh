#!/usr/bin/env bash
# Copies the committed tree to a server and starts one stack. Rollback: REF=<older tag> again.
set -euo pipefail
cd "$(dirname "$0")/.."
STACK=${1:?app or relayer}; : "${HOST:?HOST=user@server}"; REF=${REF:-HEAD}
[ "$STACK" = app ] || [ "$STACK" = relayer ] || { echo "app or relayer" >&2; exit 1; }
ssh "$HOST" "test -f koy/infra/$STACK.env" || { echo "Create ~/koy/infra/$STACK.env on the server first, from infra/$STACK.env.example (chmod 600)" >&2; exit 1; }
git archive "$REF" | ssh "$HOST" 'mkdir -p koy && tar -x -C koy'
if [ "$STACK" = app ] && [ -f release/SHA256SUMS ]; then ssh "$HOST" 'mkdir -p koy/release'; scp release/*.apk release/SHA256SUMS "$HOST:koy/release/"; fi
ssh "$HOST" "cd koy && docker compose -f docker-compose.$STACK.yml --env-file infra/$STACK.env up -d --build --wait && docker compose -f docker-compose.$STACK.yml --env-file infra/$STACK.env ps"
