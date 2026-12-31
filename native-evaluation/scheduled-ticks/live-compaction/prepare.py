#!/usr/bin/env python3
"""Generate exact approved Indexed source + isolated extension in a fresh build directory."""
import argparse,hashlib,json
from pathlib import Path
ROOT=Path(__file__).resolve().parent
BASE=ROOT.parent/"indexed-heap"
HASH="403d5868c07a56c52b57db2943793e413086102c2b49230d65ca09f315864d95"
def main():
    p=argparse.ArgumentParser()
    p.add_argument("directory",type=Path)
    out=p.parse_args().directory.resolve()
    # Never mutate the approved source or overwrite an existing build.
    b=(BASE/"heap.rs").read_bytes()
    if hashlib.sha256(b).hexdigest()!=HASH: raise SystemExit("approved source hash mismatch")
    pins={BASE.parent/"queue.rs":"ec9e938d73487ff8d089e0a79141f7c2f42ae9854e7c125d4ae6c35199080303",
          BASE/"tests.rs":"eef7ff33bb8d094581623a86f43e9feb5acacb8c23306b3533afd046a9aff374"}
    for file,digest in pins.items():
        if hashlib.sha256(file.read_bytes()).hexdigest()!=digest: raise SystemExit("approved dependency hash mismatch")
    out.mkdir(parents=True,exist_ok=False)
    s=b.decode("utf-8")
    replacements={
        '#[path="../queue.rs"]':'#[path='+json.dumps(str(BASE.parent/"queue.rs"))+']',
        '#[path="tests.rs"]':'#[path='+json.dumps(str(BASE/"tests.rs"))+']',
    }
    for a,v in replacements.items():
        assert s.count(a)==1
        s=s.replace(a,v)
    s+='\n'+(ROOT/"extension.rs").read_text()+'\n#[cfg(test)]#[path='+json.dumps(str(ROOT/"tests.rs"))+']mod compact_tests;\n'
    (out/"heap.rs").write_text(s)
    for f in ("probe.rs","alloc_probe.rs","workload.rs"):
        if (ROOT/f).is_file():(out/f).write_bytes((ROOT/f).read_bytes())
    print(out)
if __name__=="__main__":main()
