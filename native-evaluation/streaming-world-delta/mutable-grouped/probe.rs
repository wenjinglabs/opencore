//! Uninstrumented matched direct/prepared SWD1 mutation comparisons.
#![allow(dead_code)]
mod delta;mod workload;
use delta::{Delta,MutableGrouped,Limits,Error};
use workload::{CASES,Case,Store,Mem,Scenario,Work,scenario,setup,work,verify,id,base,records};
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(kind:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.nsec as u64}
struct Run{cpu:u64,wall:u128,work:Work,before:Mem,after:Mem,final_digest:u64,wire_crc:u32,wire_len:usize}
fn run<S:Store>(c:Case,s:&Scenario,oracle:&[u8])->Run{
    let mut d:S=setup(s);let before=d.memory();
    let c0=cpu();let t=Instant::now();let w=work(black_box(&mut d),c,s);let wall=t.elapsed().as_nanos();let cp=cpu()-c0;
    let after=d.memory();let (digest,wire)=verify(&d,s);assert_eq!(wire,oracle);
    let crc=u32::from_le_bytes(wire[wire.len()-4..].try_into().unwrap());
    Run{cpu:cp,wall,work:w,before,after,final_digest:digest,wire_crc:crc,wire_len:wire.len()}
}
fn main(){
    if std::env::args().nth(1).as_deref()==Some("--caps"){
        println!("distribution,cap_bytes,path,accepted_entries,backing_bytes,revision,encode_status");
        for m in [1,8,128]{
            let keys=records(m);
            for cap in [4096,16384,65536,131072,262144]{
                cap_run::<Delta>("flat",m,cap,&keys);cap_run::<MutableGrouped>("grouped",m,cap,&keys);
            }
        }return
    }
    println!("case,pair,order,path,initial_entries,operations,changes,noops,rejects,reads,work_digest,final_digest,wire_len,wire_crc,wall_ns,cpu_ns,initial_backing,final_backing,final_entries,final_meta_bytes,final_local_bytes,final_local_capacity,final_section_capacity");
    for c in CASES{
        let s=scenario(c);let mut oracle:Delta=setup(&s);let expected=work(&mut oracle,c,&s);let (_,wire)=verify(&oracle,&s);
        let mut grouped:MutableGrouped=setup(&s);assert_eq!(work(&mut grouped,c,&s),expected);assert_eq!(verify(&grouped,&s).1,wire);
        for pair in 0..12{
            let (a,b)=if pair%2==0{(run::<Delta>(c,&s,&wire),run::<MutableGrouped>(c,&s,&wire))}
                else{let b=run::<MutableGrouped>(c,&s,&wire);(run::<Delta>(c,&s,&wire),b)};
            assert_eq!(a.work,b.work);assert_eq!(a.work,expected);assert_eq!(a.final_digest,b.final_digest);assert_eq!(a.wire_crc,b.wire_crc);
            for (p,r)in [("flat",a),("grouped",b)]{
                println!("{},{},{},{},{},{},{},{},{},{},{:016x},{:016x},{},{:08x},{},{},{},{},{},{},{},{},{}",
                    c.label,pair,if pair%2==0{"AB"}else{"BA"},p,s.initial.len(),r.work.operations,s.changes,s.noops,s.rejects,s.reads,
                    r.work.digest,r.final_digest,r.wire_len,r.wire_crc,r.wall,r.cpu,r.before.bytes,r.after.bytes,r.after.entries,r.after.metadata,r.after.local,r.after.local_capacity,r.after.section_capacity);
            }
        }eprintln!("completed {}",c.label);
    }
}
fn cap_run<S:Store>(name:&str,m:usize,cap:usize,keys:&[delta::Key]){
    let mut d=S::new(Limits{entries:delta::MAX_ENTRIES,peak_backing:cap});let mut accepted=0;
    for &key in keys{
        let b=base(id(),key);let before=d.memory();let rev=d.rev();
        match d.edit(rev,key,b,(b+1)%8,false){
            Ok(true)=>accepted+=1,
            Err(Error::Budget)=>{assert_eq!(d.memory(),before);assert_eq!(d.rev(),rev);break},
            x=>panic!("unexpected cap edit {x:?}"),
        }
    }
    let entries=d.entries();assert_eq!(entries.len(),accepted);
    for (e,&key)in entries.iter().zip(&keys[..accepted]){
        assert_eq!(e.key,key);let b=base(id(),key);assert_eq!((e.base,e.value),(b,(b+1)%8));
    }
    assert_eq!(d.rev(),accepted as u64+1);assert!(d.bytes()<=cap);
    let enc=match d.encode(){Ok(_)=>"ok",Err(Error::Budget)=>"budget",_=>panic!("encode")};
    println!("{},{},{},{},{},{},{}",m,cap,name,accepted,d.bytes(),d.rev(),enc);
}
