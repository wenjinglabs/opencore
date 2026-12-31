// SPDX-License-Identifier: Apache-2.0
//! Stable key lookup isolation; actual Session signatures and 336B
//! metadata layout, no GL/renderer timing or fake comparison count.
include!("modules.rs");
use owner::{Key,Format,Limits,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame};
use mesh::{Palette,Signature,Stats};
use key_index::{KeyIndex,SigEntry};
use std::{ffi::c_long,hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
struct BufferMeta{vao:u32,vbo:u32,n:i32}
struct Entry{signature:Signature,stats:Stats,buffer:Option<BufferMeta>}
impl SigEntry for Entry{fn signature(&self)->&Signature{&self.signature}}
impl Entry{fn data(&self)->u64{u64::from(self.stats.known_faces)+u64::from(self.stats.deferred_faces)+self.buffer.as_ref().map_or(0,|v|u64::from(v.vao)+u64::from(v.vbo)+v.n as u64)}}
#[inline(never)]fn a(e:&[Entry],live:&[Signature],n:usize)->(u64,u128,u64){
 let c=cpu();let w=Instant::now();let mut sum=0;
 for _ in 0..n{
  let entries=black_box(e);let now=black_box(live);
  for s in now{if let Some(v)=entries.iter().find(|v|v.signature==*s){sum+=v.data();}}
 }black_box(sum);(cpu()-c,w.elapsed().as_nanos(),sum)
}
#[inline(never)]fn b(idx:&mut KeyIndex,f:Frame,r:i32,window:u64,e:&[Entry],live:&[Signature],n:usize)->(u64,u128,u64){
 let c=cpu();let w=Instant::now();let mut sum=0;
 for _ in 0..n{
  let entries=black_box(e);let now=black_box(live);
  // Include actual stable per-frame binding/shape check as renderer does.
  idx.bind(f,r,window,entries).unwrap();
  for s in now{if let Some(i)=idx.lookup(f,r,s,entries).unwrap(){sum+=entries[i].data();}}
 }black_box(sum);(cpu()-c,w.elapsed().as_nanos(),sum)
}
fn main(){
 let reg=fixtures::registry();let p=Palette::new(&reg).unwrap();assert_eq!(size_of::<Entry>(),336);
 println!("radius,entries,pair,order,sweeps,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,a_signature_compares,b_signature_compares,metadata_bytes,index_bytes,digest");
 for(r,low)in [(1u8,false),(2,false),(3,false),(2,true),(3,true)]{
  let area=(2*r as usize+1).pow(2);let cap=if low{2}else{area};let f=Frame::new(Key{x:-1,z:-1},r,0).unwrap();
  let src=fixtures::inputs(&reg,None,f,r,Format::Mcc1,fixtures::shape_flat);
  let s=Session::<true>::load(&reg,f,Limits{max_owned_payloads:2*area+1,max_owned_payload_bytes:2*area*HOT_BYTES+MAX_BYTES},Format::Mcc1,&fixtures::refs(&src),[8.5,1.01,8.5]).unwrap();
  let window=s.view(f.center()).unwrap().stamp.window;
  let mut entries=Vec::with_capacity(cap);let mut live=Vec::new();let mut idx=KeyIndex::new();
  idx.bind(f,i32::from(r),window,&entries).unwrap();
  for(i,k)in fixtures::incoming_keys(None,f,r).into_iter().enumerate(){
   let sig=mesh::signature(&s,&p,k).unwrap();live.push(sig);
   if i<cap{
    idx.insert(f,i32::from(r),&sig,entries.len()).unwrap();
    entries.push(Entry{signature:sig,stats:Stats{known_faces:i as u32,deferred_faces:i as u32*2,unsupported_cells:0},
      buffer:Some(BufferMeta{vao:i as u32+1,vbo:i as u32+10,n:6*(i+1)as i32})});
   }
  }
  let ca:usize=live.iter().map(|s|entries.iter().position(|v|v.signature==*s).map_or(entries.len(),|i|i+1)).sum();
  let cb=entries.len();for s in &live{assert_eq!(idx.lookup(f,i32::from(r),s,&entries).unwrap(),entries.iter().position(|v|v.signature==*s));}
  let n=if area==49{5000}else{10_000};
  let _=a(&entries,&live,n);let _=b(&mut idx,f,i32::from(r),window,&entries,&live,n);
  for i in 0..18{
   let(x,y,o)=if i%2==0{(a(&entries,&live,n),b(&mut idx,f,i32::from(r),window,&entries,&live,n),"AB")}else{let y=b(&mut idx,f,i32::from(r),window,&entries,&live,n);(a(&entries,&live,n),y,"BA")};
   assert_eq!(x.2,y.2);
   println!("{r},{cap},{i},{o},{n},{},{},{},{},{},{},{},{},{:016x}",x.0,y.0,x.1,y.1,ca*n,cb*n,entries.capacity()*size_of::<Entry>(),idx.bytes(),x.2);
  }
 }
}
