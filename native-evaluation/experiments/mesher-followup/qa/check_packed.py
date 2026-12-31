#!/usr/bin/env python3
"""Exact differential QA of the pinned layout and patched helper; uses safe little-endian repr(C) field serializer."""
import argparse, hashlib, os, pathlib, subprocess, tempfile
p=argparse.ArgumentParser()
for n in ("packed","mesher","patch"):p.add_argument(n,type=pathlib.Path)
p.add_argument("--bounded",action="store_true")
p.add_argument("--patch-sha256",default="451ce3d9fcf18ade639d56edf3299977be558963a847741137f307e42f5cd98a")
p.add_argument("--prefix-only",action="store_true")
p.add_argument("--tail-batch-only",action="store_true")
p.add_argument("--tail-smoke",action="store_true")
p.add_argument("--rustc",default=os.environ.get("RUSTC","rustc"))
a=p.parse_args()
assert hashlib.sha256(a.patch.read_bytes()).hexdigest()==a.patch_sha256
def pin(path,sha):
    src=path.read_bytes()
    assert hashlib.sha256(src).hexdigest()==sha,path
    return src.decode()
raw=pin(a.packed,"858a21b91878d7986aa04f0cbf8f6061e889f65fa6642e6efbc77abf098ffa19")
mesher=pin(a.mesher,"40584d02f24abf2ef9532aecf952429577b245372beffc00775201324ba3702d")
vertex=mesher[mesher.index("#[repr(C)]\n#[derive(Clone, Copy, Debug, bytemuck::Pod"):mesher.index("/// `v.round()")]
vertex=vertex.replace(", bytemuck::Pod, bytemuck::Zeroable","")
def body(x):
    r=x[x.index("use super::TerrainVertex;"):x.index("#[cfg(test)]\nmod tests")]
    assert r.count("bytemuck::bytes_of")==2 and r.count("bytemuck::cast::<TerrainVertex, [u32; 6]>") in (1,2)
    r=r.replace("bytemuck::bytes_of","super::words").replace("bytemuck::cast::<TerrainVertex, [u32; 6]>(*v)","super::words(v)")
    if a.bounded:
        assert "static RECORDS_SCRATCH:" in r
        r+="\npub fn scratch()->usize { RECORDS_SCRATCH.with_borrow(|r| r.capacity()) }\n"
    return r
here=pathlib.Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as t:
    t=pathlib.Path(t); patched=t/'patched.rs'
    subprocess.run(["patch","--quiet","--fuzz=0","--output",str(patched),str(a.packed.resolve()),str(a.patch.resolve())],check=True)
    (t/'main.rs').write_text("#![allow(dead_code)]\n"+vertex+"\nmod baseline {"+body(raw)+"}\nmod candidate {"+body(patched.read_text())+"}\n"+(here/"packed_oracle.rs").read_text()+(here/"tail_batch.rs").read_text()+((here/"packed_alloc.rs").read_text() if a.bounded else ""))
    subprocess.run([a.rustc,"--edition=2024","-Copt-level=2","-Coverflow-checks=yes",*(["--cfg","bounded"]if a.bounded else []),str(t/'main.rs'),"-o",str(t/'qa')],check=True)
    subprocess.run([str(t/'qa'),*(["prefix"] if a.prefix_only else ["tail-batch"] if a.tail_batch_only else ["tail-smoke"] if a.tail_smoke else [])],check=True)
