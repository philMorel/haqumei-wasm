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
getmeta() { node -p "require(process.argv[1])[process.argv[2]]" "$OUT/upstream-metadata.json" "$1"; }
VIBRATO="$(getmeta vibratoVersion)"
VIBRATO_HASH="$(getmeta vibratoSha256)"
BINDGEN="$(getmeta wasmBindgenVersion)"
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
if ! command -v wasm-bindgen >/dev/null || [ "$(wasm-bindgen --version | awk '{print $2}')" != "$BINDGEN" ]; then
  if [ "$BINDGEN" = "0.2.127" ]; then
    cli="wasm-bindgen-$BINDGEN-x86_64-unknown-linux-musl.tar.gz"
    curl -fsSL --retry 3 "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$BINDGEN/$cli" -o "$archive"
    echo "61d4a7dc85acfa0d2354ccc0b8361928c7e52a746d17f28ebaa795ed3dc1614a  $archive" | sha256sum -c -
    tar -xzf "$archive" --strip-components=1 -C "$CARGO_ROOT/bin" "wasm-bindgen-$BINDGEN-x86_64-unknown-linux-musl/wasm-bindgen"
  else
    cargo install wasm-bindgen-cli --version "$BINDGEN" --locked --force
  fi
fi
test "$(wasm-bindgen --version | awk '{print $2}')" = "$BINDGEN"
cargo build --manifest-path "$WORK/Cargo.toml" -p haqumei-wasm --release --target wasm32-unknown-unknown
cargo build --manifest-path "$WORK/Cargo.toml" -p haqumei-wasm --release --target wasm32-unknown-unknown --locked
wasm-bindgen --target web --out-dir "$OUT" "$WORK/target/wasm32-unknown-unknown/release/haqumei_wasm.wasm"
cp "$WORK/Cargo.lock" "$OUT/Cargo.lock"
curl -fsSL --retry 3 "$(getmeta dictionaryUrl)" -o "$archive"
echo "$(getmeta dictionaryArchiveSha256)  $archive" | sha256sum -c -
python3 "$ROOT/scripts/package-candidate.py" "$TAG" "$COMMIT" "$(git -C "$ROOT" rev-parse HEAD)" "$OUT/upstream-metadata.json" "$archive" "$OUT"
node "$ROOT/scripts/verify-runtime.mjs" "$OUT" "$OUT/manifest.json"
node "$ROOT/scripts/smoke-runtime.mjs" "$OUT" "$OUT" "$OUT/manifest.json"
echo "Verified upstream candidate $TAG ($COMMIT)"
