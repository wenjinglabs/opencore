#!/usr/bin/env python3
"""Exercise exact source pressure/spare helpers against an independent state machine, no GPU."""
import hashlib,os,re,subprocess,sys,tempfile
from pathlib import Path
if len(sys.argv)!=2: raise SystemExit("usage: python3 check_spare.py CANDIDATE_ARENA_RS")
d=Path(sys.argv[1]).read_bytes();assert hashlib.sha256(d).hexdigest()=='391c8805e4f42a1148a3f208c217d144fac64e0dd562023a83c225f9b9502897'
s=d.decode()
assert s.count('spare_pressure: false,')==1 and s.count('fn set_spare_pressure')==1 and s.count('.set_spare_pressure(')==0
assert s.count('.filter_map(|p| self.keep_spare(p))')==2
def method(n):
    i=re.search(r'^    (?:pub )?fn '+n+r'\(',s,re.M).start(); k=s.index('{',i);depth=1
    while depth:
        k+=1
        if s[k]=='{': depth+=1
        if s[k]=='}': depth-=1
    return s[i:k+1]
helpers='\n'.join(method(n) for n in ['spare_bytes','wants_spare','set_spare_pressure','take_spare','keep_spare','prewarm'])
code=r"""
mod wgpu {#[derive(Clone)]pub struct Buffer(pub u64,pub u64);impl Buffer{pub fn size(&self)->u64{self.1}}
pub struct Device;}
#[derive(Clone)] struct Page{buffer:wgpu::Buffer,capacity:u64,host:bool}
#[derive(Clone)] struct Arena{spare:Option<wgpu::Buffer>, keeps_spare:bool, spare_pressure:bool,
  initial_capacity:u64,pages:Vec<Option<Page>>,id:u64}
impl Arena{fn create(&mut self,_:&wgpu::Device,n:u64,_:bool)->Option<(wgpu::Buffer,bool)>{
  // prewarm enters only with an empty arena/no spare. Simulate successful
  // non-host allocation; size is n*8 for this host-only logical fixture.
  self.id+=1;Some((wgpu::Buffer(self.id,n*8),false))}
"""
code+=helpers+'\n}\n'
code+=r"""
fn sweep(a:Arena, state:(bool,Option<u64>,u64), depth:u32, count:&mut u64){
 let (pressure,slot,counter)=state;
 assert_eq!(a.spare.as_ref().map(|x|x.0),slot);
 assert_eq!(a.spare_pressure,pressure);assert_eq!(a.spare_bytes(),if slot.is_some(){128}else{0});assert_eq!(a.id,counter);
 if depth==0{return;}
 for op in 0..9 {
  let(mut v,mut on,mut sp,mut id)=(a.clone(),pressure,slot,counter);
  let same=|r:Option<wgpu::Buffer>,expected:Option<u64>| assert_eq!(r.map(|x|x.0),expected);
  match op{
    0=>{on=true;let returned=sp.take();same(v.set_spare_pressure(true),returned);}
    1=>{on=false;same(v.set_spare_pressure(false),None);}
    2=>{let allow=v.keeps_spare&&!on&&sp.is_none()&&v.pages.iter().all(Option::is_none);
       v.prewarm(&wgpu::Device);if allow{id+=1;sp=Some(id);}}
    3|4|5=>{ // caller's logical release of geometry, matching capacity, size mismatch, host fallback
       let n=if op==4{32}else{16};let host=op==5;v.id+=1;id+=1;
       let expected=if v.keeps_spare&&!on&&sp.is_none()&&n==16&&!host{sp=Some(id);None}else{Some(id)};
       same(v.keep_spare(Page{buffer:wgpu::Buffer(id,n*8),capacity:n,host}),expected);}
    6=>{let expected=sp.take();same(v.take_spare(16),expected);}
    7=>{same(v.take_spare(32),None);}
    _=>{ // independent toggling of one live sentinel affects prewarm, never touched by pressure setter
       if v.pages.is_empty(){v.pages.push(Some(Page{buffer:wgpu::Buffer(0,32),capacity:4,host:false}));}
       else{assert_eq!(v.pages[0].as_ref().unwrap().buffer.0,0);v.pages.clear();}}
  }
  if op!=8 {assert_eq!(a.pages.len(),v.pages.len()); if !v.pages.is_empty(){assert_eq!(v.pages[0].as_ref().unwrap().buffer.0,0);} }
  *count+=1;sweep(v,(on,sp,id),depth-1,count);
 }
}
fn main(){let mut count=0;for eligible in [false,true]{let a=Arena{spare:None,keeps_spare:eligible,
  spare_pressure:false,initial_capacity:16,pages:vec![],id:0};
  sweep(a,(false,None,0),6,&mut count);}
 println!("source helper transitions checked: {count}; both arena eligibilities, pressure/recovery, sizes, host and retained IDs agree (mock buffers)");}
"""
with tempfile.TemporaryDirectory() as t:
    p=Path(t);f=p/'spare.rs';f.write_text(code);o=p/'spare'
    subprocess.run([os.environ.get('RUSTC','rustc'),'--edition=2024','-O',str(f),'-o',str(o)],check=True)
    subprocess.run([str(o)],check=True)
