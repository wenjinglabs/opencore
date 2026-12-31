// SPDX-License-Identifier: Apache-2.0
use std::{ffi::{c_char, CString}, fmt::Write as _, hint::black_box, os::raw::c_long};
type Fall<T> = Result<T,&'static str>;

#[repr(C)]
struct Ts { sec: c_long, nsec: c_long }
unsafe extern "C" { fn clock_gettime(id:i32,t:*mut Ts) -> i32; }
// Linux and Android LP64 only. Do not silently substitute elapsed/wall time.
fn clock()->Fall<u64>{
    let mut t=Ts{sec:0,nsec:0};
    if unsafe {clock_gettime(3,&mut t)}!=0 || t.sec<0 || !(0..1_000_000_000).contains(&t.nsec) {return Err("thread_cpu_clock_unavailable");}
    (t.sec as u64).checked_mul(1_000_000_000).and_then(|v|v.checked_add(t.nsec as u64)).ok_or("clock_overflow")
}
fn elapsed(start:u64)->Fall<u64>{clock()?.checked_sub(start).filter(|&n|n>0).ok_or("nonpositive_thread_cpu_duration")}

trait Ranges:Sized {
    fn init(n:u64)->Self;
    fn reserve(&mut self,n:u64)->Option<u64>;
    fn release(&mut self,a:u64,n:u64);
    fn release_all(&mut self,v:Vec<(u64,u64)>);
}
macro_rules! arena_variant { ($m:ident,$file:literal) => {mod $m {
    use std::collections::BTreeMap;
    include!($file);
    pub(super) struct Arena(FreeList);
    impl super::Ranges for Arena{
        fn init(n:u64)->Self{Self(FreeList::new(n))}
        fn reserve(&mut self,n:u64)->Option<u64>{self.0.take(n)}
        fn release(&mut self,a:u64,n:u64){self.0.give(a,n)}
        fn release_all(&mut self,v:Vec<(u64,u64)>){self.0.give_all(v)}
    }
}}; }
arena_variant!(base,"arena_a.inc.rs");
arena_variant!(candidate,"arena_b.inc.rs");
mod top_a{include!("bounded_a.inc.rs");}
mod top_b{include!("bounded_b.inc.rs");}

const START:u64=0x8ca3f84de127b965;
fn mix(h:u64,v:u64)->u64 {h.rotate_left(11).wrapping_mul(0x9e3779b185ebca87)^v}
fn arena_oracle<T:Ranges>()->Fall<()> {
    // Independent first-fit oracle: byte map, including coalescence after a cached miss.
    let mut a=T::init(256); let mut free=[true;256]; let mut live=Vec::new();let mut rng=42;
    for _ in 0..1500 {let r=step(&mut rng);
        if !live.is_empty() && (r&3)==0 {
            let i=(r as usize>>5)%live.len(); let (s,n)=live.swap_remove(i);
            a.release(s as u64,n as u64);free[s..s+n].fill(true);
        } else {
            let n=1+(r as usize>>13)%19;
            let expect=free.windows(n).position(|w|w.iter().all(|b|*b));
            if a.reserve(n as u64)!=expect.map(|x|x as u64){return Err("freelist_oracle_mismatch")}
            if let Some(s)=expect{free[s..s+n].fill(false);live.push((s,n));}
        }
    }
    let mut b=T::init(130);
    if b.reserve(130)!=Some(0) {return Err("freelist_setup")}
    b.release_all((0..65).map(|i|(2*i,1)).collect());
    if b.reserve(2).is_some(){return Err("freelist_batch_holes")}
    b.release_all((0..65).map(|i|(2*i+1,1)).collect());
    if b.reserve(130)!=Some(0){return Err("freelist_batch_merge")}
    Ok(())
}
fn step(s:&mut u64)->u64 { *s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s }
#[derive(Clone,Copy)] enum Case{Miss,Hit,Shuffle,Descending}
impl Case {
    fn name(self)->&'static str {match self {Self::Miss=>"freelist_fragmented_miss",Self::Hit=>"freelist_first_hit",Self::Shuffle=>"topk_shuffled",Self::Descending=>"topk_descending"}}
}
type Key=(i64,i32,i32,u32);
fn keys(n:usize,seed:u64,desc:bool)->Vec<Key>{
    let mut rng=seed;
    let mut v:Vec<_>=(0..n as i32).map(|i|{
        let (x,z)=(i%128-64,i/128-64);(i64::from(x*x+z*z),x,z,1u32 << ((i as u32)%24))
    }).collect();
    if desc{v.sort_unstable_by(|a,b|b.cmp(a))}else{for i in (1..v.len()).rev(){let j=(step(&mut rng) % (i as u64+1))as usize;v.swap(i,j);}}
    v
}
struct Measured{ns:u64,digest:u64,cap_bytes:Option<usize>}
fn arena<T:Ranges>(miss:bool,ops:usize,n:usize)->Fall<Measured>{
    let cap=2*n as u64;
    let mut a=T::init(cap);
    if miss{
        if a.reserve(cap)!=Some(0){return Err("freelist_setup")}
        a.release_all((0..n as u64).map(|i|(2*i,1)).collect());
    }
    let mut h=START;let t=clock()?;
    for i in 0..ops {
        let len=black_box(2+(i as u64 & 3));
        let got=a.reserve(len);
        h=mix(h,black_box(got.unwrap_or(u64::MAX)));
        if let Some(off)=got {a.release(off,len)}
    }
    let ns=elapsed(t)?;
    let expected=(0..ops).fold(START,|acc,_|mix(acc,if miss{u64::MAX}else{0}));
    if h!=expected{return Err("freelist_trace_mismatch")}
    Ok(Measured{ns,digest:h,cap_bytes:None})
}
fn top<const CAND:bool>(data:&[Key],expected:&[Key],room:usize,reps:usize)->Fall<Measured>{
    let mut scratch:Vec<Key>=Vec::new();let mut h=START;
    let t=clock()?;
    for _ in 0..reps {
        scratch.clear();let mut cutoff=None;
        for &k in black_box(data) {
            if CAND{top_b::push_nearest(&mut scratch,room,&mut cutoff,k)}
            else{scratch.push(k)}
        }
        if CAND{top_b::nearest_first(&mut scratch,room)}else{top_a::nearest_first(&mut scratch,room)}
        black_box(scratch.as_slice());
    }
    let ns=elapsed(t)?;
    if scratch!=expected{return Err("topk_exact_output_mismatch")}
    for &(d,x,z,mask) in &scratch{for a in [d as u64,x as u64,z as u64,mask as u64]{h=mix(h,a);}}
    Ok(Measured{ns,digest:h,cap_bytes:Some(scratch.capacity()*size_of::<Key>())})
}
fn run_case<const C:bool>(case:Case,data:&[Key],expected:&[Key],n:usize,ops:usize,room:usize)->Fall<Measured>{
    match case {
        Case::Miss|Case::Hit=>if C{arena::<candidate::Arena>(matches!(case,Case::Miss),ops,n)}else{arena::<base::Arena>(matches!(case,Case::Miss),ops,n)},
        _=>top::<C>(data,expected,room,ops)
    }
}
fn top_oracle()->Fall<()>{
    for n in [0,1,7,33,127,256] {let mut v=keys(n,3401,false); if n>0{v.extend_from_within(..n/2);}
        for room in [0,1,3,16,31,33,n,n+1,usize::MAX] {
            let mut refv=v.clone();refv.sort_unstable();refv.truncate(room);
            let mut a=v.clone();top_a::nearest_first(&mut a,room);
            let mut b=Vec::new();let mut cutoff=None;for &key in &v{top_b::push_nearest(&mut b,room,&mut cutoff,key)}top_b::nearest_first(&mut b,room);
            if refv!=a || a!=b{return Err("topk_independent_oracle_mismatch")}
        }
    }Ok(())
}
pub fn run(profile:i32)->Fall<String>{
    let (label,pairs,scale)=match profile {0=>("quick",6,1),1=>("full",12,2),_=>return Err("invalid_profile")};
    // Before the clock: independent sanity tests on both implementations.
    arena_oracle::<base::Arena>()?;arena_oracle::<candidate::Arena>()?;top_oracle()?;
    let mut out=format!(r#"{{"schema_version":1,"status":"ok","profile":"{label}","clock":"thread_cpu_ns","upstream":"97dd36553a67cbd7af3038603464f7725b9efaa0","candidate":"740940f2d591f8ebcc797710720d3df1b396a8a3","results":["#);
    for (idx,case) in [Case::Miss,Case::Hit,Case::Shuffle,Case::Descending].into_iter().enumerate(){
        let (n,ops,room) = match case{Case::Miss=>(512,4096*scale,0),Case::Hit=>(512,8192*scale,0),_=>(8192,12*scale,64)};
        let is_top=matches!(case,Case::Shuffle|Case::Descending);
        let data=if is_top{keys(n,0x346a_91c3,matches!(case,Case::Descending))}else{vec![]};
        let mut expected=data.clone();expected.sort_unstable();expected.truncate(room);
        let a=||run_case::<false>(case,&data,&expected,n,ops,room);
        let b=||run_case::<true>(case,&data,&expected,n,ops,room);
        let wa=a()?;let wb=b()?;
        if wa.digest!=wb.digest{return Err("warmup_parity")}
        if idx>0{out.push(',')}
        let id=case.name();let digest=wa.digest;
        write!(out,r#"{{"id":"{id}","oracle_ok":true,"output_digest_hex":"{digest:016x}","input_size":{n},"operations":{ops},"room":{room},"samples":["#).unwrap();
        for i in 0..pairs {
            let (ma,mb,order)=if i%2==0{(a()?,b()?,"AB")}else{let mb=b()?;(a()?,mb,"BA")};
            if ma.digest!=digest || mb.digest!=digest{return Err("repeat_parity")}
            if i>0{out.push(',')}
            write!(out,r#"{{"order":"{order}","a_ns":{},"b_ns":{}}}"#,ma.ns,mb.ns).unwrap();
        }
        out.push(']');
        if let (Some(a),Some(b))=(wa.cap_bytes,wb.cap_bytes){write!(out,r#","a_scratch_capacity_bytes":{a},"b_scratch_capacity_bytes":{b}"#).unwrap()}
        out.push('}');
    }
    out.push_str("]}");Ok(out)
}
pub fn error_json(e:&str)->String{format!(r#"{{"schema_version":1,"status":"error","error":"{e}"}}"#)}
#[unsafe(no_mangle)]
pub extern "C" fn opencore_bench_run(profile:i32)->*mut c_char{
    let s=run(profile).unwrap_or_else(error_json);
    // JSON is ASCII; no NUL or user-controlled string is interpolated.
    CString::new(s).map_or(std::ptr::null_mut(),CString::into_raw)
}
/// # Safety
/// Pass null or exactly the still-owned pointer returned by opencore_bench_run, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn opencore_bench_free(p:*mut c_char){if !p.is_null(){drop(unsafe{CString::from_raw(p)});}}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn arena_both(){arena_oracle::<base::Arena>().unwrap();arena_oracle::<candidate::Arena>().unwrap();}
    #[test]fn topk_edges(){top_oracle().unwrap();}
    #[test]fn invalid(){assert_eq!(run(-1),Err("invalid_profile"));assert_eq!(run(2),Err("invalid_profile"));}
    #[test]fn error_abi(){let p=opencore_bench_run(99);assert!(!p.is_null());assert!(unsafe{std::ffi::CStr::from_ptr(p)}.to_bytes().starts_with(b"{"));unsafe{opencore_bench_free(p);opencore_bench_free(std::ptr::null_mut());}}
}
