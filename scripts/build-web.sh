#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK_DIR="${1:-$ROOT/.work/haqumei}"
OUT_DIR="${2:-$ROOT/pkg}"
RUNTIME_DIR="$ROOT/runtime/v0.12.5-wasm.1"

if [ ! -d "$WORK_DIR/.git" ]; then
  "$ROOT/scripts/prepare-upstream.sh" "$WORK_DIR"
fi
command -v wasm-bindgen >/dev/null
expected_bindgen="$(awk '/name = "wasm-bindgen"/ { getline; gsub(/"/, "", $3); print $3; exit }' "$WORK_DIR/Cargo.lock")"
actual_bindgen="$(wasm-bindgen --version | awk '{print $2}')"
test -n "$expected_bindgen"
test "$actual_bindgen" = "$expected_bindgen"

# Normalize embedded Rust source paths so the CI checkout, developer machine,
# and registry cache roots produce the same runtime.
WORK_DIR="$(cd "$WORK_DIR" && pwd)"
CARGO_ROOT="$(cd "${CARGO_HOME:-$HOME/.cargo}" && pwd)"
export RUSTFLAGS="--remap-path-prefix=$WORK_DIR=/src/haqumei --remap-path-prefix=$CARGO_ROOT=/cargo"
cargo build --manifest-path "$WORK_DIR/Cargo.toml" \
  -p haqumei-wasm --locked --release --target wasm32-unknown-unknown
rm -rf "$OUT_DIR"
wasm-bindgen --target web --out-dir "$OUT_DIR" \
  "$WORK_DIR/target/wasm32-unknown-unknown/release/haqumei_wasm.wasm"

cmp "$OUT_DIR/haqumei_wasm_bg.wasm" "$RUNTIME_DIR/haqumei_wasm_bg.wasm"
cmp "$OUT_DIR/haqumei_wasm.js" "$RUNTIME_DIR/haqumei_wasm.js"
cmp "$OUT_DIR/haqumei_wasm.d.ts" "$RUNTIME_DIR/haqumei_wasm.d.ts"
cmp "$OUT_DIR/haqumei_wasm_bg.wasm.d.ts" "$RUNTIME_DIR/haqumei_wasm_bg.wasm.d.ts"
node "$ROOT/scripts/verify-runtime.mjs"
node "$ROOT/scripts/smoke-runtime.mjs" "$OUT_DIR" "$RUNTIME_DIR"
echo "Web build matches committed runtime assets."
