#!/usr/bin/env python3
"""Resolve only stable upstream tags, including annotated tag peeling."""
import argparse,json,os,pathlib,re,subprocess
REPO="https://github.com/o24s/haqumei.git"
ROOT=pathlib.Path(__file__).resolve().parents[1]
def version(t):
    m=re.fullmatch(r"v(\d+)\.(\d+)\.(\d+)",t)
    return tuple(map(int,m.groups())) if m else None
def discover(lines):
    found={}
    for l in lines.splitlines():
        sha,ref=l.split("\t",1)
        if not ref.startswith("refs/tags/"):continue
        tag=ref.removeprefix("refs/tags/")
        if tag.endswith("^{}"):
            tag=tag[:-3]
            if version(tag):found[tag]=sha
        elif version(tag) and tag not in found:found[tag]=sha
    if not found:raise SystemExit("No stable upstream tags")
    return found
if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("--tag",default="")
    p.add_argument("--force",action="store_true")
    p.add_argument("--self-test",action="store_true")
    a=p.parse_args()
    if a.self_test:
        h=discover("aa\trefs/tags/v0.12.5\nbb\trefs/tags/v0.12.6\ncc\trefs/tags/v0.12.6^{}\ndd\trefs/tags/v0.12.7-rc.1")
        assert max(h,key=version)=="v0.12.6" and h["v0.12.6"]=="cc"
        print("Stable/annotated/prerelease tag detection passed");raise SystemExit
    current=json.loads((ROOT/"runtime/manifest.json").read_text())["haqumeiVersion"]
    refs=discover(subprocess.check_output(["git","ls-remote","--tags",REPO],text=True))
    tag=a.tag or max(refs,key=version)
    if tag not in refs:raise SystemExit("Requested tag is not a stable upstream tag")
    changed=version(tag)>version("v"+current)
    out={"tag":tag,"commit":refs[tag],"changed":str(changed).lower(),"build":str(changed or a.force).lower(),"pinned":"v"+current}
    print(json.dumps(out))
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"],"a") as f:
            for k,v in out.items():f.write(f"{k}={v}\n")
