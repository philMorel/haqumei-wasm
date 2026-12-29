#!/usr/bin/env python3
import gzip,hashlib,json,pathlib,sys,tarfile,subprocess,datetime
tag,commit,port,meta,archive,out=sys.argv[1:]
meta=json.loads(pathlib.Path(meta).read_text()); out=pathlib.Path(out); archive=pathlib.Path(archive)
def sha(p):return hashlib.file_digest(p.open("rb"),"sha256").hexdigest()
assert sha(archive)==meta["dictionaryArchiveSha256"],"Upstream dictionary SHA mismatch"
version=tag[1:]; name=f"haqumei_dictionary_v{version}.bin.gz"; gzip_path=out/name
parts=[]
with tarfile.open(archive,"r:zst") as t, gzip_path.open("wb") as f, gzip.GzipFile(fileobj=f,mode="wb",mtime=0,filename="") as gz:
    members={x.name.removeprefix("./"):x for x in t.getmembers()}
    for k in ("system.bin","char.bin","matrix.bin"):
        item=members.get(k)
        if item is None or not item.isfile():raise SystemExit(f"Missing dictionary part: {k}")
        h=hashlib.sha256(); n=0
        with t.extractfile(item) as r:
            while b:=r.read(1024*1024):h.update(b);gz.write(b);n+=len(b)
        assert n==item.size
        parts.append({"name":k,"sizeBytes":n,"sha256":h.hexdigest()})
    if "COPYING" not in members:raise SystemExit("Dictionary license missing")
    (out/"COPYING-dictionary.txt").write_bytes(t.extractfile(members["COPYING"]).read())
wasm=out/"haqumei_dynamic_wasm_bg.wasm"; glue=out/"haqumei_dynamic_wasm.js"
m={"portVersion":version+"-wasm.1","haqumeiVersion":version,"haqumeiCommit":commit,"portBaseCommit":port,"dictionaryDate":datetime.datetime.strptime(meta["dictionaryUrl"].split("dictionary-")[1].split("/")[0],"%Y%m%d").date().isoformat(),"dictionaryArchiveSha256":meta["dictionaryArchiveSha256"],"rustc":subprocess.check_output(["rustc","--version"],text=True).strip(),"wasmBindgenVersion":meta["wasmBindgenVersion"],"glue":{"filename":glue.name,"sizeBytes":glue.stat().st_size,"sha256":sha(glue)},"wasm":{"filename":wasm.name,"sizeBytes":wasm.stat().st_size,"sha256":sha(wasm)},"dictionary":{"filename":name,"gzipSizeBytes":gzip_path.stat().st_size,"gzipSha256":sha(gzip_path),"rawSizeBytes":sum(p["sizeBytes"] for p in parts),"parts":parts}}
(out/"manifest.json").write_text(json.dumps(m,indent=2)+"\n")
files=[p for p in sorted(out.iterdir()) if p.is_file() and p.name!="SHA256SUMS"]
(out/"SHA256SUMS").write_text("".join(f"{sha(p)}  {p.name}\n" for p in files))
print(json.dumps(m,indent=2))
