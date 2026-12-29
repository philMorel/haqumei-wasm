#!/usr/bin/env python3
"""Read trusted pinned upstream metadata, never execute source instructions."""
import hashlib,json,pathlib,re,sys,tomllib
src=pathlib.Path(sys.argv[1]); root=pathlib.Path(__file__).resolve().parents[1]
lock=tomllib.loads((src/"Cargo.lock").read_text())
def pkg(name):
    p=[x for x in lock["package"] if x["name"]==name]
    if len(p)!=1:raise SystemExit(f"Expected one pinned {name} entry, got {len(p)}")
    return p[0]
vib=pkg("vibrato-rkyv")
wasm=pkg("wasm-bindgen")
b=(src/"haqumei/build.rs").read_text()
url=re.search(r'const DICTIONARY_URL:.*?=\s*"([^"]+)";',b,re.S)
sha=re.search(r'const COMPRESSED_DICTIONARY_HASH:.*?=\s*"([0-9a-f]{64})";',b,re.S)
if not url or not sha or not re.fullmatch(r"https://github\.com/o24s/haqumei/releases/download/dictionary-[0-9]+/dictionary\.tar\.zst",url.group(1)):
    raise SystemExit("Upstream dictionary release metadata changed; manual port review needed")
# All model source files and model-license bytes are pinned. A future tag
# with changed ONNX or rights metadata must regenerate/review the port;
# never silently reuse stale generated Rust trees or Kanalizer weights.
pinned=json.loads((root/"runtime/manifest.json").read_text())
known=pinned["modelSources"]
required={"haqumei/yomi_model/nani_enc.onnx","haqumei/yomi_model/nani_model.onnx",
          "haqumei-kanalizer/model/kanalizer_encoder.onnx","haqumei-kanalizer/model/kanalizer_decoder_step.onnx",
          "haqumei-kanalizer/LICENSE"}
if set(known)!=required:raise SystemExit("Pinned model source inventory incomplete")
for name,h in known.items():
    file=src/name
    if not file.is_file() or hashlib.sha256(file.read_bytes()).hexdigest()!=h:
        raise SystemExit(f"Upstream model/source license changed: {name}; regenerate and review browser inference before publishing")
result={"vibratoVersion":vib["version"],"vibratoSha256":vib["checksum"],"wasmBindgenVersion":wasm["version"],"dictionaryUrl":url.group(1),"dictionaryArchiveSha256":sha.group(1),"modelSources":known}
print(json.dumps(result))
