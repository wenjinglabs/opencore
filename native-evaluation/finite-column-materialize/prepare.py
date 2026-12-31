#!/usr/bin/env python3
"""Isolated exact selected original .25 A or mechanically factored C."""
from pathlib import Path
import sys,hashlib,subprocess,shutil
h=Path(__file__).resolve().parent;old=h.parent/'finite-materialize-direct'
out=Path(sys.argv[1]).resolve();mode=sys.argv[2]if len(sys.argv)>2 else'core';arm=sys.argv[3]if len(sys.argv)>3 else'A'
assert mode in ('core','finite')and arm in('A','C')
def ck(p,w):assert hashlib.sha256(p.read_bytes()).hexdigest()==w,('pin',p.name)
m=old/'results/SHA256SUMS';ck(m,'5fe3e0f7aa13a9aaffdf39ac6edd1a9dcb8b62beade35fffe50c75cd531c0894')
for line in m.read_text().splitlines():
 v,p=line.split(maxsplit=1);ck(old/p,v)
subprocess.run([sys.executable,str(old/'prepare.py'),str(out),mode,'A'],check=True)
p=out/'original.rs';ck(p,'5aa9038b12923d25c268cc1a807bce4ee6bbc3727b5efd98b3f71c6c72ad6fd3')
ck(out/'generator_hash.rs','f2aed59fbca42a512b2d8ed305a694bc9b8fade84433dbcd255ff1b7461a32e5')
s=p.read_text();a=s.index('pub(crate) fn terrain_material(');b=s.index('#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct MoveToken',a);raw=s[a:b]
# Extract the original literal rule once. Only shift the independent x/z
# calculation into the immutable 4-byte column; keep coefficient, branch
# and output law text. No alternate semantic generator; scalar callers
# call the same column + material rule. Original fingerprint remains fixed.
body=raw.split('->u8{\n',1)[1].rsplit('}\n',1)[0]
start=body.index('        let id=');prefix=body[:start];rule=body[start:]
assert prefix.count('let ly=y.rem_euclid(32);')==1 and rule.count('id as u8')==1
prefix=prefix.replace('let ly=y.rem_euclid(32);','')
factored='''#[derive(Clone,Copy)]pub(crate) struct TerrainColumn{bx:u8,bz:u8,height:u8,corridor:bool}
const _:()=assert!(core::mem::size_of::<TerrainColumn>()==4);
#[inline]pub(crate) fn terrain_column(seed:u32,x:i32,z:i32)->TerrainColumn{
'''+prefix+'''        TerrainColumn{bx:bx as u8,bz:bz as u8,height:height as u8,corridor}
}
impl TerrainColumn{
 #[inline]pub(crate) fn material(self,ly:i32)->u8{
        let bx=i32::from(self.bx);let bz=i32::from(self.bz);let height=i32::from(self.height);let corridor=self.corridor;
'''+rule+''' }
}
pub(crate) fn terrain_material(seed:u32,x:i32,y:i32,z:i32)->u8{
 terrain_column(seed,x,z).material(y.rem_euclid(32))
}
'''
if arm=='C':
 p.write_text(s[:a]+factored+s[b:])
 p=out/'generator.rs';s=p.read_text();a=s.index('pub fn materialized(');b=s.index('pub const MAX_SAVE_WIRE:',a)
 text=(h/'column-materialized.rs').read_text()
 if mode=='core':
  anchor='pub fn materialized(d:&delta::Delta,k:Key,ids:&[u16;8],out:&mut[u16;HOT_CELLS])->Result<(),delta::Error>{'
  assert text.count(anchor)==1;text=text.replace(anchor,anchor+'\n #[cfg(material_profile)]let _trace=crate::material_probe::enter(d,k);')
 p.write_text(s[:a]+text+'\n'+s[b:])
if mode=='core':
 (out/'literal_terrain.rs').write_text(raw)
 shutil.copyfile(h/'verify_columns.rs',out/'verify_columns.rs')
 p=out/'material_main.rs';p.write_text(p.read_text()+'\n#[cfg(test)]mod verify_columns;\n')
if mode=='core':
 shutil.copyfile(h/'controls.rs',out/'controls.rs')
 s=(out/'material_main.rs').read_text();anchor='fn main(){material_probe::run();}'
 assert s.count(anchor)==1
 (out/'control_main.rs').write_text(s.replace(anchor,'mod controls;fn main(){controls::run();}'))
