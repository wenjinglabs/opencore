#!/usr/bin/env python3
"""Real pool physical timeout vs logical quiet callback. No Cargo dependencies/network.
Stubs: named thread builder, allocator trim/census/priority, vertex payloads (sizes only)."""
from pathlib import Path as P
import hashlib, argparse, subprocess, os, tempfile
p=argparse.ArgumentParser()
p.add_argument("source",type=P);p.add_argument("patch",type=P);p.add_argument("--rustc",default=os.environ.get("RUSTC","rustc"));a=p.parse_args()
pins={
 "crates/horizon-threads/src/jobs.rs":"4c46210ac8923c5ab571d1ecc787e53f13c403b7",
 "crates/horizon-client-render/src/streaming.rs":"b94b9394fddea3939e47d2e20ad72496a24339f6",
 "crates/horizon-client-render/src/mesher.rs":"9c87aecdaed8b44b4f7e5f913294019a64f7a120",
 "crates/horizon-client-render/src/mesher/sides.rs":"42e0954715625405fcb201252fd9b0f1c1a3a147",
 "crates/horizon-client-render/src/mesher/packed.rs":"1b75e8e0b06a17e301400066a1f5c15d4117e1a2"}
def blob(raw):return hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()
def between(s,a,b):return s[s.index(a):s.index(b,s.index(a))]
with tempfile.TemporaryDirectory() as t:
 d=P(t)
 for f in pins:
    raw=(a.source/f.replace("/","__")).read_bytes()
    assert blob(raw)==pins[f],f
    (d/f).parent.mkdir(parents=True,exist_ok=True);(d/f).write_bytes(raw)
 subprocess.run(["patch","-p1","--quiet","--fuzz=0","--input",str(a.patch.resolve())],check=True,cwd=d)
 get=lambda n:(d/n).read_text()
 src="crates/horizon-client-render/src/"
 s=get(src+"mesher/sides.rs")
 sort=between(s,"#[derive(Default)]\nstruct SortScratch","/// `f32::total_cmp")
 pk=get(src+"mesher/packed.rs")
 packed=between(pk,"thread_local!","/// The compact layout of sorted solid quads")
 release=between(get(src+"mesher.rs"),"pub(crate) fn release_worker_scratch()","/// `Vertex::normal")
 glue=between(get(src+"streaming.rs"),"    fn worker_idle_current_thread(&self)","    fn all_idle(&self)")
 job=get("crates/horizon-threads/src/jobs.rs")
 job=job[:job.index("#[cfg(test)]")].replace("horizon_guest_stack::builder()","std::thread::Builder::new()")
 (d/"jobs.rs").write_text(job)
 fixture=P(__file__).with_name("idle_oracle.rs").read_text()
 for k,v in [("::SORT::",sort),("::PACKED::",packed),("::RELEASE::",release),("::HOOK::",glue)]:fixture=fixture.replace(k,v)
 (d/"main.rs").write_text(fixture)
 subprocess.run([a.rustc,"--edition=2024","-Copt-level=2",str(d/"main.rs"),"-o",str(d/"qa")],check=True)
 subprocess.run([str(d/"qa")],check=True,timeout=12)
