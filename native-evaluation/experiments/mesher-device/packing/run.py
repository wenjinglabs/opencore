#!/usr/bin/env python3
"""Reproduce a pinned, extracted packed-mesher layout experiment. No game, assets or network required with --source-dir."""
import argparse, hashlib, os, shutil, subprocess as s, tempfile
from pathlib import Path
P=argparse.ArgumentParser()
P.add_argument('--source-dir',type=Path,required=True,help='verified packed.rs, mesher.rs, LICENSE and THIRD_PARTY_NOTICES.md from the pinned revision')
P.add_argument('--rustc',default='rustc')
P.add_argument('--emit-arm',action='store_true')
P.add_argument('--samples',type=int,default=7)
P.add_argument('--alloc-only',action='store_true')
P.add_argument('--previous-patch',type=Path)
P.add_argument('--cases',default='',help='comma-separated timing cases (default all)')
P.add_argument('--count-packs',action='store_true',help='separate count-only experiment')
a=P.parse_args()
here=Path(__file__).resolve().parent
hashes={'packed.rs':'858a21b91878d7986aa04f0cbf8f6061e889f65fa6642e6efbc77abf098ffa19','mesher.rs':'40584d02f24abf2ef9532aecf952429577b245372beffc00775201324ba3702d','LICENSE':'b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df','THIRD_PARTY_NOTICES.md':'7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a'}
for f,h in hashes.items():
    if hashlib.sha256((a.source_dir/f).read_bytes()).hexdigest()!=h: raise ValueError('pinned source mismatch: '+f)
with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    pack=a.source_dir/'packed.rs'
    sub=root/'crates/horizon-client-render/src/mesher'; sub.mkdir(parents=True)
    shutil.copy(pack,sub/'packed.rs')
    s.run(['git','apply',str(here/'compact-staging.patch')],cwd=root,check=True)
    mesh=(a.source_dir/'mesher.rs').read_text(); i=mesh.index('pub struct TerrainVertex {'); end=mesh.index('\n}',i)+2
    vertex='#[repr(C)] #[derive(Clone,Copy,Debug)]\n'+mesh[i:end]
    # The only bytemuck operations in this pinned source are straight POD byte comparisons
    # and exact (24-byte) bitcasts TerrainVertex <-> [u32;6]. Keep those native bytes.
    byteshims="""mod pod {
    use super::TerrainVertex;
    const _:()=assert!(std::mem::size_of::<TerrainVertex>()==24);
    pub fn bytes_of(v:&TerrainVertex)->&[u8;24] { unsafe { &*(v as *const TerrainVertex).cast() } }
    pub trait BitCopy<T> { fn bitcopy(self)->T; }
    impl BitCopy<[u32;6]> for TerrainVertex { fn bitcopy(self)->[u32;6] {unsafe {std::mem::transmute(self)}} }
    impl BitCopy<TerrainVertex> for [u32;6] { fn bitcopy(self)->TerrainVertex {unsafe {std::mem::transmute(self)}} }
    pub fn cast<T:BitCopy<U>,U>(v:T)->U {v.bitcopy()}
    }"""
    header='#![allow(dead_code)]\n'+vertex+'\n'+byteshims
    def module(name, txt, extra):
        # Preserve source line structure; module docs before inserted imports.
        txt=txt.replace('use super::TerrainVertex;', 'use super::{pod as bytemuck, TerrainVertex};',1)
        return '\nmod '+name+' {\n'+txt+'\n'+extra+'\n}\n'
    old_txt=pack.read_text()
    old_scratch='Option<[u32;6]>'
    if a.previous_patch:
        if hashlib.sha256(a.previous_patch.read_bytes()).hexdigest() != '451ce3d9fcf18ade639d56edf3299977be558963a847741137f307e42f5cd98a': raise ValueError('wrong previous patch')
        prev=root/'previous'
        prev_sub=prev/'crates/horizon-client-render/src/mesher'
        prev_sub.mkdir(parents=True)
        shutil.copy(pack,prev_sub/'packed.rs')
        s.run(['git','apply',str(a.previous_patch.resolve())],cwd=prev,check=True)
        old_txt=(prev_sub/'packed.rs').read_text()
        old_scratch='[u32;6]'
    orig=module('original',old_txt,'pub fn scratch()->usize { RECORDS_SCRATCH.with(|r|r.borrow().capacity()*std::mem::size_of::<'+old_scratch+'>()) }')
    cand=module('candidate',(sub/'packed.rs').read_text(),'pub fn scratch()->usize { RECORDS_SCRATCH.with(|r|r.borrow().capacity()*std::mem::size_of::<[u32;6]>()) }')
    if a.count_packs:
        def instrument(txt):
            marker='pub fn pack_quad(quad: &[TerrainVertex; 4], tint: u32) -> Option<[u32; 6]> {'
            assert txt.count(marker)==1
            return txt.replace(marker, '''thread_local! {static CALLS:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}
pub fn calls()->usize {CALLS.with(|c|c.get())}
'''+marker+'\n    CALLS.with(|c|c.set(c.get()+1));')
        orig,cand=instrument(orig),instrument(cand)
    src=root/'eval.rs'; src.write_text(header+orig+cand+(here/'fixture.rs').read_text())
    cmd=[a.rustc,'--edition=2024','-C','opt-level=3',str(src)]
    if a.count_packs:
        s.run(cmd+['--cfg','count_packs','-o',str(root/'count')],check=True)
        s.run([str(root/'count')],check=True)
        raise SystemExit(0)
    if not a.alloc_only:
        s.run(cmd+['--test','-o',str(root/'test')],check=True); s.run([str(root/'test')],check=True)
        if a.emit_arm:
            s.run(cmd+['--target','aarch64-linux-android','--emit=metadata,obj','--out-dir',str(root)],check=True)
            print(s.check_output(['file',str(root/'eval.o')],text=True).strip(),flush=True)
        s.run(cmd+['-o',str(root/'eval')],check=True)
        s.run([str(root/'eval'),str(a.samples)],env={**os.environ,'PACKING_CASES':a.cases},check=True)
    s.run(cmd+['--cfg','data_alloc','-o',str(root/'alloc')],check=True)
    s.run([str(root/'alloc')],check=True)
