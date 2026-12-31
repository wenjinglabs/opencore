#!/usr/bin/env python3
"""Compile exact historical/new FreeList impls; compare maps and a bitmap oracle."""
import hashlib, os, subprocess, sys, tempfile
from pathlib import Path
if len(sys.argv)!=3: raise SystemExit('usage: python3 check_freelist.py BASE_ARENA_RS CANDIDATE_ARENA_RS')
def part(i,expect):
    raw=Path(sys.argv[i]).read_bytes(); assert hashlib.sha256(raw).hexdigest()==expect
    s=raw.decode(); return s[s.index('/// Free vertex ranges:'):s.index('/// One vertex buffer of the arena;')]
mods=''
for name,i,d in [('b',1,'347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47'),
                 ('c',2,'559e51e8ffbe442a4a645126eeac3094e99c78fb843afcd2936e165a0fd36b98')]:
    mods+=f'mod {name}{{use std::collections::BTreeMap;'+part(i,d)+r"""
pub struct P(FreeList);
impl P {
pub fn new(n:u64)->Self{Self(FreeList::new(n))}
pub fn take(&mut self,n:u64)->Option<u64>{self.0.take(n)}
pub fn give(&mut self,s:u64,n:u64){self.0.give(s,n)}
pub fn batch(&mut self,rs:Vec<(u64,u64)>){self.0.give_all(rs)}
pub fn ranges(&self)->Vec<(u64,u64)>{self.0.0.iter().map(|(a,b)|(*a,*b)).collect()}
pub fn bytes()->usize{std::mem::size_of::<FreeList>()}
""" + ('pub fn bound(&self)->u64{self.0.1}' if name=='c' else '')+'}}\n'
main=r"""
fn oracle(bits:&[bool])->Vec<(u64,u64)>{let mut r=Vec::new(); let mut i=0;while i<bits.len(){
 if bits[i]{i+=1;continue;}let s=i;while i<bits.len()&&!bits[i]{i+=1;}r.push((s as u64,(i-s)as u64));}r}
fn validate(b:&b::P,c:&c::P){let r=b.ranges();assert_eq!(c.ranges(),r);
assert!(r.iter().all(|(_,n)|*n<=c.bound()));}
fn key(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
fn main(){
 let mut total=0;
 // On a zero-capacity page both have the historical single (0,0) sentinel.
 // take(0) may succeed on a zero range. In an actually empty map it must miss.
 for capacity in [0u64,1,2,5]{
  let(mut b,mut c)=(b::P::new(capacity),c::P::new(capacity));
  for n in [0,u64::MAX,2,capacity,0,1,0,3,u64::MAX,0]{
   assert_eq!(b.take(n),c.take(n));validate(&b,&c);total+=1;
  }
 }
 // Check every small occupancy, including all-free/all-used/no-tail.
 for n in 1..=10{
  for mask in 0u64..1<<n{
   let bits:Vec<_>=(0..n).map(|i|mask>>i&1!=0).collect();
   let(mut b,mut c)=(b::P::new(n),c::P::new(n));
   assert_eq!(b.take(n),c.take(n));
   for (s,k) in oracle(&bits){b.give(s,k);c.give(s,k);}
   validate(&b,&c);
   for req in (1..=n+2).rev(){
     let got=b.take(req); assert_eq!(got,c.take(req));validate(&b,&c);
     if let Some(s)=got{b.give(s,req);c.give(s,req);}
     validate(&b,&c); total+=1;
   }
  }
 }
 // Random first-fit/multi-release and threshold boundary traces using a third oracle.
 let mut batch_calls=[0;4];
 for seed in 1..=60u64{
  let mut r=seed;let mut occ=vec![false;257];let mut active=Vec::<(u64,u64)>::new();
  let(mut b,mut c)=(b::P::new(257),c::P::new(257));
  // Force 63/64/65 releases in random order into tiny gaps as well as coalescing.
  for k in [63usize,64,65]{
   for i in 0..257u64{assert_eq!(b.take(1),Some(i));assert_eq!(c.take(1),Some(i));}
   assert_eq!(b.take(1),c.take(1));
   let mut cells=(0..257u64).map(|i|(i,1u64)).collect::<Vec<_>>();
   for i in (1..cells.len()).rev(){let j=key(&mut r)as usize%(i+1);cells.swap(i,j);}
   let given=cells.split_off(257-k);c.batch(given.clone());b.batch(given);validate(&b,&c);
   b.batch(cells.clone());c.batch(cells);validate(&b,&c);
   assert_eq!(b.ranges(),vec![(0,257)]);batch_calls[(k-63).min(2)]+=1;total+=1;
  }
  for _ in 0..1000{
   if active.is_empty()||key(&mut r)%8<5{
    let n=[1,2,3,4,6,8,16,31,63,127,258,u64::MAX][key(&mut r)as usize%12];
    let expected=oracle(&occ).into_iter().find(|(_,k)|*k>=n).map(|(s,_)|s);
    assert_eq!(b.take(n),expected);assert_eq!(c.take(n),expected);
    if let Some(s)=expected{active.push((s,n));occ[s as usize..(s+n)as usize].fill(true);}
   }else{
    let k=1+(key(&mut r)as usize%active.len().min(72));let mut given=Vec::with_capacity(k);
    for _ in 0..k{let j=key(&mut r)as usize%active.len();let(s,n)=active.swap_remove(j);
      occ[s as usize..(s+n)as usize].fill(false); given.push((s,n));}
    b.batch(given.clone());c.batch(given);batch_calls[3]+=1;
   }
   validate(&b,&c);assert_eq!(c.ranges(),oracle(&occ));total+=1;
  }
 }
 println!("direct-source differential steps {total}, exact map and upper bound agree");
 println!("forced bulk sizes 63/64/65: {:?}; randomized batch releases: {}",&batch_calls[..3],batch_calls[3]);
 println!("host FreeList size: {} -> {} bytes; no true allocation/GPU residency measured",b::P::bytes(),c::P::bytes());
}
"""
with tempfile.TemporaryDirectory() as d:
    p=Path(d); src=p/'review.rs'; src.write_text(mods+main)
    subprocess.run([os.environ.get('RUSTC','rustc'),'--edition=2024','-O',str(src),'-o',str(p/'review')],check=True)
    subprocess.run([str(p/'review')],check=True)
