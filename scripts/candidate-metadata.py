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
# An unchanged exact ONNX model is required by the browser's generated Rust tree.
known={"nani_enc.onnx":"22f9a0c8219a1a1aa8452bd3b4025d6225b954ed47dd35c3125a5f4300be6df9","nani_model.onnx":"750d00f008ab2444ef4b8d1e101f18c64f8cf81c6336be613fc7017d007b0644"}
for n,h in known.items():
    if hashlib.sha256((src/"haqumei/yomi_model"/n).read_bytes()).hexdigest()!=h:
        raise SystemExit("Upstream 何 model changed; regenerate the browser decision-tree evaluator before publishing")
result={"vibratoVersion":vib["version"],"vibratoSha256":vib["checksum"],"wasmBindgenVersion":wasm["version"],"dictionaryUrl":url.group(1),"dictionaryArchiveSha256":sha.group(1)}
print(json.dumps(result))
