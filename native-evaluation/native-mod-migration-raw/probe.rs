#![allow(dead_code)]
mod base_workload;mod workload;use native_migration::*;use workload::*;use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{s:i64,n:i64}unsafe extern "C"{fn clock_gettime(c:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{s:0,n:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.s as u64*1_000_000_000+t.n as u64}
fn timed<T>(f:impl FnOnce()->T)->(T,u64,u128){let c=cpu();let t=Instant::now();let out=black_box(f());let wall=t.elapsed().as_nanos();(out,cpu()-c,wall)}
fn label(p:usize)->&'static str{if p==0{"parse"}else{"raw_codec"}}
fn main(){
 println!("case,index,mode,group,order,path,state_rows,sections,cells,successes,refusals,distinct_sum,rewritten,source_bytes,target_bytes,plan_fp,cpu_ns,wall_ns,digest");
 for c in CASES{
    let a=pack(c,false);let b=pack(c,true);let cases:Vec<_>=MODES.iter().map(|&mode|samples(&a,&b,mode)).collect();
    for (index,ix)in[(Index::Sorted,"sorted"),(Index::Direct,"direct")]{
      let p=MigrationPlan::new(&a,&b,index).unwrap();let scope=a.fingerprint();let fp=hash_info(p.identity().plan);
      for (&mode,xs)in MODES.iter().zip(&cases){
        for g in 0..12{
          let (order,tag)=if g%2==0{([0,1],"AB")}else{([1,0],"BA")};
          for q in order{let(mut ns,mut wall,mut h,mut ok,mut rewritten,mut bytes)=(0,0,0xcbf29ce484222325,0,0,0);
            for x in xs{let (z,n,w)=timed(||run(black_box(&p),scope,q,black_box(x)));ns+=n;wall+=w;let(y,s,r,b)=check(&p,x,z,h);h=y;ok+=s;rewritten+=r;bytes+=b}
            let distinct:usize=xs.iter().map(|x|x.distinct).sum();
            println!("{},{ix},{mode},{g},{tag},{},{},{},{},{},{},{distinct},{rewritten},{},{bytes},{fp},{ns},{wall},{h:016x}",c.name,label(q),p.memory().states,xs.len(),xs.len()*4096,ok,xs.len()-ok,xs.len()*8248);
          }
        }
      }
    }
 }
}
