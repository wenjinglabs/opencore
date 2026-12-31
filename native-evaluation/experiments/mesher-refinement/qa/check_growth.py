#!/usr/bin/env python3
"""Independent allocation-churn probe of pinned packed.rs baseline and a candidate.
No real OOM, no GPU/assets. Read-only source inputs, temp program.
Usage: python3 check_growth.py packed.rs mesher.rs candidate.patch /path/to/rustc"""
import hashlib, subprocess, sys, tempfile
from pathlib import Path
orig, mesher, patch, rustc=(Path(p).resolve() for p in sys.argv[1:])
assert hashlib.sha256(orig.read_bytes()).hexdigest()=='858a21b91878d7986aa04f0cbf8f6061e889f65fa6642e6efbc77abf098ffa19'
assert hashlib.sha256(mesher.read_bytes()).hexdigest()=='40584d02f24abf2ef9532aecf952429577b245372beffc00775201324ba3702d'
ms=mesher.read_text()
vert=ms[ms.index('#[repr(C)]\n#[derive(Clone, Copy, Debug, bytemuck::Pod'):ms.index('/// `v.round().clamp')].replace(', bytemuck::Pod, bytemuck::Zeroable','')
def mk(name,source):
    txt=source[source.index('use super::TerrainVertex;'):source.index('#[cfg(test)]\nmod tests')]
    txt=txt.replace('bytemuck::bytes_of','super::words').replace('bytemuck::cast::<TerrainVertex, [u32; 6]>(*v)','super::words(v)')
    typ='Option<[u32; 6]>' if 'RefCell<Vec<Option<[u32; 6]>>>' in source else '[u32; 6]'
    return f"mod {name}{{\n{txt}\n pub fn cap_bytes()->usize{{RECORDS_SCRATCH.with(|r|r.borrow().capacity()*std::mem::size_of::<{typ}>())}}\n}}"
with tempfile.TemporaryDirectory() as d:
    d=Path(d); patched=d/'patched.rs'
    subprocess.run(['patch','--quiet','--fuzz=0','--output',str(patched),str(orig),str(patch)],check=True)
    source='#![allow(dead_code)]\n'+vert+mk('baseline',orig.read_text())+mk('candidate',patched.read_text())+Path(__file__).with_name('growth.rs').read_text()
    (d/'prog.rs').write_text(source)
    subprocess.run([str(rustc),'--edition=2024','-O','-C','overflow-checks=yes',str(d/'prog.rs'),'-o',str(d/'test')],check=True)
    subprocess.run([str(d/'test')],check=True)
