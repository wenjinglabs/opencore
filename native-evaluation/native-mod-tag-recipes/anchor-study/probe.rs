#![allow(dead_code)]
mod workload;use tag_recipes::*;use workload::*;use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{s:i64,n:i64}unsafe extern "C"{fn clock_gettime(c:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{s:0,n:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.s as u64*1_000_000_000+t.n as u64}
fn timed<T>(f:impl FnOnce()->T)->(T,u64,u128){let c=cpu();let t=Instant::now();let x=black_box(f());let w=t.elapsed().as_nanos();(x,cpu()-c,w)}
struct Single<'a,'p>(&'a CompactAlternatives<'p>);impl Lookup for Single<'_,'_>{fn lookup(&self,q:Input<'_>,path:MatchPath)->Result<Option<Match<'_>>,Error>{assert_eq!(path,MatchPath::Indexed);self.0.match_input_single_bound(q)}}
const LABEL:[&str;5]=["min_double","min_single","collision_double","collision_single","expanded"];
fn order5(g:usize)->[usize;5]{let r=g%5;std::array::from_fn(|i|if g<5{(i+r)%5}else{(4-i+r)%5})}
fn order3(g:usize)->[usize;3]{[[0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]][g%6]}
fn label_order(order:&[usize])->String{order.iter().map(|i|(b'A'+*i as u8)as char).collect()}
fn main(){let mode=std::env::args().nth(1).unwrap_or_else(||"lookup".into());match mode.as_str(){"lookup"=>lookup(),"build"=>build(),_=>panic!()}}
fn lookup(){
 println!("case,mode,group,order,path,logical_count,expanded_count,queries,hits,digest,authority_fp,logical_fp,retained_requested,anchor_entries,buckets,largest_bucket,squared_bucket_entries,potential_occurrences,changed_anchors,cpu_ns,wall_ns");
 for c in CASES{let s=setup(c);let base=s.with_docs(|p,e,d|compile_compact_alternatives(p,e,d,IndexPolicy::Indexed).unwrap());let(cand,proof)=s.with_docs(|p,e,d|compile_collision_aware(p,e,d).unwrap());let expanded=s.with_docs(|p,e,d|compile_expanded_alternatives(p,e,d,IndexPolicy::Indexed).unwrap());let a=base.anchor_profile().unwrap();let b=cand.anchor_profile().unwrap();assert_eq!(proof.original,a);assert_eq!(proof.selected,b);assert_eq!(base.fingerprint(),cand.fingerprint());assert_eq!(base.fingerprint(),expanded.fingerprint());assert_eq!(base.logical_fingerprint(),cand.logical_fingerprint());assert_eq!(base.logical_fingerprint(),expanded.logical_fingerprint());
   let authority=fingerprint_hex(base.fingerprint());let logical=fingerprint_hex(base.logical_fingerprint());
   let memories=[base.memory().retained_backing(),base.memory().retained_backing(),cand.memory().retained_backing(),cand.memory().retained_backing(),expanded.memory().retained_backing()];let profiles=[a,a,b,b,AnchorProfile::default()];
   assert!(b.entries<=expanded.len());assert!(proof.potential_occurrences<=9*expanded.len());
   for mode in ["local","mixed"]{let qs=queries(&s,QUERIES,mode);let want=expected(&qs);
    let exec=|p:usize|match p{0=>execute(black_box(&base),black_box(&qs),MatchPath::Indexed),1=>execute(&Single(black_box(&base)),black_box(&qs),MatchPath::Indexed),2=>execute(black_box(&cand),black_box(&qs),MatchPath::Indexed),3=>execute(&Single(black_box(&cand)),black_box(&qs),MatchPath::Indexed),4=>execute(black_box(&expanded),black_box(&qs),MatchPath::Indexed),_=>unreachable!()};
    for p in 0..5{assert_eq!(exec(p),want)}
    for g in 0..10{let order=order5(g);let label=label_order(&order);for p in order{let(out,ns,w)=timed(||exec(p));assert_eq!(out,want);let v=profiles[p];
      println!("{},{mode},{g},{label},{},{},{},{},{},{:016x},{authority},{logical},{},{},{},{},{},{},{},{ns},{w}",c.name,LABEL[p],base.len(),expanded.len(),qs.len(),out.0,out.1,memories[p],v.entries,v.buckets,v.largest_bucket,v.squared_bucket_entries,proof.potential_occurrences,proof.changed_anchors);
    }}
   }
 }
}
const BL:[&str;3]=["min","collision","expanded"];
fn build(){
 println!("case,group,order,path,logical_count,expanded_count,authority_fp,logical_fp,retained_requested,anchor_entries,buckets,largest_bucket,squared_bucket_entries,potential_occurrences,changed_anchors,cpu_ns,wall_ns");
 for c in CASES{let s=setup(c);let q=s.with_docs(|p,e,d|compile_collision_aware(p,e,d).unwrap());let a=q.0.len();let e=q.0.expanded_count();let authority=fingerprint_hex(q.0.fingerprint());let logical=fingerprint_hex(q.0.logical_fingerprint());let proof=q.1;drop(q);
    s.with_docs(|p,exact,d|{for g in 0..12{let order=order3(g);let label=label_order(&order);for i in order{
       let (mem,profile,ns,w)=match i{
         0=>{let(z,ns,w)=timed(||compile_compact_alternatives(p,exact,d,IndexPolicy::Indexed).unwrap());assert_eq!(z.len(),a);assert_eq!(fingerprint_hex(z.fingerprint()),authority);assert_eq!(fingerprint_hex(z.logical_fingerprint()),logical);(z.memory(),z.anchor_profile().unwrap(),ns,w)},
         1=>{let((z,r),ns,w)=timed(||compile_collision_aware(p,exact,d).unwrap());assert_eq!(z.len(),a);assert_eq!(fingerprint_hex(z.fingerprint()),authority);assert_eq!(fingerprint_hex(z.logical_fingerprint()),logical);assert_eq!(r,proof);(z.memory(),r.selected,ns,w)},
         2=>{let(z,ns,w)=timed(||compile_expanded_alternatives(p,exact,d,IndexPolicy::Indexed).unwrap());assert_eq!(z.len(),e);assert_eq!(fingerprint_hex(z.fingerprint()),authority);assert_eq!(fingerprint_hex(z.logical_fingerprint()),logical);(z.memory(),AnchorProfile::default(),ns,w)},
         _=>unreachable!()
       };
       println!("{},{g},{label},{},{a},{e},{authority},{logical},{},{},{},{},{},{},{},{ns},{w}",c.name,BL[i],mem.retained_backing(),profile.entries,profile.buckets,profile.largest_bucket,profile.squared_bucket_entries,proof.potential_occurrences,proof.changed_anchors);
    }}});
 }
}
