#!/usr/bin/env python3
"""Review-only: malformed cached Sides parity, not proof that loading caches is safe.
Usage: python3 review_raw_ends.py sides.rs sides.patch /path/to/rustc
Only derived no-asset sources and binaries are used in a temporary directory."""
import hashlib, subprocess, sys, tempfile
from pathlib import Path
src, delta, rustc = map(Path, sys.argv[1:])
assert hashlib.sha256(src.read_bytes()).hexdigest() == '1415d250ec0fe35fee75de7bd3cae14907a9670088db3fe8710f2192d3a38d39'
def module(src):
    t=src[src.index('fn slot('):src.index('/// The bucket of a quad:')]
    t=t.replace(', serde::Serialize, serde::Deserialize','')
    return src[src.index('const BUCKETS:'):src.index('/// Whether meshes sorted from now')]+t+"""
    pub fn check(e:[u32;14],mask:u8,which:u8,g:bool,s:bool) -> super::Events {
        let x=Sides{ends:e,planes:[0.0;7],grouped:g,split:s};
        let part=[Part::All,Part::Opaque,Part::Cutout][which as usize];
        let mut t=super::Events::default();
        x.runs(|bucket| mask & (1<<bucket) != 0, part, |begin,n|{
            t.1[t.0]=(begin,n); t.0+=1;
        });
        t
    }
"""
main = """
#[derive(Clone,Copy,Debug,Default,PartialEq)]
struct Events(usize,[(u32,u32);14]);
fn check(e:[u32;14],m:u8,p:u8,g:bool,s:bool) { assert_eq!(a::check(e,m,p,g,s),b::check(e,m,p,g,s),"{e:?} {m} {p} {g} {s}"); }
fn main() {
    let mut count=0u64;
    // Enumerate ALL ways adjacent pair ends can leave and re-enter 0 or MAX.
    for bits in 0..(1u32<<14) {
      let e=std::array::from_fn(|i| if bits>>i & 1==1 {u32::MAX} else {0});
      for mask in 0..128 { for p in 0..3 {for g in [false,true] {for s in [false,true] {check(e,mask,p,g,s);count+=1;}}} }
    }
    // Further arrays of unrelated 32-bit values and deliberate return-to-start.
    let mut state=777u32;
    let mut rand=|| {state^=state<<13;state^=state>>17;state^=state<<5;state};
    for i in 0..2048 {
      let mut e=std::array::from_fn(|_| rand());
      if i&1 == 0 { e[3]=e[1];e[5]=e[3];e[7]=e[5];e[11]=e[9]; }
      for mask in 0..128 {for g in [false,true] {for s in [false,true] {check(e,mask,(i%3)as u8,g,s);count+=1;}} }
    }
    println!("ordered callbacks equal for {count} arbitrary-endpoint paired Rust probes (wrapping release); not a cache validation test");
}"""
with tempfile.TemporaryDirectory() as d:
    d=Path(d)
    patched=d/'patched.rs'
    subprocess.run(['patch','--quiet','--fuzz=0','--output',str(patched),str(src.resolve()),str(delta.resolve())],check=True)
    (d/'main.rs').write_text('#![allow(dead_code)]\nmod a{'+module(src.read_text())+'}\nmod b{'+module(patched.read_text())+'}\n'+main)
    subprocess.run([str(rustc.resolve()),'--edition=2024','-O','-C','overflow-checks=no',str(d/'main.rs'),'-o',str(d/'probe')],check=True)
    subprocess.run([str(d/'probe')],check=True)
