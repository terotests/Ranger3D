#!/usr/bin/env bash
# The web build: dist/web/rg3d.wasm (crates/rg3d_c with rg_gl) and r3d.js,
# the page's side (web/r3d.js). Sliqtly copies both from here.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT="${1:-dist/web}"
cargo build --release --target wasm32-wasip1 -p rg3d_c
mkdir -p "$OUT"
cp target/wasm32-wasip1/release/rg3d_c.wasm "$OUT/rg3d.wasm"
if command -v wasm-opt >/dev/null 2>&1; then
  wasm-opt -O2 --strip-debug --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext "$OUT/rg3d.wasm" -o "$OUT/rg3d.wasm" || true
fi
cp web/r3d.js "$OUT/r3d.js"
echo "web: $OUT/rg3d.wasm ($(wc -c < "$OUT/rg3d.wasm") bytes), $OUT/r3d.js"
