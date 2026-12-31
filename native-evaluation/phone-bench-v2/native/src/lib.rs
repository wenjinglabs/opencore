// SPDX-License-Identifier: Apache-2.0
use std::{ffi::{c_char,CString},fmt::Write as _,hint::black_box,os::raw::c_long};
type Fall<T> = Result<T,&'static str>;
#[repr(C)] struct Ts{sec:c_long,nsec:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn clock()->Fall<u64>{let mut t=Ts{sec:0,nsec:0};
 if unsafe{clock_gettime(3,&mut t)}!=0||t.sec<0||!(0..1_000_000_000).contains(&t.nsec){return Err("thread_cpu_clock_unavailable")}
 (t.sec as u64).checked_mul(1_000_000_000).and_then(|x|x.checked_add(t.nsec as u64)).ok_or("clock_overflow")}
fn elapsed(start:u64)->Fall<u64>{clock()?.checked_sub(start).filter(|&n|n>0).ok_or("nonpositive_thread_cpu_duration")}
mod top_a{include!("bounded_a.inc.rs");}
mod top_b{include!("bounded_b.inc.rs");}
mod top_c{include!("adaptive.rs");}
const START:u64=0x8ca3f84de127b965;
fn mix(h:u64,v:u64)->u64{h.rotate_left(11).wrapping_mul(0x9e3779b185ebca87)^v}
fn step(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
fn shuffle<T>(v:&mut[T],seed:u64){let mut rng=seed; for i in(1..v.len()).rev(){let j=(step(&mut rng)%(i as u64+1))as usize;v.swap(i,j)}}
type Key=(i64,i32,i32,u32);
type WideKey=(i64,i32,i32,[u64;4]);
trait KeyHash:Ord+Copy {fn digest(self,h:u64)->u64;}
impl KeyHash for Key {fn digest(self,h:u64)->u64{[self.0 as u64,self.1 as u64,self.2 as u64,self.3 as u64].into_iter().fold(h,mix)}}
impl KeyHash for WideKey {fn digest(self,h:u64)->u64{let h=[self.0 as u64,self.1 as u64,self.2 as u64].into_iter().fold(h,mix);self.3.into_iter().fold(h,mix)}}
#[derive(Copy,Clone)] enum Pattern{Shuffle,Descending,Ascending,LateBreak,Runs,EarlyBreak}
fn keys(n:usize,seed:u64,pattern:Pattern)->Vec<Key>{
 let mut v:Vec<_>=(0..n as i32).map(|i|{let(x,z)=(i%128-64,i/128-64);(i64::from(x*x+z*z),x,z,1u32<<((i as u32)%24))}).collect();
 arrange(&mut v,seed,pattern);v
}
fn arrange<T:Ord+Copy>(v:&mut[T],seed:u64,pattern:Pattern){
 match pattern{
   Pattern::Shuffle=>shuffle(v,seed),
   Pattern::Descending=>v.sort_unstable_by(|a,b|b.cmp(a)),
   Pattern::Ascending=>v.sort_unstable(),
   Pattern::LateBreak=>{v.sort_unstable_by(|a,b|b.cmp(a));let i=v.len()*3/4;shuffle(&mut v[i..],seed^0xa55a)},
   Pattern::Runs=>{shuffle(v,seed);for block in v.chunks_mut(256){block.sort_unstable_by(|a,b|b.cmp(a))}},
   Pattern::EarlyBreak=>{v.sort_unstable_by(|a,b|b.cmp(a));if v.len()>2{v.swap(1,2)}}
 }
}
fn wide_keys(n:usize,seed:u64,pattern:Pattern)->Vec<WideKey>{
 let mut v:Vec<_>=(0..n as i32).map(|i|{let(x,z)=(i%128-64,i/128-64);let mut m=[0;4];m[(i as usize/64)%4]=1u64<<(i as u32%64);(i64::from(x*x+z*z),x,z,m)}).collect();
 arrange(&mut v,seed,pattern);v
}
// Preserve the old paths exactly. C consumes its scratch and returns it for reuse.
#[inline] fn select<const V:u8,T:Ord+Copy>(data:&[T],mut scratch:Vec<T>,room:usize)->Vec<T>{
 if V==2{let mut c=top_c::Adaptive::with_scratch(room,scratch);for &k in black_box(data){c.push(k)}return c.finish()}
 scratch.clear();let mut cutoff=None;
 for &k in black_box(data){if V==1{top_b::push_nearest(&mut scratch,room,&mut cutoff,k)}else{scratch.push(k)}}
 if V==1{top_b::nearest_first(&mut scratch,room)}else{top_a::nearest_first(&mut scratch,room)}scratch
}
struct Measured {ns:u64,digest:u64,cap:usize}
fn measure<const V:u8,T:KeyHash>(data:&[T],expected:&[T],room:usize,reps:usize)->Fall<Measured>{
 let mut scratch=Vec::new();
 let start=clock()?;
 for _ in 0..reps{scratch=select::<V,T>(data,scratch,room);black_box(scratch.as_slice());}
 let ns=elapsed(start)?;
 if scratch!=expected{return Err("topk_exact_output_mismatch")}
 let digest=scratch.iter().copied().fold(START,|h,k|k.digest(h));
 Ok(Measured{ns,digest,cap:scratch.capacity()*size_of::<T>()})
}
fn verify_vec<T:Ord+Copy>(v:&[T],room:usize)->Fall<()>{
 let mut w=v.to_vec();w.sort_unstable();w.truncate(room);
 let a=select::<0,T>(v,Vec::new(),room);let b=select::<1,T>(v,Vec::new(),room);let c=select::<2,T>(v,Vec::new(),room);
 if a!=w||b!=w||c!=w{return Err("independent_full_sort_oracle_mismatch")}
 // Passed scratch need not be empty, and previous larger capacity is intentionally reused.
 let mut carry=Vec::with_capacity(1024);carry.extend_from_slice(v);
 let old=carry.capacity();let c=select::<2,T>(v,carry,room);
 if c!=w||c.capacity()<old{return Err("scratch_reuse_oracle_mismatch")}
 Ok(())
}
fn precheck()->Fall<()>{
 let patterns=[Pattern::Shuffle,Pattern::Ascending,Pattern::Descending,Pattern::EarlyBreak,Pattern::LateBreak,Pattern::Runs];
 for n in [0,1,2,7,31,32,33,63,64,65,127,256,1024]{
  for pattern in patterns{let mut v=keys(n,3401,pattern);if n>0{v.extend_from_within(..n/2)}
   for room in [0,1,3,16,31,33,64,n,n+1,usize::MAX]{verify_vec(&v,room)?}
  }
 }
 for n in 0..=7{let cases=3usize.pow(n);for mut code in 0..cases{let mut data=Vec::new();for _ in 0..n{data.push(code%3);code/=3;}for room in [0,1,2,3,5,7,usize::MAX]{verify_vec(&data,room)?;}}}
 Ok(())
}
const ORDERS:[([u8;3],&str);6]=[([0,1,2],"ABC"),([0,2,1],"ACB"),([1,0,2],"BAC"),([1,2,0],"BCA"),([2,0,1],"CAB"),([2,1,0],"CBA")];
fn one_case<T:KeyHash>(out:&mut String,id:&str,data:&[T],room:usize,reps:usize,pairs:usize)->Fall<()> {
 let mut expected=data.to_vec();expected.sort_unstable();expected.truncate(room);
 let a=||measure::<0,T>(data,&expected,room,reps);let b=||measure::<1,T>(data,&expected,room,reps);let c=||measure::<2,T>(data,&expected,room,reps);
 // Warm up all implementations with same workload. No recorded times until all checks pass.
 let wa=a()?;let wb=b()?;let wc=c()?;let digest=wa.digest;
 if wb.digest!=digest||wc.digest!=digest{return Err("warmup_parity")}
 let caps=[wa.cap,wb.cap,wc.cap]; let mut max_caps=caps;
 write!(out,r#"{{"id":"{id}","oracle_ok":true,"output_digest_hex":"{digest:016x}","input_size":{},"operations":{reps},"room":{room},"key_size_bytes":{},"samples":["#,data.len(),size_of::<T>()).unwrap();
 for i in 0..pairs{let (order,label)=ORDERS[i%6];let mut vals=[0u64;3];
  for variant in order {let m=match variant{0=>a()?,1=>b()?,2=>c()?,_=>unreachable!()};
   if m.digest!=digest{return Err("repeat_parity")}
   vals[variant as usize]=m.ns;max_caps[variant as usize]=max_caps[variant as usize].max(m.cap);
  }
  if i>0{out.push(',')}
  write!(out,r#"{{"order":"{label}","a_ns":{},"b_ns":{},"c_ns":{}}}"#,vals[0],vals[1],vals[2]).unwrap();
 }
 write!(out,r#"],"a_scratch_capacity_bytes":{},"b_scratch_capacity_bytes":{},"c_scratch_capacity_bytes":{}}}"#,max_caps[0],max_caps[1],max_caps[2]).unwrap(); Ok(())
}
pub fn run(profile:i32)->Fall<String>{run_configured(profile,511,1)}
pub fn run_configured(profile:i32,case_mask:i32,multiplier:i32)->Fall<String>{
 let(label,pairs,scale)=match profile{0=>("quick",6,1usize),1=>("full",12,2usize),_=>return Err("invalid_profile")};
 if !(1..=511).contains(&case_mask){return Err("invalid_case_mask")}
 if !(1..=4).contains(&multiplier){return Err("invalid_operation_multiplier")}
 let scale=scale*multiplier as usize;
 precheck()?;
 let mut out=format!(r#"{{"schema_version":2,"status":"ok","profile":"{label}","clock":"thread_cpu_ns","upstream":"97dd36553a67cbd7af3038603464f7725b9efaa0","old_candidate":"740940f2d591f8ebcc797710720d3df1b396a8a3","adaptive_candidate":"monotone-ring-reentry-v2","case_mask":{case_mask},"operation_multiplier":{multiplier},"results":["#);
 let cases=[("topk_shuffled",Pattern::Shuffle,8192,64),("topk_descending",Pattern::Descending,8192,64),("topk_ascending",Pattern::Ascending,8192,64),("topk_late_break",Pattern::LateBreak,8192,64),("topk_runs",Pattern::Runs,8192,64),("topk_early_break",Pattern::EarlyBreak,8192,64),("topk_small_random",Pattern::Shuffle,256,32)];
 let mut emitted=false;
 for(idx,(id,p,n,k))in cases.into_iter().enumerate(){if case_mask & (1<<idx)==0{continue} if emitted{out.push(',')} emitted=true;let data=keys(n,0x346a_91c3,p);one_case(&mut out,id,&data,k,12*scale,pairs)?;}
 for(idx,(id,p))in[("topk_wide_shuffled",Pattern::Shuffle),("topk_wide_descending",Pattern::Descending)].into_iter().enumerate(){if case_mask & (1<<(idx+7))==0{continue} if emitted{out.push(',')} emitted=true;one_case(&mut out,id,&wide_keys(8192,0x346a_91c3,p),64,12*scale,pairs)?;}
 out.push_str("]}");Ok(out)
}
pub fn error_json(e:&str)->String{format!(r#"{{"schema_version":2,"status":"error","error":"{e}"}}"#)}
#[unsafe(no_mangle)] pub extern "C" fn opencore_bench_run(profile:i32)->*mut c_char{opencore_bench_run_configured(profile,511,1)}
#[unsafe(no_mangle)] pub extern "C" fn opencore_bench_run_configured(profile:i32,case_mask:i32,multiplier:i32)->*mut c_char{CString::new(run_configured(profile,case_mask,multiplier).unwrap_or_else(error_json)).map_or(std::ptr::null_mut(),CString::into_raw)}
/// # Safety
/// Pass null or exactly the still-owned pointer returned by opencore_bench_run, once.
#[unsafe(no_mangle)] pub unsafe extern "C" fn opencore_bench_free(p:*mut c_char){if !p.is_null(){drop(unsafe{CString::from_raw(p)})}}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn oracle(){precheck().unwrap();}
 #[test] fn invalid_profile(){assert_eq!(run(-1),Err("invalid_profile"));assert_eq!(run(2),Err("invalid_profile"));}
 #[test] fn config_validation(){for mask in [-1,0,512,i32::MAX]{assert_eq!(run_configured(0,mask,1),Err("invalid_case_mask"))}for m in [-1,0,5,i32::MAX]{assert_eq!(run_configured(0,511,m),Err("invalid_operation_multiplier"))}let s=run_configured(0,64,2).unwrap();assert!(s.contains("\"case_mask\":64"));assert!(s.contains("\"operation_multiplier\":2"));assert!(s.contains("topk_small_random"));assert!(!s.contains("topk_shuffled"));}
 #[test] fn v01_fixtures(){let mut x=keys(8192,0x346a_91c3,Pattern::Shuffle);x.sort_unstable();x.truncate(64);assert_eq!(x.iter().copied().fold(START,|h,k|k.digest(h)),0xa2ffcd4ec121e015);}
}
