//! Matched checked in-memory payload streaming, original synthetic inputs.
//! No actual Minecraft sections or world coordinates are used.
#![allow(dead_code)]
mod owner;
use owner::{Registry,Section,Owner,Limits,Format,Key,CELLS,HOT_BYTES};
use owner::codec::ColdSection;
use std::{collections::BTreeMap,hint::black_box,time::Instant};
#[derive(Clone,Copy)]struct Case{label:&'static str,radius:u8,moves:u32,mode:u8,dense:bool}
struct Blob{mcs2:Vec<u8>,cold:ColdSection,digest:u64}
#[derive(Debug,PartialEq,Eq)]
struct Work{loads:usize,input_bytes:usize,resident_bytes:usize,peak_retained:usize,peak_reserved:usize,peak_reserved_count:usize,metadata_bytes:usize,commit_scratch:usize,digest:u64}
fn cpu()->u64{
    let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();let t=s.rsplit_once(')').unwrap().1.split_whitespace().collect::<Vec<_>>();
    t[11].parse::<u64>().unwrap()+t[12].parse::<u64>().unwrap()
}
fn hash(x:u64)->u64{let x=x.wrapping_mul(0x9e3779b97f4a7c15);let x=(x^(x>>30)).wrapping_mul(0xbf58476d1ce4e5b9);x^(x>>27)}
// Only aggregate anonymized QA dimensions inform mixture weights:
// 135/216 uniform air, 63/216 mixed, 18/216 non-air-only; nonuniform
// palette-size distribution. Synthetic IDs/positions unrelated to actual.
fn fixture(k:Key,dense:bool)->[u16;CELLS]{
    let seed=hash((k.x as u64).rotate_left(17)^(k.z as u64)^0x7182db61);
    if dense{return std::array::from_fn(|i|256+((i+(seed%300)as usize)%300)as u16)}
    let class=seed%216;
    if class<135{return [0;CELLS]}
    let weighted=[(5,2),(6,4),(7,6),(8,13),(9,4),(10,9),(11,6),(12,5),(13,5),(14,2),(15,1),(16,2),(17,4),(18,1),(19,1),(20,5),(21,4),(22,3),(23,1),(25,1),(27,1),(35,1)];
    // Permute the 81 nonuniform classes, preserving aggregate palette
    // histogram without assuming actual joint occupancy/palette correlation.
    let mut n=(((class-135)*17+29)%81)as usize;let mut palette=5usize;
    for (p,count) in weighted{if n<count{palette=p;break}n-=count;}
    let mixed=class<198;
    let start=(seed%70)as u16;
    std::array::from_fn(|i|{
        if i<palette {if mixed&&i==0{0}else{1+start+(i-usize::from(mixed))as u16}}
        else{let h=hash(seed^(i as u64).rotate_left(11));
            if mixed&&h%5==0{0}else{1+start+(h%(palette-usize::from(mixed))as u64)as u16}}
    })
}
fn digest(raw:&[u16;CELLS])->u64{raw.iter().fold(0xCBF29CE484222325,|a,&x|(a^u64::from(x)).wrapping_mul(0x100000001B3))}
fn center(c:Case,i:u32)->Key{match c.mode{
    0=>Key{x:if i%2==0{-1}else{0},z:0},
    1=>Key{x:if i%2==0{-1}else{0},z:if i%2==0{-1}else{0}},
    _=>Key{x:if i%2==0{-100}else{100},z:if i%2==0{-100}else{100}},
}}
fn blobs(reg:&Registry,c:Case)->BTreeMap<Key,Blob>{
    let mut b=BTreeMap::new();let r=i32::from(c.radius);
    for i in 0..=1{let p=center(c,i);
        for x in p.x-r..=p.x+r{for z in p.z-r..=p.z+r{
            let key=Key{x,z};b.entry(key).or_insert_with(||{
                let a=fixture(key,c.dense);let origin=[x*16,0,z*16];let lines=a.iter().map(|&id|reg.canonical(reg.from_raw(id).unwrap()).unwrap()).collect::<Vec<_>>();
                let section=Section::from_lines(origin,reg,&lines).unwrap();
                let mcs2=section.save(reg).unwrap();let cold=ColdSection::encode(reg,reg.fingerprint(),origin,&a).unwrap();
                let mut decoded=[u16::MAX;CELLS];cold.decode_into(reg,&mut decoded,owner::codec::DecodePath::Adaptive).unwrap();assert_eq!(decoded,a);
                Blob{mcs2,cold,digest:digest(&a)}
            });
        }}
    }
    b
}
fn move_to(w:&mut Owner<false>,key:Key,f:Format,source:&BTreeMap<Key,Blob>)->(usize,usize){
    let req=black_box(&mut *w).begin_move(key,f).unwrap();let keys=w.incoming(req).unwrap().to_vec();
    let mut bytes=0;let n=keys.len();
    for key in keys{
        let blob=&source[&key];let b=match f{Format::Mcs2=>&blob.mcs2[..],Format::Mcc1=>blob.cold.bytes()};
        bytes+=b.len();black_box(&mut *w).stage(req,key,black_box(b)).unwrap();
    }
    black_box(&mut *w).commit(req).unwrap();(n,bytes)
}
fn run(reg:&Registry,c:Case,f:Format,source:&BTreeMap<Key,Blob>)->(u128,u64,Work){
    let side=usize::from(c.radius)*2+1;let area=side*side;
    let enter=match c.mode{0=>side,1=>2*side-1,_=>area};
    let max=area+enter+1;
    let limits=Limits{max_owned_payloads:max,max_owned_payload_bytes:(max-1)*HOT_BYTES+owner::codec::MAX_BYTES.max(HOT_BYTES)};
    let mut w=Owner::<false>::new(reg,c.radius,0,limits).unwrap();
    move_to(&mut w,center(c,0),f,source);
    let(mut loads,mut bytes)=(0,0);let c0=cpu();let t0=Instant::now();
    for i in 1..=c.moves{
        let(n,b)=move_to(&mut w,center(c,i),f,source);loads+=n;bytes+=b;
    }
    let ns=t0.elapsed().as_nanos();let c1=cpu();let p=center(c,c.moves);assert_eq!(w.center(),Some(p));
    let mut sum=0xCBF29CE484222325u64;let r=i32::from(c.radius);
    for x in p.x-r..=p.x+r{for z in p.z-r..=p.z+r{
        let k=Key{x,z};let v=black_box(&w).view(k).unwrap();let d=digest(v.cells);
        assert_eq!(d,source[&k].digest);sum=(sum^d^v.stamp.generation).wrapping_mul(0x100000001B3);
    }}
    let m=w.memory();assert_eq!(m.staged_count,0);assert_eq!(m.resident_count,area);
    assert!(m.peak_reserved_payload_bytes<=limits.max_owned_payload_bytes);
    (ns,c1-c0,Work{loads,input_bytes:bytes,resident_bytes:m.resident_payload_bytes,peak_retained:m.peak_retained_payload_bytes,
        peak_reserved:m.peak_reserved_payload_bytes,peak_reserved_count:m.peak_reserved_payloads,metadata_bytes:m.metadata_backing_bytes,
        commit_scratch:m.peak_commit_scratch_metadata_bytes,digest:sum})
}
fn main(){
    let decl=(0..300).map(|i|format!("native_demo:state_{i:03}")).collect::<Vec<_>>();
    let refs=decl.iter().map(String::as_str).collect::<Vec<_>>();let reg=Registry::new(&refs).unwrap();
    let cases=[
        Case{label:"shape_step_r2",radius:2,moves:200,mode:0,dense:false},
        Case{label:"shape_diagonal_r3",radius:3,moves:120,mode:1,dense:false},
        Case{label:"shape_teleport_r2",radius:2,moves:80,mode:2,dense:false},
        Case{label:"dense_step_r2",radius:2,moves:200,mode:0,dense:true},
    ];
    println!("case,pair,order,moves,a_wall_ns,b_wall_ns,a_cpu_100hz,b_cpu_100hz,loads,a_input_bytes,b_input_bytes,resident_bytes,a_peak_retained,b_peak_retained,a_peak_reserved,b_peak_reserved,peak_reserved_count,a_meta_bytes,b_meta_bytes,a_commit_scratch,b_commit_scratch,digest");
    for c in cases{let source=blobs(&reg,c);for p in 0..12{
        let(a,b)=if p%2==0{(run(&reg,c,Format::Mcs2,&source),run(&reg,c,Format::Mcc1,&source))}else{let b=run(&reg,c,Format::Mcc1,&source);(run(&reg,c,Format::Mcs2,&source),b)};
        assert_eq!((a.2.loads,a.2.resident_bytes,a.2.peak_retained,a.2.peak_reserved_count,a.2.digest),
            (b.2.loads,b.2.resident_bytes,b.2.peak_retained,b.2.peak_reserved_count,b.2.digest));
        println!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",
            c.label,p,if p%2==0{"AB"}else{"BA"},c.moves,a.0,b.0,a.1,b.1,a.2.loads,a.2.input_bytes,b.2.input_bytes,a.2.resident_bytes,a.2.peak_retained,b.2.peak_retained,a.2.peak_reserved,b.2.peak_reserved,a.2.peak_reserved_count,a.2.metadata_bytes,b.2.metadata_bytes,a.2.commit_scratch,b.2.commit_scratch,a.2.digest);
    }}
}
