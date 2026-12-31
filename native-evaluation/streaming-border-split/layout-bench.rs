// SPDX-License-Identifier: Apache-2.0
//! Isolated stable metadata scan, not renderer or GPU timing. Actual
//! Session signatures and combined Certificates; same checked size layout.
include!("modules.rs");
use owner::{Key,Format,Limits,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame};
use mesh::{Palette,Signature,Stats};
use certificate::Certificate;
use std::{ffi::c_long,hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
struct BufferMeta{vao:u32,vbo:u32,n:i32}
struct Hot{signature:Signature,stats:Stats,buffer:Option<BufferMeta>}
struct Combined{cert:Certificate,stats:Stats,buffer:Option<BufferMeta>}
trait Entry{fn sig(&self)->&Signature;fn data(&self)->u64;}
fn data(stats:Stats,b:&Option<BufferMeta>)->u64{
 u64::from(stats.known_faces)+u64::from(stats.deferred_faces)+u64::from(stats.unsupported_cells)+b.as_ref().map_or(0,|v|u64::from(v.vao)+u64::from(v.vbo)+v.n as u64)
}
impl Entry for Hot{fn sig(&self)->&Signature{&self.signature}fn data(&self)->u64{data(self.stats,&self.buffer)}}
impl Entry for Combined{fn sig(&self)->&Signature{self.cert.signature()}fn data(&self)->u64{data(self.stats,&self.buffer)}}
#[inline(never)]fn sample<E:Entry>(e:&[E],live:&[Signature],n:usize)->(u64,u128,u64){
 let c=cpu();let w=Instant::now();let mut d=0u64;
 for _ in 0..n{
  let entries=black_box(e);let now=black_box(live);
  // Exact stable prune equality and per-key linear draw lookup, both use
  // precomputed current Session signatures to isolate layout cost.
  for(x,y)in entries.iter().zip(now){assert_eq!(x.sig(),y);}
  for s in now{let x=entries.iter().find(|e|e.sig()==s).unwrap();d=d.wrapping_add(x.data());}
 }
 black_box(d);(cpu()-c,w.elapsed().as_nanos(),d)
}
fn main(){
 let reg=fixtures::registry();let p=Palette::new(&reg).unwrap();
 assert_eq!(size_of::<Hot>(),336);assert_eq!(size_of::<Combined>(),592);
 println!("radius,triplet,order,sweeps,arm,cpu_ns,wall_ns,hot_bytes,cold_bytes,digest");
 let orders=[[0,1,2],[2,1,0],[1,0,2],[2,0,1],[0,2,1],[1,2,0]];
 for r in [1u8,2,3]{
  let area=(2*r as usize+1).pow(2);let f=Frame::new(Key{x:-1,z:-1},r,0).unwrap();
  let src=fixtures::inputs(&reg,None,f,r,Format::Mcc1,fixtures::shape_flat);
  let s=Session::<true>::load(&reg,f,Limits{max_owned_payloads:2*area+1,max_owned_payload_bytes:2*area*HOT_BYTES+MAX_BYTES},Format::Mcc1,&fixtures::refs(&src),[8.5,1.01,8.5]).unwrap();
  let mut live=Vec::new();let mut a=Vec::with_capacity(area);let mut b=Vec::with_capacity(area);let mut c=Vec::with_capacity(area);
  let mut cold=Vec::with_capacity(area);
  for (i,k)in fixtures::incoming_keys(None,f,r).into_iter().enumerate(){
   let sig=mesh::signature(&s,&p,k).unwrap();let stats=Stats{known_faces:i as u32,deferred_faces:(i*2)as u32,unsupported_cells:(i%3)as u32};
   let buf=||Some(BufferMeta{vao:i as u32+1,vbo:i as u32+10,n:6*(i+1)as i32});
   live.push(sig);a.push(Hot{signature:sig,stats,buffer:buf()});c.push(Hot{signature:sig,stats,buffer:buf()});
   let(cert,_)=Certificate::capture_session(&s,&p,&sig).unwrap();b.push(Combined{cert,stats,buffer:buf()});
   // Same bounded size, deliberately not read by stable hot lookup.
   // This synthetic array is only layout backing, not a fake live proof.
   cold.push([i as u64+1;32]);
  }
  black_box(&cold);let n=if r==3{2000}else{8000};
  let run=|j|match j{0=>sample(&a,&live,n),1=>sample(&b,&live,n),_=>sample(&c,&live,n)};
  for j in 0..3{let _=run(j);}
  for i in 0..12{
   let order=orders[i%6];let mut samples=[(0u64,0u128,0u64);3];
   for j in order{samples[j]=run(j);}
   assert_eq!(samples[0].2,samples[1].2);assert_eq!(samples[1].2,samples[2].2);
   let label=order.map(|j|["A","B","C"][j]).join("");
   for(j,v)in samples.into_iter().enumerate(){
    let(hot,cold)=match j{0=>(a.capacity()*size_of::<Hot>(),0),1=>(b.capacity()*size_of::<Combined>(),0),_=>(c.capacity()*size_of::<Hot>(),cold.capacity()*256)};
    println!("{r},{i},{label},{n},{},{},{},{hot},{cold},{:016x}",["base","cert","split"][j],v.0,v.1,v.2);
   }
  }
 }
}
