#!/usr/bin/env python3
"""Generate and run a standalone exact callback oracle; no network or Cargo dependencies."""
import argparse, hashlib, os, pathlib, subprocess, tempfile
p = argparse.ArgumentParser()
p.add_argument("source", type=pathlib.Path)
p.add_argument("patch", type=pathlib.Path)
p.add_argument("--rustc",default=os.environ.get("RUSTC","rustc"))
a = p.parse_args()
assert hashlib.sha256(a.patch.read_bytes()).hexdigest()=="af192f62ef63000142f69484dac0d7198a354dd372472143bbae63e6a897e037"
assert hashlib.sha256(a.source.read_bytes()).hexdigest()=="1415d250ec0fe35fee75de7bd3cae14907a9670088db3fe8710f2192d3a38d39"
checks=pathlib.Path(__file__).with_name("sides_oracle.rs").read_text()
def fragment(source):
    # Include actual table, METHODS AND arms, no dummy see/visible_from.
    pos=lambda a,b:source[source.index(a):source.index(b)]
    defs=pos("const BUCKETS:", "/// Whether meshes sorted from now on")
    struct=pos("fn slot(", "/// The bucket of a quad:").replace(", serde::Serialize, serde::Deserialize","")
    bridge="""
pub fn run(e:[u32;14], g:bool,s:bool,p:u8,planes:[f32;7],eye:[f32;3],lo:f32,kind:Option<u8>) -> super::Runs {
 let mesh=Sides{ends:e,grouped:g,split:s,planes};
 let part=[Part::All,Part::Opaque,Part::Cutout][p as usize];
 let mut out=super::Runs::new();
 let f=|first,count| out.add(first,count);
 match kind {
   Some(128) => mesh.every(part,f),
   Some(129) => mesh.visible(eye,f),
   Some(mask) => mesh.runs(|b| mask&(1<<b)!=0,part,f),
   None => mesh.visible_from(eye,lo,part,f),
 };
 out
}
pub fn malformed(e:[u32;14],g:bool,s:bool,p:u8,mask:u8)->Vec<(u32,u32)> {
 let mesh=Sides{ends:e,grouped:g,split:s,planes:[0.0;7]};
 let mut out=Vec::new();
 mesh.runs(|b| mask&(1<<b)!=0,[Part::All,Part::Opaque,Part::Cutout][usize::from(p)],|a,b|out.push((a,b)));
 out
}
"""
    return defs+struct+bridge
with tempfile.TemporaryDirectory() as d:
    d=pathlib.Path(d)
    patched=d/'patched.rs'
    subprocess.run(["patch","--quiet","--fuzz=0","--output",str(patched),str(a.source.resolve()),str(a.patch.resolve())],check=True)
    def module(name,txt):return "mod "+name+" {\n"+fragment(txt)+"\n}\n"
    (d/'main.rs').write_text("#![allow(dead_code)]\n"+module("baseline",a.source.read_text())+module("candidate",patched.read_text())+checks)
    subprocess.run([a.rustc,"--edition=2024","-Copt-level=2","-Coverflow-checks=yes",str(d/'main.rs'),"-o",str(d/'verify')],check=True)
    subprocess.run([str(d/'verify')],check=True)
    subprocess.run([a.rustc,"--edition=2024","-Copt-level=2","-Coverflow-checks=no",str(d/'main.rs'),"-o",str(d/'release')],check=True)
    subprocess.run([str(d/'release'),"malformed"],check=True)
