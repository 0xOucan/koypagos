#!/usr/bin/env bash
# Downloads the Semaphore depth-16 prover files that the app serves itself.
set -euo pipefail
cd "$(dirname "$0")/../apps/web/public"
mkdir -p semaphore && cd semaphore
for f in semaphore-16.wasm semaphore-16.zkey; do
  [ -f "$f" ] || curl -fsSL "https://snark-artifacts.pse.dev/semaphore/4.13.0/$f" -o "$f"
done
sha256sum -c ../../semaphore.sha256
