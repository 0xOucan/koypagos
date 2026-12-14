#!/usr/bin/env bash
# Signed release APK. The keystore lives outside the repository:
#   KOY_KEYSTORE (default ~/.config/koy-release/koy.jks) and KOY_KEYSTORE_PASS_FILE.
set -euo pipefail
cd "$(dirname "$0")/.."
KS=${KOY_KEYSTORE:-$HOME/.config/koy-release/koy.jks}; PASS=${KOY_KEYSTORE_PASS_FILE:-$HOME/.config/koy-release/pass}
BT=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
V=$(python3 -I -c 'import json; print(json.load(open("apps/android/src-tauri/tauri.conf.json"))["version"])')
if [ ! -f "$KS" ]; then
  (umask 077; mkdir -p "$(dirname "$KS")"; [ -f "$PASS" ] || openssl rand -hex 24 > "$PASS"
   "$JAVA_HOME/bin/keytool" -genkeypair -keystore "$KS" -storepass:file "$PASS" -alias koy -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=koy.")
  echo "New signing key at $KS. Back it up: without it, installed apps cannot be updated."
fi
# No local paths (they contain the builder's user name) inside the binary.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$PWD=/koy"$'\x1f'"--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"$'\x1f'"--remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup"
export VITE_API_URL=${VITE_API_URL:-https://api.koypagos.xyz/v1}
(cd apps/android && pnpm tauri android build --apk --target aarch64 --ci)
IN=$(ls -t apps/android/src-tauri/gen/android/app/build/outputs/apk/universal/release/*.apk | head -1)
mkdir -p release; OUT=release/koy-$V.apk; TMP=$(mktemp)
"$BT/zipalign" -f -P 16 4 "$IN" "$TMP"
"$BT/apksigner" sign --ks "$KS" --ks-pass "file:$PASS" --ks-key-alias koy --out "$OUT" "$TMP"; rm -f "$TMP"
"$BT/apksigner" verify --verbose --print-certs "$OUT" | grep -E 'Verif|SHA-256 digest'
(cd release && rm -f ./*.idsig && sha256sum ./*.apk | sed 's# \./# #' > SHA256SUMS && cat SHA256SUMS)
