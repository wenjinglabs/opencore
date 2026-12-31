#!/usr/bin/env python3
"""Check the pinned dispatch control flow with a separate set oracle, no game or device."""
import argparse, hashlib, os, subprocess, tempfile
from pathlib import Path
ap=argparse.ArgumentParser(description=__doc__)
for n in ('base','candidate','section_mask','bounded'): ap.add_argument(n,type=Path)
ap.add_argument('--soft',type=Path,required=True)
ap.add_argument('--rustc',default=os.getenv('RUSTC','rustc'))
a=ap.parse_args()
def read(path,h):
    b=path.read_bytes()
    if hashlib.sha256(b).hexdigest()!=h: raise ValueError(path)
    return b.decode()
base=read(a.base,'313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48')
candidate=read(a.candidate,'29194a9bfb1d8e6cdea62f580bf149a1d7d1b8cd6065d10d308bf5e0e72e9e42')
soft=read(a.soft,'61bc73a0067a54b4584a76a9d60e0b5bffe9322862229d35998d68b665195170')
sm=read(a.section_mask,'032ac5644e93255089b0a8ad5a78b2d4340b9b78d54a2807a21c5c0a498f9c4c')
bo=read(a.bounded,'779673438578d5f4e21a0e69fa67054dee8af33cf9b2af22986d9cb487663d71')
def loop(src, name):
    start=src.index('        nearest_first(&mut candidates, room);')
    s=src[start:src.index('        self.cover_current = false;', start)]
    body_start=s.index('                let first = self.meshed.insert')
    body_end=s.index('\n                );\n',body_start)+len('\n                );\n')
    # Replace only the submission/setting/sequence side effects with observation of the key.
    # Scope proof in source review: the replaced bytes of both variants are identical.
    body=s[body_start:body_end]
    s=s[:body_start]+'                issued.push((x,sy,z));\n'+s[body_end:]
    s=s.replace('Self::region(world, x, z)','available.get(&(x,z))').replace('Some(region)','Some(_region)').replace('world.dirty_sections','dirty').replace('world\n                    .dirty_sections','dirty')
    head=f'fn {name}(mut candidates:Vec<(i64,i32,i32,SectionMask)>,room:usize,available:&BTreeSet<(i32,i32)>,dirty:&mut Dirty)->Vec<(i32,i32,i32)>{{let mut issued=vec![];\n'
    return head+s+'issued\n}\n',body
old,oldbody=loop(base,'base')
new,newbody=loop(candidate,'candidate')
sf,softbody=loop(soft,'soft')
assert oldbody==newbody==softbody
src='use std::collections::{BTreeSet,BTreeMap};\nmod masks {\n'+sm+'\n} use masks::SectionMask;\nmod rank{\n'+bo+'\n} use rank::nearest_first;\n'
src+='''#[derive(Clone)]struct Dirty(BTreeMap<(i32,i32),SectionMask>);
impl Dirty{
fn take_column(&mut self,x:i32,z:i32){self.0.remove(&(x,z));}
fn insert_column_mask(&mut self,k:(i32,i32),m:SectionMask){*self.0.entry(k).or_default() |= m;}
}
'''+old+new+sf
src+=r'''
type Key=(i32,i32,i32);
type Case=(i64,i32,i32,SectionMask);
fn left(d:&Dirty)->BTreeSet<Key>{
 d.0.iter().flat_map(|(&(x,z),m)|m.iter().map(move|sy|(x,sy as i32,z))).collect()
}
fn check(v:Vec<Case>,room:usize,a:&BTreeSet<(i32,i32)>){
 let d=Dirty(v.iter().map(|&(_,x,z,m)|((x,z),m)).collect());
 let universe=left(&d);
 let mut ordered=v.clone();ordered.sort();ordered.truncate(room);
 let all=ordered.iter().filter(|q|a.contains(&(q.1,q.2))).flat_map(|&(_,x,z,m)|
    (0..256).filter(move|&sy|m.contains(sy)).map(move|sy|(x,sy as i32,z))).collect::<Vec<_>>();
 let mut soft_n=0;for (i,q) in ordered.iter().enumerate(){
   if soft_n>=room{break} if a.contains(&(q.1,q.2)){soft_n+=q.3.len();}let _=i;
 }
 assert!(soft_n<=room.saturating_add(if room>0{255}else{0}));
 for (f,n) in [(base as fn(Vec<Case>,usize,&BTreeSet<(i32,i32)>,&mut Dirty)->Vec<Key>,all.len()),(candidate,room.min(all.len())),(soft,soft_n)]{
  let mut b=d.clone();let got=f(v.clone(),room,a,&mut b);assert_eq!(got,&all[..n]);
  let issued:BTreeSet<_>=got.into_iter().collect();assert_eq!(issued.len(),n);
  let pending=left(&b);assert!(pending.is_disjoint(&issued));
  assert_eq!(pending.union(&issued).copied().collect::<BTreeSet<_>>(),universe);
 }
}
fn rnd(seed:&mut u64)->u64{*seed^=*seed<<13;*seed^=*seed>>7;*seed^=*seed<<17;*seed}
fn main(){
 let mut n=0u64;
 for mask in 0..512u32{for room in 0..11{for avail in [false,true]{
  let m=(0..9).filter(|&i|mask&(1<<i)!=0).collect();
  let a=if avail{BTreeSet::from([(0,0)])}else{BTreeSet::new()};
  check(vec![(0,0,0,m)],room,&a);n+=1;
 }}}
 let mut seed=0x1998babad00d1234u64;
 for _ in 0..2048{
  let mut v=vec![];let mut a=BTreeSet::new();
  for x in 0..9i32{let mut m=SectionMask::EMPTY;for _ in 0..(rnd(&mut seed)%70){m.insert((rnd(&mut seed)%256) as usize);}
    if !m.is_empty(){v.push(((rnd(&mut seed)%5) as i64,x,0,m));}
    if rnd(&mut seed)%3!=0{a.insert((x,0));}
  } check(v,(rnd(&mut seed)%42) as usize,&a);n+=1;
 }
 println!("{} oracle cases: base, strict and soft dispatch match their ordered prefixes and conserve every remainder",n);
 let mut d=Dirty(BTreeMap::from([((0,0),[0,255].into_iter().collect())]));
 let a=BTreeSet::from([(0,0)]);
 for _ in 0..64{
  d.insert_column_mask((0,0),SectionMask::single(0));let mask=d.0[&(0,0)];
  assert_eq!(candidate(vec![(0,0,0,mask)],1,&a,&mut d),[(0,0,0)]);
 }
 assert_eq!(left(&d),BTreeSet::from([(0,255,0)]));
 assert_eq!(candidate(vec![(0,0,0,d.0[&(0,0)])],1,&a,&mut d),[(0,255,0)]);
 let mut d=Dirty(BTreeMap::from([((0,0),[0,255].into_iter().collect())]));
 assert_eq!(soft(vec![(0,0,0,d.0[&(0,0)])],1,&a,&mut d),[(0,0,0),(0,255,0)]);
 let mut wide=Dirty(BTreeMap::from([((0,0),SectionMask::ALL)]));
 assert_eq!(soft(vec![(0,0,0,SectionMask::ALL)],1,&a,&mut wide).len(),256);
 println!("soft cap serves both same-column keys on first pass; 256-section column exactly reaches R+255 when R=1");
 println!("64 consecutive room=1 passes re-dirtying sy=0 defer sy=255 throughout; it runs on next quiet pass");
}
'''
with tempfile.TemporaryDirectory() as tmp:
    p=Path(tmp)/'probe.rs';p.write_text(src)
    exe=Path(tmp)/'probe';subprocess.run([a.rustc,'--edition=2024','-Awarnings','-O',str(p),'-o',str(exe)],check=True)
    subprocess.run([str(exe)],check=True)
