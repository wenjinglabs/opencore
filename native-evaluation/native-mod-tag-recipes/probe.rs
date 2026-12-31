#![allow(dead_code)]
mod workload;use tag_recipes::*;use workload::*;use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{s:i64,n:i64}unsafe extern "C"{fn clock_gettime(c:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{s:0,n:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.s as u64*1_000_000_000+t.n as u64}
fn timed<T>(f:impl FnOnce()->T)->(T,u64,u128){let c=cpu();let t=Instant::now();let x=black_box(f());let w=t.elapsed().as_nanos();(x,cpu()-c,w)}
fn label(p:usize)->&'static str{if p==0{"expanded"}else{"compact"}}
fn main(){
 let op=std::env::args().nth(1).unwrap_or_else(||"lookup".into());match op.as_str(){"lookup"=>lookup(),"build"=>build(),_=>panic!()}
}
fn lookup(){
 println!("case,mode,match_path,group,order,path,logical_count,expanded_count,queries,hits,digest,authority_fp,logical_fp,retained_requested,cpu_ns,wall_ns");
 for c in CASES{let s=setup(c);let both=s.with_docs(|p,e,d|compile_alternatives(p,e,d,IndexPolicy::Indexed).unwrap());let a=&both.expanded;let b=&both.compact;assert_eq!(a.fingerprint(),b.fingerprint());assert_eq!(a.logical_fingerprint(),b.logical_fingerprint());let authority=fingerprint_hex(a.fingerprint());let logical=fingerprint_hex(a.logical_fingerprint());
   for mode in ["local","mixed"]{let qs=queries(&s,QUERIES,mode);let want=expected(&qs);
    for (match_path,m) in[(MatchPath::Scan,"scan"),(MatchPath::Indexed,"indexed")]{assert_eq!(execute(a,&qs,match_path),want);assert_eq!(execute(b,&qs,match_path),want);
      for g in 0..12{let(order,tag)=if g%2==0{([0,1],"AB")}else{([1,0],"BA")};for p in order{
        let(out,ns,w)=timed(||if p==0{execute(black_box(a),black_box(&qs),match_path)}else{execute(black_box(b),black_box(&qs),match_path)});assert_eq!(out,want);
        let mem=if p==0{a.memory()}else{b.memory()};println!("{},{mode},{m},{g},{tag},{},{},{},{},{},{:016x},{authority},{logical},{},{ns},{w}",c.name,label(p),b.len(),a.len(),qs.len(),out.0,out.1,mem.retained_backing());
      }}
    }
   }
 }
}
fn build(){
 println!("case,group,order,path,logical_count,expanded_count,authority_fp,logical_fp,retained_requested,cpu_ns,wall_ns");
 for c in CASES{let s=setup(c);let x=s.with_docs(|p,e,d|compile_alternatives(p,e,d,IndexPolicy::Indexed).unwrap());let authority=fingerprint_hex(x.expanded.fingerprint());let logical=fingerprint_hex(x.expanded.logical_fingerprint());let(a,b)=(x.expanded.len(),x.compact.len());drop(x);
    s.with_docs(|p,e,d|{for g in 0..12{let(order,tag)=if g%2==0{([0,1],"AB")}else{([1,0],"BA")};for q in order{
       let (mem,ns,w)=if q==0{let(z,ns,w)=timed(||compile_expanded_alternatives(p,e,d,IndexPolicy::Indexed).unwrap());assert_eq!(fingerprint_hex(z.fingerprint()),authority);assert_eq!(fingerprint_hex(z.logical_fingerprint()),logical);assert_eq!(z.len(),a);(z.memory(),ns,w)}else{let(z,ns,w)=timed(||compile_compact_alternatives(p,e,d,IndexPolicy::Indexed).unwrap());assert_eq!(fingerprint_hex(z.fingerprint()),authority);assert_eq!(fingerprint_hex(z.logical_fingerprint()),logical);assert_eq!(z.len(),b);(z.memory(),ns,w)};
       println!("{},{g},{tag},{},{b},{a},{authority},{logical},{},{ns},{w}",c.name,label(q),mem.retained_backing());
    }}});
 }
}
