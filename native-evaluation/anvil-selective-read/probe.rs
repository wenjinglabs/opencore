// SPDX-License-Identifier: Apache-2.0
mod read;
use read::{Index,Error};
use read::container::{Region,HEADER_BYTES,SECTOR_BYTES,MAX_REGION_BYTES};
use std::{fs::{File,OpenOptions},io::Write,os::unix::fs::FileExt,path::{Path,PathBuf},hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,t:*mut Timespec)->i32;}
fn cpu()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
fn timed(f:impl FnOnce()->u64)->(u128,u128,u64){let c=cpu();let t=Instant::now();let x=f();(t.elapsed().as_nanos(),cpu()-c,x)}
fn open(p:&Path)->File{OpenOptions::new().read(true).open(p).unwrap()}
fn region_name(p:&Path)->(i32,i32){
 let name=p.file_name().unwrap().to_str().unwrap();let q:Vec<_>=name.split('.').collect();
 assert_eq!(q.len(),4);assert_eq!(q[0],"r");assert_eq!(q[3],"mca");(q[1].parse().unwrap(),q[2].parse().unwrap())
}
fn digest(s:&[u8])->u64{s.iter().fold(0xcbf29ce484222325u64,|h,x|(h^u64::from(*x)).wrapping_mul(1099511628211))}
fn compare(path:&Path,rx:i32,rz:i32)->usize{
 let all=std::fs::read(path).unwrap();let a=Region::parse(&all,rx,rz).unwrap();let b=Index::parse(open(path),rx,rz).unwrap();assert_eq!(a.occupied_chunks(),b.occupied_chunks());
 let mut n=0;for z in 0..32{for x in 0..32{
    let cx=rx*32+x;let cz=rz*32+z;
    match (a.chunk(cx,cz),b.read_chunk(cx,cz)){
        (Ok(x),Ok(y))=>{assert_eq!(x.payload,y.payload);assert_eq!(x.codec,y.codec);assert_eq!((x.sector_offset,x.sector_count),(y.sector_offset,y.sector_count));n+=1},
        (Err(read::container::Error::MissingChunk),Err(Error::Format(read::container::Error::MissingChunk)))=>{},
        _=>panic!("lookup disagreement")
    }
 }}
 n
}
fn authored_tests(dir:&Path){
 let p=dir.join("sparse-max.mca");
 let mut f=OpenOptions::new().write(true).read(true).create_new(true).open(&p).unwrap();
 f.set_len(MAX_REGION_BYTES as u64).unwrap();
 let mut h=[0u8;HEADER_BYTES];h[..4].copy_from_slice(&((2u32<<8)|1).to_be_bytes());f.write_all(&h).unwrap();
 f.write_all(&[0,0,0,4,3,b'a',b'b',b'c']).unwrap();f.sync_all().unwrap();
 let idx=Index::parse(open(&p),0,0).unwrap();assert_eq!(idx.occupied_chunks(),1);assert_eq!(idx.read_chunk(0,0).unwrap().payload,b"abc");
 assert!(matches!(idx.read_chunk(-1,0),Err(Error::Format(read::container::Error::ForeignRegion))));
 // Mutations on same open FD before read must fail closed.
 f.write_at(b"z",(SECTOR_BYTES*2+5)as u64).unwrap();f.sync_all().unwrap();
 assert!(matches!(idx.read_chunk(0,0),Err(Error::Changed)));
 drop(idx);drop(f);std::fs::remove_file(p).unwrap();
 // Authored invalid cases compare framing error variant against original parser.
 let p=dir.join("bad.mca");let mut b=vec![0;SECTOR_BYTES*5];let mut n=0;
 for (start,count,len,codec,overlap)in [(1,1,2,3,false),(2,0,2,3,false),(5,1,2,3,false),(2,1,0,3,false),(2,1,1,3,false),(2,1,4093,3,false),(2,1,2,4,false),(2,1,1,0x82,false),(2,2,2,3,true)]{
   b.fill(0);b[..4].copy_from_slice(&(((start as u32)<<8)|count).to_be_bytes());
   if start<5&&start>=2{let at=start*SECTOR_BYTES;b[at..at+4].copy_from_slice(&(len as u32).to_be_bytes());b[at+4]=codec;}
   if overlap{b[4..8].copy_from_slice(&((3u32<<8)|1).to_be_bytes());}
   std::fs::write(&p,&b).unwrap();let a=Region::parse(&b,0,0).err().unwrap();
   match Index::parse(open(&p),0,0){Err(Error::Format(e))=>assert_eq!(a,e),_=>panic!("accepted malformed")}
   n+=1;
 }
 // Independent fixed-seed malformed header fuzz: exact borrowed/parser
    // error variant and valid occupied count for each file.
    let mut state=0x91827364u32;
    for _ in 0..256 {
        b.fill(0);
        for slot in 0..16 {
            state^=state<<13;state^=state>>17;state^=state<<5;
            b[slot*4..slot*4+4].copy_from_slice(&state.to_be_bytes());
        }
        std::fs::write(&p,&b).unwrap();
        match(Region::parse(&b,0,0),Index::parse(open(&p),0,0)){
            (Err(a),Err(Error::Format(b)))=>assert_eq!(a,b),
            (Ok(a),Ok(b))=>assert_eq!(a.occupied_chunks(),b.occupied_chunks()),
            _=>panic!("fuzz disagreement"),
        }n+=1;
    }
    // Full header and maximal sector extent, no need for full payload RAM.
    let m=dir.join("full-sparse-table.mca");
    let mut f=OpenOptions::new().write(true).read(true).create_new(true).open(&m).unwrap();
    f.set_len(MAX_REGION_BYTES as u64).unwrap();
    let mut h=[0u8;HEADER_BYTES];
    for i in 0..1024usize{
        let start=if i==1023{MAX_REGION_BYTES/SECTOR_BYTES-255}else{i+2};
        let count=if i==1023{255}else{1};h[i*4..i*4+4].copy_from_slice(&(((start as u32)<<8)|count).to_be_bytes());
        f.write_at(&[0,0,0,2,3,7],(start*SECTOR_BYTES)as u64).unwrap();
    }
    f.write_all(&h).unwrap();f.sync_all().unwrap();drop(f);
    let idx=Index::parse(open(&m),0,0).unwrap();assert_eq!(idx.occupied_chunks(),1024);
    assert_eq!(idx.read_chunk(31,31).unwrap().sector_count,255);assert_eq!(idx.read_chunk(31,31).unwrap().payload,[7]);
    drop(idx);std::fs::remove_file(m).unwrap();
    std::fs::remove_file(p).unwrap();eprintln!("PASS 512MiB sparse maximum/full1024 slots/max255 sectors, changed FD rejected, {n} exact malformed format comparisons");
}
fn main(){
 let args:Vec<_>=std::env::args_os().skip(1).map(PathBuf::from).collect();assert!(args.len()>=2);
 authored_tests(&args[0]);
 let paths=&args[1..];let mut occupied=0;let mut total=0;let mut keys=Vec::new();
 for p in paths{
    let(rx,rz)=region_name(p);occupied+=compare(p,rx,rz);total+=std::fs::metadata(p).unwrap().len();
    let a=Index::parse(open(p),rx,rz).unwrap();let selected=(0..32).flat_map(|z|(0..32).map(move|x|(rx*32+x,rz*32+z))).find(|&(x,z)|a.read_chunk(x,z).is_ok()).unwrap();
    keys.push(selected);
 }
 eprintln!("PASS {} actual closed regions: {} occupied payloads exact, total region logical size {} bytes",paths.len(),occupied,total);
 println!("pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,regions,reps,metadata_bytes,total_full_region_bytes");
 for pair in 0..12{
  let run_a=||timed(||{let mut d=0u64;for _ in 0..12{for(p,&(x,z))in paths.iter().zip(&keys){
      let(r,s)=region_name(p);let bytes=std::fs::read(p).unwrap();let a=Region::parse(&bytes,r,s).unwrap();
      d=d.rotate_left(7)^black_box(digest(a.chunk(x,z).unwrap().payload));
  }}d});
  let run_b=||timed(||{let mut d=0u64;for _ in 0..12{for(p,&(x,z))in paths.iter().zip(&keys){
      let(r,s)=region_name(p);let a=Index::parse(open(p),r,s).unwrap();d=d.rotate_left(7)^black_box(digest(&a.read_chunk(x,z).unwrap().payload));
  }}d});
  let(a,b)=if pair%2==0{(run_a(),run_b())}else{let b=run_b();let a=run_a();(a,b)};assert_eq!(a.2,b.2);
  let(r,s)=region_name(&paths[0]);let meta=Index::parse(open(&paths[0]),r,s).unwrap().metadata_backing();
  println!("{pair},{},{},{},{},{},{},12,{meta},{total}",if pair%2==0{"AB"}else{"BA"},a.0,b.0,a.1,b.1,paths.len());
 }
}
