//! Host-only matched direct vs cached resident section mesh requests.
//! Real checked original hot payload owner, synthetic supported cubes.
#![allow(dead_code)]
#[path="pipeline.rs"]mod pipeline;
// Existing mesh source uses crate::world; re-export the identical
// module from pipeline to avoid duplicate StateId types.
pub(crate) use pipeline::world;
use pipeline::{Pipeline,Mode,Limits,MeshRef,MAX_CACHE_BYTES,MAX_UNIT_FACES};
use pipeline::owner::{Owner,Registry,Key,Format,Limits as OwnerLimits,HOT_BYTES,CELLS};
use pipeline::owner::codec::ColdSection;
use std::{collections::BTreeMap,hint::black_box,time::Instant};
#[derive(Clone,Copy)]struct Case{label:&'static str,radius:u8,cycles:u32,mode:u8}
#[derive(Debug,PartialEq,Eq)]struct Work{
    requested:usize,loads:usize,quads:u64,deferred:u64,read_digest:u64,final_digest:u64,hits:u64,rebuilds:u64,invalidated:u64,
    resident_bytes:usize,cache_bytes:usize,peak_cache_bytes:usize,scratch_bytes:usize,
}
fn cpu()->u64{
    let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();let t=s.rsplit_once(')').unwrap().1.split_whitespace().collect::<Vec<_>>();
    t[11].parse::<u64>().unwrap()+t[12].parse::<u64>().unwrap()
}
fn k(x:i32,z:i32)->Key{Key{x,z}}
fn hash(x:u64)->u64{let x=x.wrapping_mul(0x9e3779b97f4a7c15);let x=(x^(x>>30)).wrapping_mul(0xbf58476d1ce4e5b9);x^(x>>27)}
fn fixture(key:Key)->[u16;CELLS]{
    let h=hash((key.x as u64).rotate_left(19)^(key.z as u64)^0x34517bfe_u64);
    // Aggregate natural air/other mixture is inspiration only; choose
    // explicitly supported synthetic cube IDs and unrelated positions.
    let class=h%216;
    if key==k(0,0)||key==k(1,0){
        let mut a=[0;CELLS];a[15+16*8+256*8]=3;a[16*8+256*8]=0;
        for i in (0..CELLS).step_by(131){a[i]=9;}return a;
    }
    if class<135{return [0;CELLS]}
    if class<153{return [3+(h%4)as u16;CELLS]}
    let ids=[3u16,4,5,6,9,10,11];
    std::array::from_fn(|i|{let x=hash(h^(i as u64).rotate_left(13));if x%5<2{ids[((x>>8)%7)as usize]}else{0}})
}
fn center(c:Case,i:u32)->Key{
    match c.mode{0|2=>k(0,0),1=>if i%2==0{k(0,0)}else{k(1,0)},_=>if i%2==0{k(-100,-100)}else{k(100,100)}}
}
fn all_keys(c:Key,r:u8)->Vec<Key>{let d=i32::from(r);(c.x-d..=c.x+d).flat_map(|x|(c.z-d..=c.z+d).map(move|z|k(x,z))).collect()}
fn source(reg:&Registry,c:Case)->BTreeMap<Key,ColdSection>{
    let mut b=BTreeMap::new();
    for i in 0..2{for key in all_keys(center(c,i),c.radius){
        b.entry(key).or_insert_with(||ColdSection::encode(reg,reg.fingerprint(),[key.x*16,0,key.z*16],&fixture(key)).unwrap());
    }}b
}
fn move_to(w:&mut Owner<false>,c:Key,source:&BTreeMap<Key,ColdSection>)->usize{
    let req=w.begin_move(c,Format::Mcc1).unwrap();let keys=w.incoming(req).unwrap().to_vec();let n=keys.len();
    for key in keys{w.stage(req,key,source[&key].bytes()).unwrap()}w.commit(req).unwrap();n
}
fn get<'a,const CACHE:bool>(p:&'a mut Pipeline,w:&'a Owner<false>,key:Key)->MeshRef<'a>{
    if CACHE{p.get(w,key).unwrap()}else{p.direct(w,key).unwrap()}
}
fn accumulate(m:&MeshRef<'_>,quads:&mut u64,deferred:&mut u64,read:&mut u64){
    let n=m.quads.len()as u64;let d=m.deferred.iter().flatten().map(|v|v.count_ones()as u64).sum::<u64>();
    *quads+=n;*deferred+=d;let a=m.quads.first().map(|q|u64::from_le_bytes(q.bytes())).unwrap_or(0);
    let b=m.quads.last().map(|q|u64::from_le_bytes(q.bytes())).unwrap_or(0);
    *read=read.wrapping_mul(0x100000001B3)^n^d.rotate_left(7)^a.rotate_left(13)^b;
    black_box(m.quads);black_box(m.deferred);
}
fn run<const CACHE:bool>(reg:&Registry,c:Case,source:&BTreeMap<Key,ColdSection>)->(u128,u64,Work){
    let side=usize::from(c.radius)*2+1;let area=side*side;
    let mut w=Owner::<false>::new(reg,c.radius,0,OwnerLimits{max_owned_payloads:2*area+1,max_owned_payload_bytes:2*area*HOT_BYTES+pipeline::owner::codec::MAX_BYTES}).unwrap();
    move_to(&mut w,center(c,0),source);
    let mut p=Pipeline::new(c.radius,Mode::Unit,Limits{max_cache_bytes:MAX_CACHE_BYTES,max_scratch_quads:MAX_UNIT_FACES}).unwrap();
    for key in all_keys(center(c,0),c.radius){let m=get::<CACHE>(&mut p,&w,key);black_box(m.quads);}
    let(mut requested,mut loads,mut quads,mut deferred,mut read)=(0,0,0,0,0xCBF29CE484222325u64);
    let c0=cpu();let start=Instant::now();
    for i in 1..=c.cycles{
        let target=center(c,i);
        if c.mode==1||c.mode==3{loads+=move_to(&mut w,target,source);}
        if c.mode==2 {
            // Actual mutable hot edit of two face-adjacent seam cells;
            // dirty state intentionally left dirty, no movement this case.
            let a=w.entry(k(0,0)).unwrap().stamp;let b=w.entry(k(1,0)).unwrap().stamp;
            let (la,lb)=if i%2==0{("minecraft:stone","minecraft:air")}else{("minecraft:air","minecraft:stone")};
            w.edit_line(a,15+16*8+256*8,la).unwrap();w.edit_line(b,16*8+256*8,lb).unwrap();
        }
        for key in all_keys(target,c.radius){
            let m=get::<CACHE>(black_box(&mut p),black_box(&w),key);
            accumulate(&m,&mut quads,&mut deferred,&mut read);requested+=1;
        }
    }
    let ns=start.elapsed().as_nanos();let c1=cpu();let counts=p.counts();let mem=p.memory();
    let mut final_digest=0xCBF29CE484222325u64;
    for key in all_keys(center(c,c.cycles),c.radius){
        let m=get::<CACHE>(&mut p,&w,key);
        for q in m.quads{final_digest=(final_digest^u64::from_le_bytes(q.bytes())).wrapping_mul(0x100000001B3);}
        for &d in m.deferred.iter().flatten(){final_digest=(final_digest^u64::from(d)).wrapping_mul(0x100000001B3);}
    }
    assert_eq!(w.memory().resident_count,area);
    (ns,c1-c0,Work{requested,loads,quads,deferred,read_digest:read,final_digest,
        hits:counts.hits,rebuilds:counts.rebuilds,invalidated:counts.invalidated,resident_bytes:w.memory().resident_payload_bytes,
        cache_bytes:mem.cache_total_bytes,peak_cache_bytes:mem.peak_cache_bytes,scratch_bytes:mem.scratch_backing_bytes})
}
fn main(){
    let reg=Registry::builtin_only();
    let cases=[Case{label:"stationary_r2",radius:2,cycles:80,mode:0},
        Case{label:"small_shift_r1",radius:1,cycles:80,mode:1},
        Case{label:"overlap_shift_r3",radius:3,cycles:40,mode:1},
        Case{label:"seam_edit_r3",radius:3,cycles:60,mode:2},
        Case{label:"teleport_r2",radius:2,cycles:30,mode:3}];
    println!("case,pair,order,cycles,a_wall_ns,b_wall_ns,a_cpu_100hz,b_cpu_100hz,mesh_requests,loads,quads,deferred,b_hits_including_warm,b_rebuilds_including_warm,b_invalidated,resident_payload_bytes,a_cache_bytes,b_cache_bytes,a_peak_cache_bytes,b_peak_cache_bytes,a_scratch_bytes,b_scratch_bytes,read_digest,final_digest");
    for c in cases{let source=source(&reg,c);for i in 0..12{
        let(a,b)=if i%2==0{(run::<false>(&reg,c,&source),run::<true>(&reg,c,&source))}else{let b=run::<true>(&reg,c,&source);(run::<false>(&reg,c,&source),b)};
        assert_eq!((a.2.requested,a.2.loads,a.2.quads,a.2.deferred,a.2.read_digest,a.2.final_digest,a.2.resident_bytes,a.2.scratch_bytes),
                   (b.2.requested,b.2.loads,b.2.quads,b.2.deferred,b.2.read_digest,b.2.final_digest,b.2.resident_bytes,b.2.scratch_bytes));
        println!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x},{:016x}",c.label,i,if i%2==0{"AB"}else{"BA"},c.cycles,
            a.0,b.0,a.1,b.1,a.2.requested,a.2.loads,a.2.quads,a.2.deferred,b.2.hits,b.2.rebuilds,b.2.invalidated,a.2.resident_bytes,
            a.2.cache_bytes,b.2.cache_bytes,a.2.peak_cache_bytes,b.2.peak_cache_bytes,a.2.scratch_bytes,b.2.scratch_bytes,a.2.read_digest,a.2.final_digest);
    }}
}
