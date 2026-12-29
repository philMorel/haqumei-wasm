#!/usr/bin/env bash
set -euo pipefail
R="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
[[ $# == 2 ]] || { echo "Usage: $0 fresh-prepared-source-dir fresh-output-dir" >&2; exit 2; }
WORK="$(realpath -m "$1")"; OUT="$(realpath -m "$2")"
[[ ! -e "$OUT" ]] || { echo "Output exists: $OUT" >&2; exit 2; }
[[ -d "$WORK/.git" ]] || "$R/scripts/prepare-upstream.sh" "$WORK"
test "$(git -C "$WORK" rev-parse HEAD)" = "8ace4614dbe0a4497f23456029d80fabad6f9eaa"
test "$(rustc --version | awk '{print $2}')" = "1.101.0"
test "$(wasm-bindgen --version | awk '{print $2}')" = "0.2.127"
CARGO_ROOT="$(cd "${CARGO_HOME:-$HOME/.cargo}" && pwd)"
export RUSTFLAGS="--remap-path-prefix=$WORK=/src/haqumei --remap-path-prefix=$CARGO_ROOT=/cargo"
cargo build --manifest-path "$WORK/Cargo.toml" -p haqumei-wasm --locked --release --target wasm32-unknown-unknown
mkdir "$OUT"
wasm-bindgen --target web --out-dir "$OUT" "$WORK/target/wasm32-unknown-unknown/release/haqumei_wasm.wasm"
mv "$OUT/haqumei_wasm.js" "$OUT/haqumei_dynamic_wasm.js"
mv "$OUT/haqumei_wasm_bg.wasm" "$OUT/haqumei_dynamic_wasm_bg.wasm"
sed -i "s|haqumei_wasm_bg.wasm|haqumei_dynamic_wasm_bg.wasm|g" "$OUT/haqumei_dynamic_wasm.js"
cat "$R/port/dispose-glue.js" >> "$OUT/haqumei_dynamic_wasm.js"
(cd "$OUT"; printf '%s\n' 'a4397261f96083b54f2c719eaaf0d892ecdd865c7527674fd869c9e46289ed95  haqumei_dynamic_wasm_bg.wasm' '47347c9c45f50f5d54c6ead9e19930defe3b48098305ab2965b0d67283670f58  haqumei_dynamic_wasm.js' | sha256sum -c -)
