// SPDX-License-Identifier: Apache-2.0
mod read;
use read::{Index,BatchError,Error};
use read::container::{Region,HEADER_BYTES,SECTOR_BYTES,MAX_REGION_BYTES};
use std::{fs::{File,OpenOptions},io::Write,os::unix::fs::FileExt,path::{Path,PathBuf},hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,t:*mut Timespec)->i32;}
fn cpu()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
fn time(f:impl FnOnce()->(u64,usize))->(u128,u128,u64,usize){let c=cpu();let t=Instant::now();let (d,m)=f();(t.elapsed().as_nanos(),cpu()-c,d,m)}
fn digest(s:&[u8])->u64{s.iter().fold(0xcbf29ce484222325u64,|h,x|(h^u64::from(*x)).wrapping_mul(1099511628211))}
fn rn(p:&Path)->(i32,i32){let n=p.file_name().unwrap().to_str().unwrap();let q:Vec<_>=n.split('.').collect();assert_eq!(q.len(),4);assert_eq!(q[0],"r");assert_eq!(q[3],"mca");(q[1].parse().unwrap(),q[2].parse().unwrap())}
fn exact_tests(dir:&Path){
 let p=dir.join("batch-authored.mca");let mut f=OpenOptions::new().read(true).write(true).create_new(true).open(&p).unwrap();f.set_len(MAX_REGION_BYTES as u64).unwrap();
 let mut h=[0u8;HEADER_BYTES];for i in 0..1024usize{let start=if i==1023{MAX_REGION_BYTES/SECTOR_BYTES-255}else{i+2};let count=if i==1023{255}else{1};h[i*4..i*4+4].copy_from_slice(&(((start as u32)<<8)|count).to_be_bytes());let len=if i==1023{1_044_475}else{(i%255)+1};let mut b=Vec::with_capacity(len+5);b.extend_from_slice(&((len+1)as u32).to_be_bytes());b.push(3);b.extend((0..len).map(|j|(j^i)as u8));f.write_at(&b,(start*SECTOR_BYTES)as u64).unwrap();}
 f.write_all(&h).unwrap();f.sync_all().unwrap();
 let idx=Index::parse(File::open(&p).unwrap(),0,0).unwrap();
 let keys:Vec<_>=(0..1024).rev().map(|i|(i%32,i/32)).collect();
 let q=idx.read_batch(&keys,4*1024*1024).unwrap();assert_eq!(q.len(),1024);assert!(q.get(1024).is_none());
 for (i,&(x,z)) in keys.iter().enumerate(){let a=idx.read_chunk(x,z).unwrap();let b=q.get(i).unwrap();assert_eq!((a.codec,a.sector_count,a.sector_offset),(b.codec,b.sector_count,b.sector_offset));assert_eq!(a.payload,b.payload);}
 let cap=q.retained_capacity();assert!(idx.read_batch(&keys,cap).is_ok());assert!(matches!(idx.read_batch(&keys,cap-1),Err(BatchError::Budget)));
 assert!(matches!(idx.read_batch(&[(0,0),(0,0)],usize::MAX),Err(BatchError::Duplicate)));
 assert!(matches!(idx.read_batch(&[(-1,0)],usize::MAX),Err(BatchError::Read(Error::Format(read::container::Error::ForeignRegion)))));
 assert!(matches!(idx.read_batch(&vec![(0,0);1025],usize::MAX),Err(BatchError::Budget)));
 assert_eq!(idx.read_batch(&[],0).unwrap().retained_capacity(),0);
 f.write_at(b"q",(2*SECTOR_BYTES+5)as u64).unwrap();f.sync_all().unwrap();
 assert!(matches!(idx.read_batch(&keys,4*1024*1024),Err(BatchError::Read(Error::Changed))));
 drop(idx);drop(f);std::fs::remove_file(p).unwrap();
 eprintln!("PASS authored complete1024 reversed records, max255-sector payload, exact cap, duplicates/foreign/maxcount/empty/same-FD mutation");
}
fn main(){
 let args:Vec<_>=std::env::args_os().skip(1).map(PathBuf::from).collect();assert!(args.len()>=2);exact_tests(&args[0]);
 let mut inputs=vec![];
 let mut total=0usize;
 for p in &args[1..]{let(r,z)=rn(p);let b=std::fs::read(p).unwrap();let a=Region::parse(&b,r,z).unwrap();let idx=Index::parse(File::open(p).unwrap(),r,z).unwrap();let keys:Vec<_>=(0..32).flat_map(|j|(0..32).map(move|i|(r*32+i,z*32+j))).filter(|&(x,z)|a.chunk(x,z).is_ok()).collect();let batch=idx.read_batch(&keys,64*1024*1024).unwrap();
 for (i,&(x,z)) in keys.iter().enumerate(){let q=a.chunk(x,z).unwrap();let w=batch.get(i).unwrap();assert_eq!(q.payload,w.payload);assert_eq!((q.codec,q.sector_count,q.sector_offset),(w.codec,w.sector_count,w.sector_offset));}
 total+=keys.len();inputs.push((idx,keys));
 }
 eprintln!("PASS real closed files: {total} exact payloads");
 println!("count,pair,order,selected,reps,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,a_peak_owned_payload,b_peak_batch_capacity");
 for count in [1usize,4,16,64,256,1024]{
 let sets:Vec<_>=inputs.iter().map(|(i,k)|(i,&k[..k.len().min(count)])).collect();let selected:usize=sets.iter().map(|(_,k)|k.len()).sum();
 let reps=if count<=16{200}else{50};
 for pair in 0..12{
 let run_a=||time(||{let mut d=0u64;let mut peak=0;for _ in 0..reps{for (i,keys)in &sets{for &(x,z)in *keys{let c=i.read_chunk(x,z).unwrap();peak=peak.max(c.payload.capacity());d=d.rotate_left(7)^black_box(digest(&c.payload));}}}(d,peak)});
 let run_b=||time(||{let mut d=0u64;let mut peak=0;for _ in 0..reps{for(i,keys)in &sets{let b=i.read_batch(keys,64*1024*1024).unwrap();peak=peak.max(b.retained_capacity());for j in 0..b.len(){d=d.rotate_left(7)^black_box(digest(b.get(j).unwrap().payload));}}}(d,peak)});
 let(a,b)=if pair%2==0{(run_a(),run_b())}else{let b=run_b();let a=run_a();(a,b)};assert_eq!(a.2,b.2);
 println!("{count},{pair},{},{selected},{reps},{},{},{},{},{},{}",if pair%2==0{"AB"}else{"BA"},a.0,b.0,a.1,b.1,a.3,b.3);
 }
 }
}
