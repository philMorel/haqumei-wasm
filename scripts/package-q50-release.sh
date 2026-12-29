#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
[[ $# == 2 ]] || { echo "Usage: $0 FRESH_WORK FRESH_OUTPUT" >&2; exit 2; }
work="$(realpath -m "$1")"; out="$(realpath -m "$2")"
"$root/scripts/build-runtime.sh" "$work" "$out"
cp "$root/runtime/v0.12.5-wasm.1/haqumei_dictionary_v0.12.5.bin.gz" "$out/"
cp "$root/runtime/manifest.json" "$out/manifest.json"
cp "$root/LICENSE" "$root/LICENSE-pyopenjtalk.txt" "$root/LICENSE-kanalizer.txt" "$root/COPYING-dictionary.txt" "$out/"
python3 - "$out" <<'PY'
import hashlib,json,pathlib,sys
p=pathlib.Path(sys.argv[1]);m=json.loads((p/'manifest.json').read_text())
for a,n,h in [(m['wasm'],'sizeBytes','sha256'),(m['glue'],'sizeBytes','sha256'),(m['dictionary'],'gzipSizeBytes','gzipSha256')]:
 f=p/a['filename'];assert f.stat().st_size==a[n] and hashlib.sha256(f.read_bytes()).hexdigest()==a[h],f
print('Exact q50 release WASM, JS glue and original dictionary verified')
PY
(cd "$out"; sha256sum haqumei_dynamic_wasm_bg.wasm haqumei_dynamic_wasm.js haqumei_dictionary_v0.12.5.bin.gz manifest.json LICENSE LICENSE-pyopenjtalk.txt LICENSE-kanalizer.txt COPYING-dictionary.txt > SHA256SUMS; sha256sum -c SHA256SUMS)
node "$root/scripts/smoke-q50-runtime.mjs" "$out"
