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
  if [ "$i" = koy-web ]; then
    # Same content as infra/web.Dockerfile, without copying node_modules through a container: seconds, not minutes.
    scripts/build-site.sh; W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
    cp -r apps/web/dist "$W/app"; cp -r apps/site/dist "$W/site"; cp infra/Caddyfile "$W/"; chmod 755 "$W"
    printf 'FROM docker.io/library/caddy:2-alpine\nCOPY Caddyfile /etc/caddy/Caddyfile\nCOPY app /srv/app\nCOPY site /srv/site\n' > "$W/Dockerfile"
    "$ENGINE" build -q -t "localhost/$i:0.1.0" "$W"
  else "$ENGINE" build -q -f infra/rust.Dockerfile --build-arg "BIN=$i" -t "localhost/$i:0.1.0" .; fi
  "$ENGINE" save "localhost/$i:0.1.0" | gzip -1 | run 'gunzip | docker load'
done
git archive HEAD "docker-compose.$STACK.yml" | run 'mkdir -p koy && tar -x -C koy'
if [ "$STACK" = app ] && [ -f release/SHA256SUMS ]; then run 'mkdir -p koy/release'; scp -q "${SSH[@]}" release/*.apk release/SHA256SUMS "$HOST:koy/release/"; fi
C="docker compose -f docker-compose.$STACK.yml --env-file infra/$STACK.env"
run "cd koy && $C up -d --no-build --wait && $C ps && docker image prune -f >/dev/null"
