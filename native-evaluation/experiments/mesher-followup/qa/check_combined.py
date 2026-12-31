#!/usr/bin/env python3
"""Apply pristine source patches together, validate disjoint byte-identical helpers; optional idle hook.
No full checkout or link/whole engine claim."""
import argparse, pathlib, tempfile, subprocess, hashlib, shutil
p=argparse.ArgumentParser()
for n in ("sources","padding","sides","packing","idle"):p.add_argument(n,type=pathlib.Path)

a=p.parse_args()
files={
    "crates/horizon-threads/src/jobs.rs":"4c46210ac8923c5ab571d1ecc787e53f13c403b7",
    "crates/horizon-client-render/src/streaming.rs":"b94b9394fddea3939e47d2e20ad72496a24339f6",
    "crates/horizon-client-render/src/mesher.rs":"9c87aecdaed8b44b4f7e5f913294019a64f7a120",
    "crates/horizon-client-render/src/mesher/sides.rs":"42e0954715625405fcb201252fd9b0f1c1a3a147",
    "crates/horizon-client-render/src/mesher/packed.rs":"1b75e8e0b06a17e301400066a1f5c15d4117e1a2",
}
def blob(raw):return hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()
def fn(s,b):
 i=s.index(b);start=s.index("{",i);end=start+1;level=1
 while level:
    level+=int(s[end]=="{")-int(s[end]=="}");end+=1
 return s[i:end]
def apply(root,diff):
    subprocess.run(["patch","--quiet","--batch","--fuzz=0","-p1","-i",str(diff.resolve())],cwd=root,check=True)
with tempfile.TemporaryDirectory() as d:
 d=pathlib.Path(d)
 for f,expected in files.items():
    raw=(a.sources/f.replace("/","__")).read_bytes();assert blob(raw)==expected,f
    (d/f).parent.mkdir(parents=True,exist_ok=True);(d/f).write_bytes(raw)
 sidepath=d/"crates/horizon-client-render/src/mesher/sides.rs"
 mesherpath=d/"crates/horizon-client-render/src/mesher.rs"
 packpath=d/"crates/horizon-client-render/src/mesher/packed.rs"
 # Apply known untouched-source single candidate to obtain exact side byte references.
 for patch in (a.padding,a.sides,a.packing):
    apply(d,patch)
 sidebytes=sidepath.read_text();padbytes=mesherpath.read_text();packbytes=packpath.read_text()
 assert hashlib.sha256(a.sides.read_bytes()).hexdigest()=="af192f62ef63000142f69484dac0d7198a354dd372472143bbae63e6a897e037"
 # Optional idle patch conflicts in lines around record TLS / layout_into. Try strict text application.
 completed=subprocess.run(["patch","--dry-run","--quiet","--batch","--fuzz=0","-p1","-i",str(a.idle.resolve())],cwd=d,capture_output=True,text=True)
 if completed.returncode:
    print("Raw idle patch NOT directly composable", completed.stdout.strip(),completed.stderr.strip())
 else:
    apply(d,a.idle)
    names=["release_worker_scratch","fn worker_idle_current_thread"]
    side=sidepath.read_text(); pad=mesherpath.read_text(); pack=packpath.read_text()
    assert fn(side,"fn runs(")==fn(sidebytes,"fn runs(")
    assert fn(side,"pub(super) fn release_worker_scratch()").count("SORT_SCRATCH.with_borrow_mut")==1
    assert side.replace("\n"+fn(side,"pub(super) fn release_worker_scratch()")+"\n","",1)==sidebytes
    for sig in ["fn fill(&mut self, region:", "fn fill_run("]:
        assert fn(pad,sig)==fn(padbytes,sig)
    assert fn(pack,"pub fn layout_into(")==fn(packbytes,"pub fn layout_into(")
    assert fn(pack,"pub(super) fn release_worker_scratch()").count("RECORDS_SCRATCH.with_borrow_mut")==1
    assert pack.replace(fn(pack,"pub(super) fn release_worker_scratch()")+"\n\n","",1)==packbytes
    print("Strict composition succeeded; idle release only inserts independent helper, exact sides/padding/packing core bodies unchanged")
 print("Pinned source blobs and individual non-overlapping padding/sides/packing text hunks valid.")
 print("Side source after composition git blob:",blob(sidepath.read_bytes()))
 print("Packed source after composition git blob:",blob(packpath.read_bytes()))
 print("No whole engine build, host game or GPU claims.")
