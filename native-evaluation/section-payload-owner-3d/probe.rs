//! Actual validated MCC1 payloads, measured host lookup and move phases.
#![allow(dead_code)]mod owner;mod workload;
use owner::*;use workload::*;use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,ns:i64}unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn lookup<const PATH:u8>(o:&PayloadOwner<'_>,m:&Map<'_>,qs:&[Block])->(u64,usize){let mut h=0xcbf29ce484222325;let mut hits=0;for &b in black_box(qs){
    let a=match PATH{0=>{let(k,i)=key_index(b);m.get(&k).map(|a|a[i])},1=>{let(k,i)=key_index(b);o.view(k).map(|v|v.cells[i])},2=>o.block_cell(b.0,b.1,b.2),_=>unreachable!()};
    h=fold(h,black_box(a));hits+=usize::from(a.is_some());} (h,hits)}
fn look(){
 println!("radius,height,resident,mode,group,order,path,queries,hits,digest,cpu_ns,wall_ns,metadata_bytes,payload_bytes");let names=["map","stamped","direct"];
 for (r,h) in CASES{let s=ShapeCase{r,h};let reg=reg();let f=s.start();let input=encoded(&reg,f);let o=init(&reg,f,&input);let m=map(&o);let mem=o.memory();
  for mode in MODES{let q=queries(s,mode);let expect=oracle(f,&q);assert_eq!(lookup::<0>(&o,&m,&q),expect);assert_eq!(lookup::<1>(&o,&m,&q),expect);assert_eq!(lookup::<2>(&o,&m,&q),expect);
   for g in 0..12{let rot=g%3;let rev=(g/3)%2!=0;let order:Vec<_>=(0..3).map(|i|if rev{(rot+3-i)%3}else{(rot+i)%3}).collect();let label:String=order.iter().map(|&p|char::from(b'A'+p as u8)).collect();
    for p in order{let c=cpu();let w=Instant::now();let res=match p{0=>lookup::<0>(&o,&m,&q),1=>lookup::<1>(&o,&m,&q),2=>lookup::<2>(&o,&m,&q),_=>unreachable!()};let wall=w.elapsed().as_nanos();let ns=cpu()-c;assert_eq!(res,expect);
     println!("{r},{h},{},{mode},{g},{label},{},{},{},{:016x},{ns},{wall},{},{}",mem.resident_payloads,names[p],q.len(),res.1,res.0,mem.metadata_bytes,mem.resident_bytes);
    }
   }
  }
 }
}
fn move_bench(){
 println!("radius,height,resident,mode,group,moves,loaded,wire_bytes,digest,begin_cpu_ns,begin_wall_ns,stage_cpu_ns,stage_wall_ns,commit_cpu_ns,commit_wall_ns,peak_retained,peak_reserved,peak_reserved_count,metadata_bytes,peak_metadata");
 for (r,h)in [(1,2),(3,8)]{let s=ShapeCase{r,h};let reg=reg();let init_frame=s.start();let input=encoded(&reg,init_frame);
  for mode in MOVES{let cases=stages(&reg,s,mode);
   for g in 0..12{let mut o=init(&reg,init_frame,&input);let mut model:std::collections::BTreeMap<_,_>=init_frame.keys().map(|k|(k,o.entry(k).unwrap())).collect();
    let(mut bc,mut bw,mut sc,mut sw,mut cc,mut cw)=(0,0,0,0,0,0);let(mut loaded,mut wire_bytes)=(0,0);let mut digest=0xcbf29ce484222325;
    for a in &cases{let c=cpu();let w=Instant::now();let t=o.begin(a.target).unwrap();bw+=w.elapsed().as_nanos();bc+=cpu()-c;assert_eq!(o.incoming(t).unwrap(),a.keys);
     let c=cpu();let w=Instant::now();for (&k,b)in a.keys.iter().zip(&a.bytes){o.stage(t,k,black_box(b.bytes())).unwrap()}sw+=w.elapsed().as_nanos();sc+=cpu()-c;
     loaded+=a.keys.len();wire_bytes+=a.bytes.iter().map(|x|x.backing_bytes()).sum::<usize>();
     for &k in &a.keys{assert_eq!(o.view_cells(k),None)}
     let c=cpu();let w=Instant::now();o.commit(t).unwrap();cw+=w.elapsed().as_nanos();cc+=cpu()-c;
     model.retain(|k,_|a.target.contains(*k));for &k in &a.keys{model.insert(k,o.entry(k).unwrap());}
     assert_eq!(o.frame(),a.target);for (k,e)in &model{let v=o.view(*k).unwrap();assert_eq!(v.stamp,*e);assert_eq!(v.cells,&raw(*k));for &x in v.cells{digest=fold(digest,Some(x))}}
    }
    let m=o.memory();println!("{r},{h},{},{mode},{g},{},{loaded},{wire_bytes},{digest:016x},{bc},{bw},{sc},{sw},{cc},{cw},{},{},{},{},{}",m.resident_payloads,cases.len(),m.peak_retained_bytes,m.peak_reserved_bytes,m.peak_reserved_payloads,m.metadata_bytes,m.peak_metadata_bytes);
   }
  }
 }
}
fn main(){if std::env::args().nth(1).as_deref()==Some("--move"){move_bench()}else{look()}}
