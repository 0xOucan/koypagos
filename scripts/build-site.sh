#!/usr/bin/env bash
# Builds the SDK, the web app and the public site with its API reference.
set -euo pipefail
cd "$(dirname "$0")/.."
pnpm --filter @koy/sdk build
pnpm --filter @koy/web build
D=apps/site/dist; rm -rf $D; mkdir -p $D/docs $D/fonts
cp apps/site/*.html apps/site/*.css apps/site/*.js apps/site/*.jpg $D/
cp apps/web/public/icon.svg apps/web/public/pey-*.svg $D/; cp apps/web/public/icon.svg apps/docs/index.html apps/docs/start.js $D/docs/
cp node_modules/@scalar/api-reference/dist/browser/standalone.js $D/docs/scalar.js
cp apps/web/node_modules/@fontsource-variable/urbanist/files/urbanist-latin-wght-normal.woff2 apps/web/node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2 $D/fonts/
