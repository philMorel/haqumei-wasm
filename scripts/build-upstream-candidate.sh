#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TAG="${1:?stable upstream tag required}"
COMMIT="${2:?upstream commit required}"
OUT="${3:-$ROOT/.upstream-watch/candidate}"
WORK="$ROOT/.upstream-watch/work/$TAG"
UPSTREAM="https://github.com/o24s/haqumei.git"
[[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
[[ "$COMMIT" =~ ^[a-f0-9]{40}$ ]]
PINNED="$(node -p 'require(process.argv[1]).haqumeiCommit' "$ROOT/runtime/manifest.json")"
mkdir -p "$(dirname "$WORK")" "$OUT"
OUT="$(cd "$OUT" && pwd)"
if [ -e "$WORK" ]; then
  echo "Candidate checkout already exists; choose a clean job/work directory" >&2
  exit 1
fi
git init -q "$WORK"
git -C "$WORK" remote add origin "$UPSTREAM"
git -C "$WORK" fetch -q --depth 1 origin "refs/tags/$TAG"
git -C "$WORK" checkout -q --detach 'FETCH_HEAD^{commit}'
test "$(git -C "$WORK" rev-parse HEAD)" = "$COMMIT"
git -C "$WORK" fetch -q --depth 1 origin "$PINNED"
python3 "$ROOT/scripts/candidate-metadata.py" "$WORK" > "$OUT/upstream-metadata.json"
# Rebase only port source modifications; preserve new upstream lockfile.
git -C "$WORK" apply --3way --index --exclude=Cargo.lock "$ROOT/port/upstream.patch"
cp -a "$ROOT/port/haqumei-wasm" "$WORK/haqumei-wasm"
cp "$ROOT/port/haqumei/src/nani_model_data.rs" "$ROOT/port/haqumei/src/nani_predict_wasm.rs" "$WORK/haqumei/src/"
cp -a "$ROOT/port/haqumei/src/kanalizer_wasm" "$WORK/haqumei/src/"
git -C "$WORK" apply "$ROOT/port/attach-user.patch"
getmeta() { node -p "require(process.argv[1])[process.argv[2]]" "$OUT/upstream-metadata.json" "$1"; }
VIBRATO="$(getmeta vibratoVersion)"
VIBRATO_HASH="$(getmeta vibratoSha256)"
BINDGEN="$(getmeta wasmBindgenVersion)"
[[ "$BINDGEN" == 0.2.127 ]] || { echo "New glue ABI requires review"; exit 1; }
sed -i -E "s/^version = \"[^\"]+\"/version = \"${TAG#v}-wasm.1\"/;s/^wasm-bindgen = \"[^\"]+\"/wasm-bindgen = \"=$BINDGEN\"/" "$WORK/haqumei-wasm/Cargo.toml"
mkdir -p "$WORK/vendor/vibrato-rkyv"
archive="$(mktemp)"
trap 'rm -f "$archive"' EXIT
curl -fsSL --retry 3 "https://static.crates.io/crates/vibrato-rkyv/vibrato-rkyv-$VIBRATO.crate" -o "$archive"
echo "$VIBRATO_HASH  $archive" | sha256sum -c -
tar -xzf "$archive" --strip-components=1 -C "$WORK/vendor/vibrato-rkyv"
# Compatible tokenizer changes can reapply exactly; conflicts are explicit failures.
(cd "$WORK"; patch --batch --fuzz=0 -p1 < "$ROOT/port/vibrato-rkyv-0.7.20.patch")
CARGO_ROOT="$(cd "${CARGO_HOME:-$HOME/.cargo}" && pwd)"
export RUSTFLAGS="--remap-path-prefix=$WORK=/src/haqumei --remap-path-prefix=$CARGO_ROOT=/cargo"
test "$(wasm-bindgen --version | awk '{print $2}')" = "$BINDGEN"
cargo build --manifest-path "$WORK/Cargo.toml" -p haqumei-wasm --release --target wasm32-unknown-unknown
cargo build --manifest-path "$WORK/Cargo.toml" -p haqumei-wasm --release --target wasm32-unknown-unknown --locked
wasm-bindgen --target web --out-dir "$OUT" "$WORK/target/wasm32-unknown-unknown/release/haqumei_wasm.wasm"
mv "$OUT/haqumei_wasm.js" "$OUT/haqumei_dynamic_wasm.js"
mv "$OUT/haqumei_wasm_bg.wasm" "$OUT/haqumei_dynamic_wasm_bg.wasm"
sed -i "s|haqumei_wasm_bg.wasm|haqumei_dynamic_wasm_bg.wasm|g" "$OUT/haqumei_dynamic_wasm.js"
cat "$ROOT/port/dispose-glue.js" >> "$OUT/haqumei_dynamic_wasm.js"
# The application embeds this JS; never publish an incompatible binary.
expected="$(node -p 'require(process.argv[1]).glue.sha256' "$ROOT/runtime/manifest.json")"
printf '%s  %s\n' "$expected" "$OUT/haqumei_dynamic_wasm.js" | sha256sum -c -
cp "$ROOT/LICENSE" "$ROOT/LICENSE-pyopenjtalk.txt" "$ROOT/LICENSE-kanalizer.txt" "$OUT/"
cp "$WORK/Cargo.lock" "$OUT/Cargo.lock"
curl -fsSL --retry 3 "$(getmeta dictionaryUrl)" -o "$archive"
echo "$(getmeta dictionaryArchiveSha256)  $archive" | sha256sum -c -
python3 "$ROOT/scripts/package-candidate.py" "$TAG" "$COMMIT" "$(git -C "$ROOT" rev-parse HEAD)" "$OUT/upstream-metadata.json" "$archive" "$OUT"
(cd "$OUT"; sha256sum -c SHA256SUMS)
node "$ROOT/scripts/smoke-q50-runtime.mjs" "$OUT"
echo "Verified upstream candidate $TAG ($COMMIT)"
