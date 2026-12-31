//! Host paired old direct/old unlimited/eager budget/two-touch budget.
//! Same real payload owner, mesh mode, scratch, requests and inputs.
//! Extra exact full-quad verification outside timing; timed cheap sample
//! digest and all deferred masks. Process/thread CPU and wall independent.
#![allow(dead_code)]
#[path="pipeline.rs"]mod pipeline;
pub(crate) use pipeline::world;
use pipeline::{Pipeline,Mode,Limits,MeshRef,MAX_CACHE_BYTES,MAX_UNIT_FACES};
use pipeline::adaptive::{Adaptive,Policy};
use pipeline::owner::{Owner,Registry,Key,Format,Limits as OwnerLimits,HOT_BYTES,CELLS};
use pipeline::owner::codec::ColdSection;
use std::{collections::BTreeMap,hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(kind:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.nsec as u64}
#[derive(Clone,Copy)]struct Case{label:&'static str,radius:u8,cycles:u32,mode:u8}
fn k(x:i32,z:i32)->Key{Key{x,z}}
fn hash(x:u64)->u64{let x=x.wrapping_mul(0x9e3779b97f4a7c15);let x=(x^(x>>30)).wrapping_mul(0xbf58476d1ce4e5b9);x^(x>>27)}
fn fixture(key:Key)->[u16;CELLS]{
    let h=hash((key.x as u64).rotate_left(19)^(key.z as u64)^0x34517bfe_u64);
    if key==k(0,0)||key==k(1,0){let mut a=[0;CELLS];a[15+16*8+256*8]=3;a[16*8+256*8]=0;for i in (0..CELLS).step_by(131){a[i]=9;}return a;}
    let class=h%216;if class<135{return [0;CELLS]}
    if class<153{return [3+(h%4)as u16;CELLS]}
    let ids=[3u16,4,5,6,9,10,11];std::array::from_fn(|i|{let x=hash(h^(i as u64).rotate_left(13));if x%5<2{ids[((x>>8)%7)as usize]}else{0}})
}
fn center(c:Case,i:u32)->Key{
    match c.mode{0|2=>k(0,0),1=>if i%2==0{k(0,0)}else{k(1,0)},3=>if i%2==0{k(-100,-100)}else{k(100,100)},
        _=>match i%12{0..=3=>k(0,0),4..=6=>k(1,0),7=>k(100,100),8..=9=>k(101,100),10=>k(-100,-100),_=>k(0,0)}}
}
fn all_keys(c:Key,r:u8)->Vec<Key>{let d=i32::from(r);(c.x-d..=c.x+d).flat_map(|x|(c.z-d..=c.z+d).map(move|z|k(x,z))).collect()}
fn source(reg:&Registry,c:Case)->BTreeMap<Key,ColdSection>{
    let mut b=BTreeMap::new();for i in 0..=c.cycles{for key in all_keys(center(c,i),c.radius){
        b.entry(key).or_insert_with(||ColdSection::encode(reg,reg.fingerprint(),[key.x*16,0,key.z*16],&fixture(key)).unwrap());
    }}b
}
fn move_to(w:&mut Owner<false>,c:Key,source:&BTreeMap<Key,ColdSection>)->usize{
    let req=w.begin_move(c,Format::Mcc1).unwrap();let keys=w.incoming(req).unwrap().to_vec();let n=keys.len();
    for key in keys{w.stage(req,key,source[&key].bytes()).unwrap()}w.commit(req).unwrap();n
}
enum Path{Old{cache:bool,p:Pipeline},New(Adaptive)}
impl Path{
    fn new(idx:usize,r:u8,cap:usize)->Self{
        let lim=Limits{max_cache_bytes:if idx==0||idx==1{MAX_CACHE_BYTES}else{cap},max_scratch_quads:MAX_UNIT_FACES};
        if idx<2{Self::Old{cache:idx==1,p:Pipeline::new(r,Mode::Unit,lim).unwrap()}}
        else{Self::New(Adaptive::new(r,Mode::Unit,lim,if idx==2{Policy::Eager}else{Policy::TwoTouch}).unwrap())}
    }
    fn get<'a>(&'a mut self,w:&'a Owner<false>,k:Key)->MeshRef<'a>{
        match self{Self::Old{cache,p}=>if *cache{p.get(w,k).unwrap()}else{p.direct(w,k).unwrap()},Self::New(p)=>p.get(w,k).unwrap()}
    }
    fn metrics(&self)->[u64;12]{
        match self{Self::Old{p,..}=>{let c=p.counts();let m=p.memory();
            [c.hits,c.misses,c.rebuilds,c.rebuilds,0,c.invalidated,0,0,m.cached_sections as u64,m.cache_total_bytes as u64,m.peak_cache_bytes as u64,m.scratch_backing_bytes as u64]},
        Self::New(p)=>{let c=p.stats();let m=p.memory();[c.hits,c.misses,c.builds,c.admissions,c.evictions,c.invalidated,c.first_touch_bypasses,c.budget_bypasses,m.cached_sections as u64,m.retained_bytes as u64,m.peak_retained_bytes as u64,m.scratch_backing_bytes as u64]}}
    }
}
fn fold(h:u64,n:u64)->u64{(h^n).wrapping_mul(0x100000001B3)}
fn digest(m:&MeshRef<'_>,read:&mut u64,full:bool){
    *read=fold(*read,m.quads.len()as u64);
    if full{for q in m.quads{*read=fold(*read,u64::from_le_bytes(q.bytes()))}}
    else{
        *read=fold(*read,m.quads.first().map(|q|u64::from_le_bytes(q.bytes())).unwrap_or(0));
        *read=fold(*read,m.quads.last().map(|q|u64::from_le_bytes(q.bytes())).unwrap_or(0));
    }
    for &d in m.deferred.iter().flatten(){*read=fold(*read,u64::from(d))}
    black_box(m.quads);black_box(m.deferred);
}
#[derive(Debug,PartialEq,Eq)]struct Exact{requested:u64,loads:u64,quads:u64,deferred:u64,digest:u64,final_digest:u64,owner_bytes:u64}
struct Run{wall:u128,cpu:u64,cycle_wall_p95:u128,cycle_cpu_p95:u64,exact:Exact,metrics:[u64;12]}
fn run(reg:&Registry,c:Case,source:&BTreeMap<Key,ColdSection>,idx:usize,cap:usize,verify:bool)->Run{
    let side=usize::from(c.radius)*2+1;let area=side*side;
    let mut w=Owner::<false>::new(reg,c.radius,0,OwnerLimits{max_owned_payloads:2*area+1,max_owned_payload_bytes:2*area*HOT_BYTES+pipeline::owner::codec::MAX_BYTES}).unwrap();
    move_to(&mut w,center(c,0),source);
    let mut p=Path::new(idx,c.radius,cap);
    let mut oracle=verify.then(||Pipeline::new(c.radius,Mode::Unit,Limits{max_cache_bytes:MAX_CACHE_BYTES,max_scratch_quads:MAX_UNIT_FACES}).unwrap());
    // All paths receive one unchanged warm-up scan. Two-touch still
    // needs a second successful identical signature; its cost is measured.
    for key in all_keys(center(c,0),c.radius){let m=p.get(&w,key);black_box(m.quads);}
    let(mut requested,mut loads,mut quads,mut deferred,mut read)=(0,0,0,0,0xCBF29CE484222325u64);
    let mut cw=Vec::with_capacity(c.cycles as usize);let mut cc=Vec::with_capacity(c.cycles as usize);
    let c0=cpu();let start=Instant::now();
    for i in 1..=c.cycles{
        let a=cpu();let t=Instant::now();let target=center(c,i);
        if w.center()!=Some(target){loads+=move_to(&mut w,target,source)as u64}
        if c.mode==2{
            let a=w.entry(k(0,0)).unwrap().stamp;let b=w.entry(k(1,0)).unwrap().stamp;
            let(la,lb)=if i%2==0{("minecraft:stone","minecraft:air")}else{("minecraft:air","minecraft:stone")};
            w.edit_line(a,15+16*8+256*8,la).unwrap();w.edit_line(b,16*8+256*8,lb).unwrap();
        }
        for key in all_keys(target,c.radius){
            let m=p.get(black_box(&w),key);
            if let Some(d)=oracle.as_mut(){let x=d.direct(&w,key).unwrap();assert_eq!(m.signature,x.signature);assert_eq!(m.quads,x.quads);assert_eq!(*m.deferred,*x.deferred)}
            quads+=m.quads.len()as u64;deferred+=m.deferred.iter().flatten().map(|v|v.count_ones()as u64).sum::<u64>();
            digest(&m,&mut read,verify);requested+=1;
        }
        cw.push(t.elapsed().as_nanos());cc.push(cpu()-a);
    }
    let wall=start.elapsed().as_nanos();let cpu=cpu()-c0;
    cw.sort_unstable();cc.sort_unstable();let rank=((cw.len()*95).div_ceil(100))-1;
    let metrics=p.metrics();let mut final_digest=0xCBF29CE484222325u64;
    for key in all_keys(center(c,c.cycles),c.radius){digest(&p.get(&w,key),&mut final_digest,true)}
    assert_eq!(w.memory().resident_count,area);assert_eq!(w.memory().resident_payload_bytes,area*HOT_BYTES);
    if idx>=2{assert!(metrics[9]<=cap as u64&&metrics[10]<=cap as u64)}
    Run{wall,cpu,cycle_wall_p95:cw[rank],cycle_cpu_p95:cc[rank],exact:Exact{requested,loads,quads,deferred,digest:read,final_digest,owner_bytes:w.memory().resident_payload_bytes as u64},metrics}
}
fn main(){
    let reg=Registry::builtin_only();
    let cases=[Case{label:"stationary_r2",radius:2,cycles:18,mode:0},
        Case{label:"small_shift_r1",radius:1,cycles:24,mode:1},
        Case{label:"overlap_shift_r3",radius:3,cycles:16,mode:1},
        Case{label:"seam_edit_r3",radius:3,cycles:18,mode:2},
        Case{label:"teleport_r2",radius:2,cycles:12,mode:3},
        Case{label:"mixed_r3",radius:3,cycles:24,mode:4}];
    let names=["direct","legacy_unlimited","eager_lru","two_touch_lru"];
    let order=[[0,1,2,3],[1,2,3,0],[2,3,0,1],[3,0,1,2],[3,2,1,0],[0,3,2,1],[1,0,3,2],[2,1,0,3],[0,2,1,3],[1,3,0,2],[2,0,3,1],[3,1,2,0]];
    println!("case,cap_bytes,group,order,path,cycles,wall_ns,thread_cpu_ns,cycle_wall_p95_ns,cycle_cpu_p95_ns,requests,loads,quads,deferred,read_digest,final_digest,verified_full_trace_digest,owner_bytes,hits,misses,builds,admissions,evictions,invalidated,first_touch,budget_bypass,cached_sections,cache_bytes,peak_cache_bytes,scratch_bytes");
    for c in cases{
        let source=source(&reg,c);
        for cap in [128*1024,256*1024,512*1024]{
            let verified:Vec<_>=(0..4).map(|i|run(&reg,c,&source,i,cap,true).exact).collect();
            assert!(verified.iter().all(|x|*x==verified[0]));
            eprintln!("validated {} {} requests={} digest={:016x}",c.label,cap,verified[0].requested,verified[0].digest);
            for(group,sequence)in order.iter().enumerate(){
                let mut rows:Vec<(usize,Run)>=Vec::new();
                for &idx in sequence{rows.push((idx,run(&reg,c,&source,idx,cap,false)))}
                assert!(rows.iter().all(|r|r.1.exact==rows[0].1.exact));
                let order_str:String=sequence.iter().map(|i|char::from(b'A'+*i as u8)).collect();
                for(idx,r)in rows{
                    print!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x},{:016x},{:016x},{}",c.label,cap,group,order_str,names[idx],c.cycles,r.wall,r.cpu,r.cycle_wall_p95,r.cycle_cpu_p95,
                        r.exact.requested,r.exact.loads,r.exact.quads,r.exact.deferred,r.exact.digest,r.exact.final_digest,verified[0].digest,r.exact.owner_bytes);
                    for m in r.metrics{print!(",{}",m)}println!();
                }
            }
        }
    }
}
