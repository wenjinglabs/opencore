#!/usr/bin/env python3
import argparse, hashlib, pathlib, re, subprocess, tempfile
P=argparse.ArgumentParser()
P.add_argument("source",type=pathlib.Path)
P.add_argument("--rustc",required=True)
P.add_argument("--target",default="aarch64-linux-android")
P.add_argument("--pairs",type=int,default=15)
a=P.parse_args()
here=pathlib.Path(__file__).resolve().parent
pin={
"crates/horizon-threads/src/jobs.rs":"bcf8d0b5fb6063456a525fe7588b46cd39031a251c9b6140760e0d1639c0d6a3",
"crates/horizon-client-render/src/mesher.rs":"40584d02f24abf2ef9532aecf952429577b245372beffc00775201324ba3702d",
"crates/horizon-client-render/src/mesher/sides.rs":"1415d250ec0fe35fee75de7bd3cae14907a9670088db3fe8710f2192d3a38d39",
"crates/horizon-client-render/src/mesher/packed.rs":"858a21b91878d7986aa04f0cbf8f6061e889f65fa6642e6efbc77abf098ffa19",
"crates/horizon-client-render/src/streaming.rs":"313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48",
}
def extract(s,start,end):
    return s[s.index(start):s.index(end,s.index(start))]
with tempfile.TemporaryDirectory() as t:
    d=pathlib.Path(t)
    for path,sha in pin.items():
        f=a.source/path.replace('/','__')
        raw=f.read_bytes();assert hashlib.sha256(raw).hexdigest()==sha,path
        dest=d/path;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(raw)
    subprocess.run(["patch","--batch","--fuzz=0","-p1","-i",str(here/"idle-scratch.patch")],cwd=d,check=True)
    def get(s):return (d/("crates/horizon-client-render/src/"+s)).read_text()
    m=get("mesher.rs");s=get("mesher/sides.rs");p=get("mesher/packed.rs");stream=get("streaming.rs")
    vertex=extract(m,"#[repr(C)]\n#[derive(Clone, Copy, Debug, bytemuck::Pod","/// `v.round()")
    source=extract(m,"#[repr(C)]\n#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, bytemuck::Pod","pub struct SectionMesh")
    types=(vertex+source).replace(", bytemuck::Pod, bytemuck::Zeroable","")
    opaque=re.search(r"pub const OPAQUE_LAYER:.*;",m).group(0)
    helper=extract(m,"pub(crate) fn release_worker_scratch()","\n/// `Vertex::normal`")
    override=extract(stream,"    fn worker_idle_current_thread(&self)","    fn all_idle(&self)").replace("fn worker_idle_current_thread(&self)","fn actual_streaming_override()")
    # Use complete production code of both modules, with only derives requiring
    # unavailable proc macros removed and bytemuck cast replaced by the equivalent
    # six u32 field words (LP64 little endian test targets).
    s=s[:s.index("#[cfg(test)]\nmod tests")].replace(", serde::Serialize, serde::Deserialize","")
    p=p[:p.index("#[cfg(test)]\nmod tests")].replace("bytemuck::bytes_of","super::words")
    p=p.replace("bytemuck::cast::<TerrainVertex, [u32; 6]>(*v)","super::words(v)")
    # Expose only to the enclosing standalone fixture; production privacy is unchanged.
    s=s.replace("pub(super) fn sort_sourced(","pub(crate) fn sort_sourced(")
    s+="""
pub(super) fn caps()->[usize;5] {
 SORT_SCRATCH.with_borrow(|s|[s.slots.capacity(),s.keys.capacity()*8,s.sorted.capacity()*std::mem::size_of::<[TerrainVertex;4]>(),s.tints.capacity()*4,s.sources.capacity()*std::mem::size_of::<TerrainSource>()])
}
"""
    p+="""
pub(super) fn caps()->usize { RECORDS_SCRATCH.with_borrow(|r| r.capacity()*std::mem::size_of::<Option<[u32;6]>>()) }
"""
    mesher="mod mesher { "+types+opaque+helper+"\npub mod sides {"+s+"}\npub mod packed {"+p+"}"+"""
 pub fn words(v:&TerrainVertex)->[u32;6] { [v.pos[0].to_bits(),v.pos[1].to_bits(),v.pos[2].to_bits(),u32::from(v.uv[0])|u32::from(v.uv[1])<<16,u32::from(v.layer)|u32::from(v.light)<<16,v.color] }
 pub fn scratch_caps()->[usize;6]{let [a,b,c,d,e]=sides::caps();[a,b,c,d,e,packed::caps()]}
 // Experimental retention policy: cache-based total caps, no realloc or shrink on idle.
 pub fn bounded_release(){ if sides::caps().iter().sum::<usize>()>64*1024 {sides::release_worker_scratch()} if packed::caps()>16*1024 {packed::release_worker_scratch()} }

}
"""
    # Actual jobs.rs compiled and executed unchanged after applying patch. The
    # non-scheduler platform dependencies are no-op tagging/allocator/priority
    # functions; the guest stack builder is std::thread::Builder.
    jobs=(d/"crates/horizon-threads/src/jobs.rs").read_text().split("#[cfg(test)]\nmod tests")[0]
    (d/"jobs.rs").write_text(jobs)
    shims="""
#![allow(dead_code)]
extern crate self as horizon_guest_stack;
pub fn builder()->std::thread::Builder { std::thread::Builder::new() }
fn default_workers()->usize{2}
fn behind_server(){}
fn release_free_memory(){}
const HEAP_CENSUS:bool=false;
mod heap_census {pub fn tag(_: &'static str){}}
mod jobs;
"""
    main=d/"main.rs";main.write_text(shims+mesher+override+"\n"+(here/"fixture.rs").read_text())
    cmd=[a.rustc,"--edition=2024","-Copt-level=2","-Coverflow-checks=yes",str(main)]
    subprocess.run(cmd+["-o",str(d/"fixture")],check=True)
    with (here/"cpu.csv").open("w") as out:
        subprocess.run([str(d/"fixture"),str(a.pairs)],check=True,timeout=60,stdout=out)
    subprocess.run(cmd+["--cfg","ledger","-o",str(d/"alloc")],check=True)
    with (here/"alloc.csv").open("w") as out:
        subprocess.run([str(d/"alloc"),"3"],check=True,timeout=60,stdout=out)
    subprocess.run(cmd+["--target",a.target,"--emit=obj","-Cpanic=abort","-o",str(d/"arm.o")],check=True)
    subprocess.run(["file",str(d/"arm.o")],check=True)
