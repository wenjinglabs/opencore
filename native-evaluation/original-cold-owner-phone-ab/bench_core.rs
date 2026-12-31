// Original exact bounded one-process A/F cold owner diagnostic.
// No network, storage reads/writes, rendering or production changes.
include!("modules.rs");mod alloc;include!("source_identity.rs");
#[path="state_sha.rs"]mod sha;
use std::{ffi::c_long,time::Instant,hint::black_box,sync::atomic::{AtomicBool,Ordering},fmt::Write as FmtWrite};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
#[inline]fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
const MAX_REPORT:usize=64*1024;
static RUNNING:AtomicBool=AtomicBool::new(false);
struct Exclusive;
impl Exclusive{fn get()->Option<Self>{RUNNING.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).ok().map(|_|Self)}}
impl Drop for Exclusive{fn drop(&mut self){RUNNING.store(false,Ordering::Release)}}
#[derive(Clone,Copy,PartialEq,Eq,Debug)]enum Work{Open,ShiftCommit,ShiftCancel,Teleport}
impl Work{fn label(self)->&'static str{match self{Self::Open=>"open",Self::ShiftCommit=>"shift_commit",Self::ShiftCancel=>"shift_cancel",Self::Teleport=>"teleport_commit"}}}
#[derive(Clone,Copy)]struct Spec{case:Case,work:Work}
#[derive(Clone,Copy)]enum Profile{Quick,Full}
impl Profile{
 fn parse(x:u32)->Option<Self>{match x{1=>Some(Self::Quick),2=>Some(Self::Full),_=>None}}
 fn name(self)->&'static str{match self{Self::Quick=>"quick",Self::Full=>"full"}}
 fn pairs(self)->usize{match self{Self::Quick=>4,Self::Full=>12}}
 fn reps(self)->usize{match self{Self::Quick=>2,Self::Full=>3}}
 fn specs(self)->Vec<Spec>{
  let make=|c:usize,work:Work|Spec{case:CASES[c],work};
  match self{
   Self::Quick=>vec![make(3,Work::Open),make(0,Work::ShiftCommit),make(0,Work::ShiftCancel),make(1,Work::Open),make(1,Work::Teleport)],
   Self::Full=>{let mut specs=vec![make(3,Work::Open)];for c in 0..3{for w in [Work::Open,Work::ShiftCommit,Work::ShiftCancel,Work::Teleport]{specs.push(make(c,w))}}specs}
  }
 }
}
fn create(r:&Registry,s:Spec,path:ExperimentPath)->original::OriginalSession<'_>{
 original::OriginalSession::new_experiment(r,s.case.seed,center(s.case.center),pose(s.case),PAYLOAD,path).expect("fixed valid fixture")
}
fn run_transition(s:&mut original::OriginalSession,spec:Spec)->usize{
 let t=if spec.work==Work::Teleport{s.begin_teleport(center(spec.case.target),spawn(spec.case.target)).unwrap()}else{s.begin_shift(shift(spec.case.shift)).unwrap()};
 let mut n=0;while s.stage_next(t).unwrap(){n+=1;assert!(n<=18)}
 if spec.work==Work::ShiftCancel{s.cancel(t).unwrap()}else{s.commit(t).unwrap()}n
}
fn put_u64(out:&mut Vec<u8>,v:u64){out.extend_from_slice(&v.to_le_bytes())}
fn put_i32(out:&mut Vec<u8>,v:i32){out.extend_from_slice(&v.to_le_bytes())}
fn put_u32(out:&mut Vec<u8>,v:u32){out.extend_from_slice(&v.to_le_bytes())}
fn memory_values(b:BudgetStats,m:OwnerMemory)->[u64;18]{
 [b.current_bytes as u64,b.current_slots as u64,b.current_jobs as u64,b.peak_bytes as u64,b.peak_slots as u64,b.peak_jobs as u64,
 b.limits.bytes as u64,b.limits.slots as u64,b.limits.jobs as u64,m.resident_payloads as u64,m.staged_payloads as u64,m.resident_bytes as u64,m.staged_bytes as u64,
 m.peak_retained_bytes as u64,m.peak_reserved_payloads as u64,m.peak_reserved_bytes as u64,m.metadata_bytes as u64,m.peak_metadata_bytes as u64]
}
fn state_bytes(s:&original::OriginalSession)->Vec<u8>{
 let mut b=Vec::with_capacity(160*1024);let c=s.center();
 for x in [c.x,c.layer,c.z]{put_i32(&mut b,x)}
 put_u64(&mut b,s.revision());put_u64(&mut b,s.epoch());match s.phase(){original::Phase::Ready=>b.push(0),original::Phase::Pending{staged,total}=>{b.push(1);put_u64(&mut b,staged as u64);put_u64(&mut b,total as u64)}}
 for x in s.pose(){put_u32(&mut b,x.to_bits())}for x in s.global_position(){put_u64(&mut b,x.to_bits())}
 let v=s.counters();for n in [v.steps,v.look_requests,v.jump_requests,v.begin_requests,v.begun,v.staged,v.commits,v.cancels,v.local_teleports,v.refusals]{put_u64(&mut b,n)}
 let m=s.owner_memory();// First16 values are semantic/logical bytes and counts, independent of Rust metadata object layout. Actual metadata bytes are compared separately in preflight and every sample.
 for q in memory_values(s.budget(),m).into_iter().take(16){put_u64(&mut b,q)}put_u64(&mut b,m.limits.max_payloads as u64);put_u64(&mut b,m.limits.max_payload_bytes as u64);
 let mut n=0;for k in s.frame().keys(){
  let view=s.view(k).unwrap();let e=view.stamp;assert_eq!(e.owner_id,s.owner_id());assert_eq!(e.key,k);
  for x in [k.x,k.y,k.z,view.origin[0],view.origin[1],view.origin[2]]{put_i32(&mut b,x)}
  for x in [e.generation,e.revision,e.metadata_revision]{put_u64(&mut b,x)}
  b.push(u8::from(e.dirty));b.push(u8::from(e.pinned));put_u32(&mut b,e.payload_tag);b.extend_from_slice(&view.fingerprint);
  for &raw in view.cells{b.extend_from_slice(&raw.to_le_bytes())}n+=1;
 }
 assert_eq!(n,18);assert!(b.len()<=160*1024);b
}
fn hash(b:&[u8])->[u8;32]{let mut h=sha::Sha256::new();h.update(b);h.finish()}
fn hex(v:&[u8])->String{let mut s=String::with_capacity(v.len()*2);for x in v{write!(&mut s,"{x:02x}").unwrap()}s}
fn hash_wires(w:&[(Key,Box<[u8]>)])->[u8;32]{let mut h=sha::Sha256::new();for(k,b)in w{
 for n in [k.x,k.y,k.z]{h.update(&n.to_le_bytes())}h.update(&(b.len()as u64).to_le_bytes());h.update(b)
 }h.finish()}
#[derive(Debug)]struct Oracle{
 digest:[u8;32],wire_sha:[u8;32],wire_count:usize,scope_wires:usize,scope_wire_bytes:usize,oracle_wire_bytes:usize,
 budget:BudgetStats,memory:OwnerMemory,sections:usize,state_len:usize,
}
fn capture_once(r:&Registry,spec:Spec,path:ExperimentPath)->(Vec<u8>,Vec<(Key,Box<[u8]>)>,BudgetStats,OwnerMemory,usize){
 owner::experiment_begin_capture();
 let mut s=create(r,spec,path);
 let n=if spec.work==Work::Open{18}else{run_transition(&mut s,spec)};
 let state=state_bytes(&s);let b=s.budget();let m=s.owner_memory();drop(s);
 let wires=owner::experiment_end_capture();assert_eq!(wires.len(),if spec.work==Work::Open{18}else{18+n});
 (state,wires,b,m,n)
}
fn preflight(r:&Registry,spec:Spec)->Oracle{
 let(a,aw,ab,am,an)=capture_once(r,spec,ExperimentPath::A);
 let(f,fw,fb,fm,fn_)=capture_once(r,spec,ExperimentPath::F);
 assert_eq!(a,f,"whole exact state");assert_eq!(aw,fw,"whole actual wire");assert_eq!((ab,am,an),(fb,fm,fn_));
 let scope_wires=if spec.work==Work::Open{&aw[..]}else{&aw[18..]};
 Oracle{digest:hash(&a),wire_sha:hash_wires(&aw),wire_count:aw.len(),scope_wires:scope_wires.len(),scope_wire_bytes:scope_wires.iter().map(|(_,b)|b.len()).sum(),oracle_wire_bytes:aw.iter().map(|(_,b)|b.len()).sum(),budget:ab,memory:am,sections:an,state_len:a.len()}
}
#[derive(Default,Clone,Copy)]struct Sample{
 cpu:u64,wall:u64,sections:usize,heap:alloc::Counter,base:usize
}
fn sample(r:&Registry,spec:Spec,path:ExperimentPath,reps:usize,expected:&Oracle)->Sample{
 let mut out=Sample::default();
 for _ in 0..reps{
  alloc::start();
  let (s,n,t,w,base)=if spec.work==Work::Open{
   let t=cpu();let w=Instant::now();let s=create(black_box(r),spec,path);(s,18,t,w,0)
  }else{
   let mut s=create(r,spec,path);alloc::phase();let base=alloc::read().live;
   let t=cpu();let w=Instant::now();let n=run_transition(&mut s,spec);(s,n,t,w,base)
  };
  black_box(&s);out.cpu+=cpu()-t;out.wall+=w.elapsed().as_nanos()as u64;
  let live=alloc::read();out.heap.allocs+=live.allocs;out.heap.reallocs+=live.reallocs;out.heap.cumulative+=live.cumulative;out.heap.peak=out.heap.peak.max(live.peak);out.heap.live=out.heap.live.max(live.live);out.base=out.base.max(base);
  assert_eq!(n,expected.sections);assert_eq!(hash(&state_bytes(&s)),expected.digest);assert_eq!(s.budget(),expected.budget);assert_eq!(s.owner_memory(),expected.memory);
  out.sections+=n;drop(s);alloc::stop();
 }
 out
}
fn put_oracle(out:&mut String,r:&Registry,s:Spec,o:&Oracle){
 let pose_bits=pose(s.case).map(f32::to_bits);
 write!(out,"{{\"id\":\"{}_{}\",\"seed\":{},\"center\":{:?},\"shift\":{:?},\"teleport_target\":{:?},\"initial_pose_bits\":{:?},\"registry_variant\":\"{}\",\"registry_fingerprint\":\"{}\",\"oracle_ok\":true,\"exact_wire_count\":{},\"oracle_wire_sha256\":\"{}\",\"oracle_state_sha256\":\"{}\",\"oracle_state_bytes\":{},\"oracle_wire_bytes\":{},\"oracle_two_result_logical_bytes\":{},\"sections_per_operation\":{},\"named_requested_backing\":{{\"scope_wire_count\":{},\"cumulative_encoded_wire_bytes_both\":{},\"cumulative_a_duplicate_checked_wire_bytes\":{},\"cumulative_f_duplicate_checked_wire_bytes\":0,\"cumulative_hot_box_bytes_both\":{}}},\"owner_memory\":{{",s.case.label,s.work.label(),s.case.seed,s.case.center,s.case.shift,s.case.target,pose_bits,if s.case.extra{"shifted_synthetic_ids"}else{"production_authored"},hex(&r.fingerprint()),o.wire_count,hex(&o.wire_sha),hex(&o.digest),o.state_len,o.oracle_wire_bytes,2*(o.state_len+o.oracle_wire_bytes),o.sections,o.scope_wires,o.scope_wire_bytes,o.scope_wire_bytes,o.sections*HOT_BYTES).unwrap();
 let names=["current_bytes","current_slots","current_jobs","peak_bytes","peak_slots","peak_jobs","limit_bytes","limit_slots","limit_jobs","resident_payloads","staged_payloads","resident_bytes","staged_bytes","peak_retained_bytes","peak_reserved_payloads","peak_reserved_bytes","metadata_bytes","peak_metadata_bytes"];
 for(i,(name,value))in names.into_iter().zip(memory_values(o.budget,o.memory)).enumerate(){if i>0{out.push(',')}write!(out,"\"{name}\":{value}").unwrap();}
 write!(out,",\"owner_limit_payloads\":{},\"owner_limit_payload_bytes\":{}}},",o.memory.limits.max_payloads,o.memory.limits.max_payload_bytes).unwrap();
}
fn report_inner(profile:Profile)->String{
 let run=Instant::now();let mut out=String::with_capacity(32*1024);let specs=profile.specs();let r=registry(true);let ui=registry(false);
 let(mode,clock)=if cfg!(alloc_probe){("allocation_only","none_requested_backing_only")}else{("timed","thread_cpu_ns_and_monotonic_wall_ns")};
 write!(&mut out,"{{\"report_schema_version\":1,\"scope\":\"original_read_only_cold_owner_ab\",\"source_identity\":\"{}\",\"arch\":\"{}\",\"os\":\"{}\",\"profile\":\"{}\",\"mode\":\"{}\",\"scope_policy\":\"one_shared_engine_exclusive_sequential\",\"clock\":\"{}\",\"baseline_scene_source\":\"c36ca8cebf8d2197cd57a5f37976d36837268647c9c564a0d4942e6bab43006f\",\"composed_recipe\":\"b68e9785e120a588000f839ab76a0f51b2806c7a717901fc39652352f288127b\",\"affinity_policy\":\"caller_os_not_set_by_bench\",\"owner_open_scope\":\"warm_process_new_resident_owner\",\"transition_scope\":\"prepared_owner_then_complete_begin_stage_commit_or_cancel\",\"thermal_start\":null,\"thermal_end\":null,\"workloads\":[",SOURCE_IDENTITY,std::env::consts::ARCH,std::env::consts::OS,profile.name(),mode,clock).unwrap();
 for(i,spec)in specs.iter().copied().enumerate(){
  if i!=0{out.push(',')}let r=if spec.case.extra{&r}else{&ui};
  let oracle=preflight(r,spec);put_oracle(&mut out,r,spec,&oracle);
  #[cfg(alloc_probe)]{
   let a=sample(r,spec,ExperimentPath::A,1,&oracle);let f=sample(r,spec,ExperimentPath::F,1,&oracle);
   assert_eq!(a.sections,f.sections);
   out.push_str("\"allocation\":{");for (i,(name,x))in [("a",a),("f",f)].into_iter().enumerate(){if i>0{out.push(',')}write!(&mut out,"\"{name}\":{{\"allocs\":{},\"reallocs\":{},\"cumulative_requested_bytes\":{},\"peak_requested_bytes\":{},\"begin_live_requested_bytes\":{},\"end_live_requested_bytes\":{}}}",x.heap.allocs,x.heap.reallocs,x.heap.cumulative,x.heap.peak,x.base,x.heap.live).unwrap()}out.push_str("}}");
  }
  #[cfg(not(alloc_probe))]{
   // Preflight + symmetric one warm operation each; all owner instances
   // destroyed before another begins. Timed open is cold resident owner,
   // not process cold start; transitions have identical warm initial owner.
   sample(r,spec,ExperimentPath::A,1,&oracle);sample(r,spec,ExperimentPath::F,1,&oracle);
   write!(&mut out,"\"operations_per_sample\":{},\"pairs\":[",profile.reps()).unwrap();
   for j in 0..profile.pairs(){
    if j!=0{out.push(',')}
    let(a,f,order)=if j%2==0{(sample(r,spec,ExperimentPath::A,profile.reps(),&oracle),sample(r,spec,ExperimentPath::F,profile.reps(),&oracle),"AF")}else{let f=sample(r,spec,ExperimentPath::F,profile.reps(),&oracle);(sample(r,spec,ExperimentPath::A,profile.reps(),&oracle),f,"FA")};
    assert_eq!(a.sections,f.sections);assert!(a.cpu>0&&f.cpu>0&&a.wall>0&&f.wall>0);
    write!(&mut out,"{{\"order\":\"{order}\",\"a_cpu_ns\":{},\"f_cpu_ns\":{},\"a_wall_ns\":{},\"f_wall_ns\":{},\"sections\":{}}}",a.cpu,f.cpu,a.wall,f.wall,a.sections).unwrap();
   }out.push_str("]}");
  }
 }
 write!(&mut out,"],\"elapsed_wall_ms\":{},\"report_valid\":true,\"rendered_frames\":0,\"network\":false}}",run.elapsed().as_millis()).unwrap();
 assert!(out.len()<=MAX_REPORT);out
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]enum RunError{InvalidProfile,Busy,Failed,Capacity}
fn run_report(profile:u32)->Result<String,RunError>{
 let p=Profile::parse(profile).ok_or(RunError::InvalidProfile)?;let _exclusive=Exclusive::get().ok_or(RunError::Busy)?;
 match std::panic::catch_unwind(||report_inner(p)){Ok(x)=>Ok(x),Err(_)=>{alloc::abort();owner::experiment_reset_capture();Err(RunError::Failed)}}
}
