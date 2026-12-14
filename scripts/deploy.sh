#!/usr/bin/env bash
# Builds one stack's images here, sends them to a server and starts it. A 1 GB server cannot compile Rust.
# Rollback: check out the older tag and run it again. SSH_CONFIG=file uses another ssh config.
set -euo pipefail
cd "$(dirname "$0")/.."
STACK=${1:?app or relayer}; : "${HOST:?HOST=user@server}"; ENGINE=${ENGINE:-podman}
case $STACK in app) IMAGES="koy-api koy-web" ;; relayer) IMAGES="koy-relayer" ;; *) echo "app or relayer" >&2; exit 1 ;; esac
[ -z "$(git status --porcelain)" ] || { echo "Commit first: what runs must match a commit" >&2; exit 1; }
SSH=(-F "${SSH_CONFIG:-$HOME/.ssh/config}"); run() { ssh "${SSH[@]}" "$HOST" "$@"; }
run "test -f koy/infra/$STACK.env" || { echo "Create ~/koy/infra/$STACK.env on the server first, from infra/$STACK.env.example (chmod 600)" >&2; exit 1; }
for i in $IMAGES; do
  if [ "$i" = koy-web ]; then args=(-f infra/web.Dockerfile); else args=(-f infra/rust.Dockerfile --build-arg "BIN=$i"); fi
  "$ENGINE" build -q "${args[@]}" -t "localhost/$i:0.1.0" .
  "$ENGINE" save "localhost/$i:0.1.0" | gzip -1 | run 'gunzip | docker load'
done
git archive HEAD "docker-compose.$STACK.yml" | run 'mkdir -p koy && tar -x -C koy'
if [ "$STACK" = app ] && [ -f release/SHA256SUMS ]; then run 'mkdir -p koy/release'; scp -q "${SSH[@]}" release/*.apk release/SHA256SUMS "$HOST:koy/release/"; fi
C="docker compose -f docker-compose.$STACK.yml --env-file infra/$STACK.env"
run "cd koy && $C up -d --no-build --wait && $C ps && docker image prune -f >/dev/null"
