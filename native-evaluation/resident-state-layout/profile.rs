// SPDX-License-Identifier: Apache-2.0
//! Actual current single original owner phase/requested state profiling.
//! Authored original and explicitly labelled synthetic shape workloads.
use crate::{counter::{self,M},owner::{Registry,BudgetedOwner,BudgetLimits,BudgetStats,OwnerMemory,Frame,Shape,Key,HOT_CELLS,HOT_BYTES,WIRE_BYTES},original::{OriginalSession,Center,Phase},finite,manifest::{self,Pack},crafting::{Inventory,Stack},delta::Delta,generator,controller::CellKind};
const SEED:i32=41;const WORLD:[u8;16]=*b"resident-probe01";const C:Center=Center{x:-1,layer:-2,z:-1};const FEET:[f32;3]=[8.2,16.001,12.2];
const DEMO:&str=include_str!("native-mod-manifest/samples/native-demo.nmod");
fn reg()->Registry{let mut a=crate::adapter::ORIGINAL.to_vec();a.push(crate::materials::UNSUPPORTED);Registry::new(&a).unwrap()}
fn pack()->Pack{manifest::assemble(&[DEMO]).unwrap()}
fn inventory(p:&Pack)->Inventory{let mut a=[None;8];a[0]=Some(Stack{item:p.item_by_name("native_demo:slate_chunk").unwrap(),count:8});Inventory::from_slots(p,&a).unwrap()}
fn limit(n:usize)->BudgetLimits{BudgetLimits{bytes:n*2*HOT_BYTES+3*WIRE_BYTES,slots:2*n+3,jobs:2}}
fn spawn(c:Center)->[f32;3]{
 [(19.2f32),(14-(c.layer*16).rem_euclid(32)).rem_euclid(32)as f32+0.001,(12-((c.z-1)*16).rem_euclid(32)).rem_euclid(32)as f32]
}
#[derive(Clone,Copy)]struct Dist{uniform:usize,dupes:usize,sparse:usize,dense:usize,dominant:usize}
fn dist<'a>(rows:impl Iterator<Item=&'a[u16;HOT_CELLS]>)->Dist{
 let mut all:[Option<&[u16;HOT_CELLS]>;392]=[None;392];let mut i=0;
 let mut d=Dist{uniform:0,dupes:0,sparse:0,dense:0,dominant:0};
 for c in rows{
  let mut hist=[0u16;crate::owner::codec::registry::EXTENSION_START as usize+crate::owner::codec::registry::MAX_EXTENSIONS];
  for &v in c{hist[v as usize]+=1}
  let most=*hist.iter().max().unwrap()as usize;d.dominant+=most;
  d.uniform+=usize::from(most==HOT_CELLS);
  d.sparse+=usize::from(most>=HOT_CELLS*15/16&&most!=HOT_CELLS);
  d.dense+=usize::from(most<HOT_CELLS*15/16);
  if all[..i].iter().flatten().any(|&x|x==c){d.dupes+=1}
  all[i]=Some(c);i+=1;
 }d
}
fn digest<'a>(rows:impl Iterator<Item=&'a[u16;HOT_CELLS]>)->u64{
 let mut h=0x123456789abcdef0u64;
 for a in rows{for &v in a{h=h.rotate_left(9)^u64::from(v);h=h.wrapping_mul(0x9e3779b185ebca87)}}h
}
fn emit(kind:&str,shape:usize,label:&str,base:usize,m:M,o:Option<OwnerMemory>,b:Option<BudgetStats>,d:Option<Dist>,checksum:u64){
 let (res,stage,meta,peak_meta,own_peak)=o.map(|o|(o.resident_bytes,o.staged_bytes,o.metadata_bytes,o.peak_metadata_bytes,o.peak_retained_bytes)).unwrap_or((0,0,0,0,0));
 let (budget,bpeak,slots,jobs)=b.map(|b|(b.current_bytes,b.peak_bytes,b.current_slots,b.current_jobs)).unwrap_or((0,0,0,0));
 let d=d.unwrap_or(Dist{uniform:0,dupes:0,sparse:0,dense:0,dominant:0});
 println!("{kind},{shape},{label},{},{},{},{},{},{},{res},{stage},{meta},{peak_meta},{own_peak},{budget},{bpeak},{slots},{jobs},{},{},{},{},{},{checksum:016x}",
  m.start-base,m.end-base,m.peak-base,m.peak.saturating_sub(m.start),m.n,m.requested,d.uniform,d.dupes,d.sparse,d.dense,d.dominant);
}
fn scene_emit(kind:&str,label:&str,base:usize,m:M,s:&OriginalSession<'_>){
 let d=dist(s.frame().keys().map(|k|s.view(k).unwrap().cells));
 let sha=digest(s.frame().keys().map(|k|s.view(k).unwrap().cells));
 emit(kind,18,label,base,m,Some(s.owner_memory()),Some(s.budget()),Some(d),sha)
}
fn scene(r:&Registry,editable:bool){
 let base=counter::live();let kind=if editable{"editable"}else{"original"};
 let (mut s,m)=counter::measure(||if editable{
  let d=Delta::new(generator::identity(r,SEED,WORLD).unwrap(),generator::limits(16384).unwrap()).unwrap();
  OriginalSession::new_editable(r,C,FEET,limit(18),d).unwrap()
 }else{OriginalSession::new(r,SEED as u32,C,FEET,limit(18)).unwrap()});
 scene_emit(kind,"cold-open",base,m,&s);
 let (_,m)=counter::measure(||{for _ in 0..500{s.step(0.016,0.,0.).unwrap();}s.look(0.25,0.1).unwrap();});
 scene_emit(kind,"warm-500",base,m,&s);
 for mode in ["abort","commit","far-commit"]{
  let target=if mode=="far-commit"{Center{x:1_874_999,layer:62,z:-1_874_999}}else{Center{x:C.x+1,layer:C.layer,z:C.z}};
  let (t,m)=counter::measure(||s.begin_teleport(target,spawn(target)).unwrap());scene_emit(kind,&format!("{mode}-begin"),base,m,&s);
  let mut n=0;
  loop{let (yes,m)=counter::measure(||s.stage_next(t).unwrap());if !yes{break}n+=1;scene_emit(kind,&format!("{mode}-stage-{n:02}"),base,m,&s);
   if mode=="abort"&&n==3{break}
  }
  let (_,m)=counter::measure(||if mode=="abort"{s.cancel(t).unwrap()}else{s.commit(t).unwrap()});
  scene_emit(kind,&format!("{mode}-finish"),base,m,&s);
  assert_eq!(s.phase(),Phase::Ready)
 }
 let (_,m)=counter::measure(||drop(s));emit(kind,18,"drop",base,m,None,None,None,0);
}
fn finite(r:&Registry,p:&Pack){
 let base=counter::live();let (mut s,m)=counter::measure(||finite::Session::new(p,r,SEED,WORLD,C,FEET,limit(18),generator::limits(16384).unwrap(),inventory(p)).unwrap());
 scene_emit("finite","cold-open",base,m,s.game());
 let (_,m)=counter::measure(||{for _ in 0..500{s.step(s.horizon(),0.016,0.,0.).unwrap();}});
 scene_emit("finite","warm-500",base,m,s.game());
 let target=Center{x:C.x+1,layer:C.layer,z:C.z};
 let (t,m)=counter::measure(||s.begin_teleport(s.horizon(),target,spawn(target)).unwrap());scene_emit("finite","shift-begin",base,m,s.game());
 let mut n=0;loop{let (yes,m)=counter::measure(||s.stage_next(s.horizon(),t).unwrap());if !yes{break}n+=1;scene_emit("finite",&format!("shift-stage-{n:02}"),base,m,s.game());}
 let(_,m)=counter::measure(||s.commit(s.horizon(),t).unwrap());scene_emit("finite","shift-commit",base,m,s.game());
 let(_,m)=counter::measure(||drop(s));emit("finite",18,"drop",base,m,None,None,None,0);
}
fn synth_data(k:Key,kind:&str,ids:&[u16;8],c:&mut[u16;HOT_CELLS]){
 let h=(k.x as u32).wrapping_mul(0x9e3779b1)^(k.y as u32).wrapping_mul(0x84783591)^(k.z as u32);
 for(i,v)in c.iter_mut().enumerate(){
  let mut q=h^(i as u32).wrapping_mul(0xa0761d65);q=(q^(q>>16)).wrapping_mul(0x7feb352d);q=(q^(q>>15)).wrapping_mul(0x846ca68b);q^=q>>16;
  let sparse=if q%127==0{ids[1+((q>>16)%7)as usize]}else{ids[0]};
  let dense=ids[(q%8)as usize];
  *v=match kind{"uniform"=>ids[(h%3)as usize],"sparse"=>sparse,"dense"=>dense,
   "mixed"=>if h%3==0{ids[(h%3)as usize]}else if h%3==1{sparse}else{dense},_=>unreachable!()}
 }
}
fn synth(r:&Registry,shape:Shape,kind:&str,detail:bool){
 let n=shape.count();let base=counter::live();
 let f=Frame::new(shape,-5,4,-4).unwrap();let target=Frame::new(shape,95,-91,9).unwrap();
 let ids:[u16;8]=std::array::from_fn(|i|r.parse_line(crate::adapter::ORIGINAL[i]).unwrap().raw());
 let fill=|k,c:&mut[u16;HOT_CELLS]|synth_data(k,kind,&ids,c);
 let (mut o,m)=counter::measure(||BudgetedOwner::new_original(r,f,limit(n),fill).unwrap());
 let report=|label:&str,m:M,o:&BudgetedOwner<'_>|{
  let d=dist(o.frame().keys().map(|k|o.view(k).unwrap().cells));let sha=digest(o.frame().keys().map(|k|o.view(k).unwrap().cells));
  emit(kind,n,label,base,m,Some(o.owner_memory()),Some(o.budget()),Some(d),sha)
 };
 report("cold-open",m,&o);
 let(_,m)=counter::measure(||{for _ in 0..100{for k in o.frame().keys(){std::hint::black_box(o.view(k).unwrap().cells[123]);}}});
 report("warm-view",m,&o);
 for commit in [false,true]{
  let mode=if commit{"commit"}else{"abort"};
  let (t,m)=counter::measure(||o.begin(target).unwrap());report(&format!("{mode}-begin"),m,&o);
  let mut index=0;loop{
   let incoming=o.incoming(t).unwrap();if index>=incoming.len(){break}
   let k=incoming[index];let(_,m)=counter::measure(||{let mut job=o.reserve_job(t,k).unwrap();let mut c=[0;HOT_CELLS];fill(k,&mut c);job.encode(r,&c).unwrap();o.stage(&job).unwrap();});
   index+=1;
   if detail||index==1||index%64==0||index==n{report(&format!("{mode}-stage-{index:03}"),m,&o)}
   if !commit&&index==n/2{break}
  }
  let (_,m)=counter::measure(||if commit{o.commit(t).unwrap()}else{o.cancel(t).unwrap()});report(&format!("{mode}-finish"),m,&o);
  for k in o.frame().keys(){let mut c=[0;HOT_CELLS];fill(k,&mut c);assert_eq!(o.view(k).unwrap().cells,&c)}
 }
 let(_,m)=counter::measure(||drop(o));emit(kind,n,"drop",base,m,None,None,None,0)
}
pub fn run(){
 println!("kind,sections,phase,start_live,end_live,peak_live,incremental_peak,alloc_requests,cumulative_requested,resident_payload_bytes,staged_payload_bytes,metadata_bytes,metadata_peak,owner_peak_retained,budget_current,budget_peak,slots,jobs,uniform,duplicate_exact,sparse_nonuniform,dense,dominant_cell_sum,digest");
 let base=counter::live();let (r,m)=counter::measure(reg);emit("original-registry",0,"construct",base,m,None,None,None,0);
 let (r2,m)=counter::measure(reg);emit("original-registry",0,"second-instance",base,m,None,None,None,0);
 assert_eq!(r.fingerprint(),r2.fingerprint());let(_,m)=counter::measure(||drop(r2));emit("original-registry",0,"drop-second",base,m,None,None,None,0);
 let b=counter::live();let (r0,m)=counter::measure(Registry::builtin_only);emit("builtin-registry",0,"construct",b,m,None,None,None,0);
 let (_,m)=counter::measure(||drop(r0));emit("builtin-registry",0,"drop",b,m,None,None,None,0);
 let b=counter::live();let(p,m)=counter::measure(pack);emit("sample-pack",0,"construct",b,m,None,None,None,0);
 scene(&r,false);scene(&r,true);finite(&r,&p);
 // Many original signed windows: exact full array equality, not hashes or
 // an assumption of uniform terrain. Actual original open; no physical FPS.
 for i in 0..16i32{
  let b=counter::live();let c=Center{x:if i%2==0{i*79-700}else{1_874_999-i*11},layer:-31+i*3,z:i*-53+222};
  let (s,m)=counter::measure(||OriginalSession::new(&r,(SEED+i*133)as u32,c,spawn(c),limit(18)).unwrap());scene_emit("original-distribution",&format!("seed-{i:02}"),b,m,&s);drop(s);
 }
 for (r0,h)in [(1,2),(1,8),(3,8)]{let shape=Shape::new(r0,h).unwrap();for kind in ["uniform","sparse","dense","mixed"]{synth(&r,shape,kind,shape.count()==18)}}
 drop(p);drop(r);assert_eq!(counter::live(),base);
}
