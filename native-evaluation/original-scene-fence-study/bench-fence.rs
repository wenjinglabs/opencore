// Equal actual complete path: sync proof vs one in-flight fenced proof,
// unchanged final default transfer/swap. Test snapshots outside timing.
include!("modules-copy.rs");include!("egl_helpers.rs");include!("fixture-copy.rs");include!("capture-copy.rs");include!("pbuffer.rs");
use presenter::{FencePoll,MAX_FENCE_WAIT_NS,Receipt};
use service::FenceScene;
use std::{hint::black_box,time::{Instant,Duration}};
#[repr(C)]struct Ts{s:i64,n:i64}unsafe extern "C"{fn clock_gettime(c:i32,p:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{s:0,n:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.s as u64*1_000_000_000+t.n as u64}
fn create_fence<'r>(r:&'r Registry,ctx:&CopyContext,s:Surface,cache:usize)->FenceScene<'r>{FenceScene::new(r,41,Center{x:0,layer:0,z:0},initial(),PAYLOAD,s,budget(s,cache),ctx).unwrap()}
fn fold(h:u64,x:u64)->u64{(h^x).wrapping_mul(0x100000001b3)}
#[inline(never)]fn independent_work(seed:u64,n:usize)->u64{let mut h=black_box(seed);for i in 0..n{h=h.wrapping_mul(6364136223846793005).wrapping_add((i as u64)^0x9e3779b97f4a7c15);h^=h>>19;}black_box(h)}
const REPS:usize=6;
#[derive(Default,Clone)]struct Sample{
 total_cpu:u64,total_wall:u128,submit_cpu:u64,submit_wall:u128,work_cpu:u64,work_wall:u128,wait_cpu:u64,wait_wall:u128,transfer_cpu:u64,transfer_wall:u128,complete_wall:u128,pending_wall:u128,
 polls:u64,timeouts:u64,swaps:u64,complete:u64,work_digest:u64,receipt_digest:u64,
 receipts:[Option<Receipt>;REPS],
}
fn stamp()->(u64,Instant){(cpu(),Instant::now())}
fn elapsed(t:(u64,Instant))->(u64,u128){(cpu()-t.0,t.1.elapsed().as_nanos())}
fn receipt_hash(mut h:u64,r:Receipt)->u64{for x in [r.sequence,r.owner_epoch,r.scene_revision,r.mode as u64,r.sections as u64,r.draws as u64,r.hits as u64,r.rebuilds as u64,r.upload_bytes as u64]{h=fold(h,x)}h}
fn same_receipt(a:Receipt,b:Receipt){assert_eq!(receipt_hash(0x1234567889,a),receipt_hash(0x1234567889,b));assert_eq!(a.sequence,b.sequence);assert_eq!(a.owner_epoch,b.owner_epoch);assert_eq!(a.scene_revision,b.scene_revision);assert_eq!(a.mode,b.mode);assert_eq!(a.sections,b.sections);assert_eq!(a.draws,b.draws);assert_eq!(a.hits,b.hits);assert_eq!(a.rebuilds,b.rebuilds);assert_eq!(a.upload_bytes,b.upload_bytes);}
fn sync_run(a:&mut SceneService<'_>,route:&mut presenter::DefaultSurface,ctx:&CopyContext,n:usize,seed:u64)->Sample{
 let mut q=Sample{work_digest:0xcbf29ce484222325,receipt_digest:0xcbf29ce484222325,..Default::default()};let all=stamp();let sc=route.counters().completed;let rc=a.counters().1.complete;
 for i in 0..REPS{
   let t=stamp();let receipt=black_box(a.draw().unwrap());let(c,w)=elapsed(t);q.submit_cpu+=c;q.submit_wall+=w;q.complete_wall+=w;
   let t=stamp();q.work_digest=fold(q.work_digest,independent_work(seed ^ i as u64,n));let(c,w)=elapsed(t);q.work_cpu+=c;q.work_wall+=w;
   // Same measurement phase boundaries; synchronous path already has
   // actual GPU completion proof, no pending fence.
   let t=stamp();let(c,w)=elapsed(t);q.wait_cpu+=c;q.wait_wall+=w;
   let t=stamp();let ft=a.front_copy_token(ctx).unwrap();let token=route.token();let swap=black_box(a.present_default(ctx,ft,route,token).unwrap());let(c,w)=elapsed(t);q.transfer_cpu+=c;q.transfer_wall+=w;assert_eq!(swap.source,receipt);
   q.receipts[i]=Some(receipt);q.receipt_digest=receipt_hash(q.receipt_digest,receipt);
 }
 let(c,w)=elapsed(all);q.total_cpu=c;q.total_wall=w;q.swaps=route.counters().completed-sc;q.complete=a.counters().1.complete-rc;assert_eq!(q.swaps,REPS as u64);assert_eq!(q.complete,REPS as u64);q
}
fn fence_run(b:&mut FenceScene<'_>,ctx:&CopyContext,n:usize,seed:u64)->Sample{
 let mut q=Sample{work_digest:0xcbf29ce484222325,receipt_digest:0xcbf29ce484222325,..Default::default()};let all=stamp();let prior=b.counters();let sc=b.swap_counters().completed;let rc=b.render_counters().complete;
 for i in 0..REPS{
   let t=stamp();let ticket=black_box(b.submit(ctx).unwrap());let(c,w)=elapsed(t);q.submit_cpu+=c;q.submit_wall+=w;let pending=Instant::now();
   let work=stamp();q.work_digest=fold(q.work_digest,independent_work(seed ^ i as u64,n));let(c,w)=elapsed(work);q.work_cpu+=c;q.work_wall+=w;
   let wait=stamp();let deadline=Instant::now()+Duration::from_secs(10);
   let receipt=loop{assert!(Instant::now()<deadline);match black_box(b.poll(ctx,ticket,MAX_FENCE_WAIT_NS).unwrap()){FencePoll::Pending=>std::thread::sleep(Duration::from_micros(100)),FencePoll::Complete(r)=>break r,FencePoll::Discarded=>panic!("unexpected stale")}};
   let(c,w)=elapsed(wait);q.wait_cpu+=c;q.wait_wall+=w;q.complete_wall+=t.1.elapsed().as_nanos();q.pending_wall+=pending.elapsed().as_nanos();
   let x=stamp();let swap=black_box(b.present(ctx).unwrap());let(c,w)=elapsed(x);q.transfer_cpu+=c;q.transfer_wall+=w;assert_eq!(swap.source,receipt);
   q.receipts[i]=Some(receipt);q.receipt_digest=receipt_hash(q.receipt_digest,receipt);
 }
 let(c,w)=elapsed(all);q.total_cpu=c;q.total_wall=w;let end=b.counters();q.polls=end.polls-prior.polls;q.timeouts=end.timeouts-prior.timeouts;q.swaps=b.swap_counters().completed-sc;q.complete=b.render_counters().complete-rc;assert_eq!(q.swaps,REPS as u64);assert_eq!(q.complete,REPS as u64);assert_eq!(end.submitted-prior.submitted,REPS as u64);assert_eq!(end.completed-prior.completed,REPS as u64);assert_eq!(q.polls,q.timeouts+REPS as u64);q
}
fn hash_bytes(p:&Pixels)->u64{p.color.iter().chain(&p.depth).fold(0xcbf29ce484222325,|h,&x|fold(h,x as u64))}
fn capture(a:&mut SceneService<'_>,route:&mut presenter::DefaultSurface,b:&mut FenceScene<'_>,ctx:&CopyContext,cap:&Capture)->u64{
 let t=cap.read(a.front_handles().unwrap());let z=cap.read(b.front_handles().unwrap());same(&t,&z);
 route.capture_color_for_test();b.capture_color_for_test();let f=a.front_copy_token(ctx).unwrap();let token=route.token();let sa=a.present_default(ctx,f,route,token).unwrap();let sb=b.present(ctx).unwrap();same_receipt(sa.source,sb.source);assert_eq!(route.take_preswap_color().unwrap(),t.color);assert_eq!(b.take_preswap_color().unwrap(),z.color);same(&t,&cap.read(a.front_handles().unwrap()));same(&z,&cap.read(b.front_handles().unwrap()));hash_bytes(&t)
}
fn main(){
 let r=fixtures::registry(false);
 println!("width,height,mode,work_ops,group,order,path,frames,total_cpu_ns,total_wall_ns,submit_cpu_ns,submit_wall_ns,work_cpu_ns,work_wall_ns,wait_cpu_ns,wait_wall_ns,transfer_cpu_ns,transfer_wall_ns,submit_complete_wall_ns,pending_wall_ns,polls,timeouts,completed,swaps,attachment_bytes,gate_inline_bytes,work_digest,receipt_digest,rgba_d24_digest");
 for sz in [Surface{width:160,height:120},Surface{width:512,height:512}]{let p=Pbuffer::new(sz,RGBA8).unwrap();let ctx=CopyContext::new().unwrap();let cap=Capture::new(sz);
  for cache in [0,1024*1024]{let mode=if cache==0{"diagnostic"}else{"float_cache"};let mut a=create(&r,&ctx,sz,cache);let mut ar=a.acquire_default_surface(&ctx,sz).unwrap();let mut b=create_fence(&r,&ctx,sz,cache);
    let w1=a.draw().unwrap();let t=b.submit(&ctx).unwrap();let w2=loop{match b.poll(&ctx,t,MAX_FENCE_WAIT_NS).unwrap(){FencePoll::Pending=>std::thread::sleep(Duration::from_micros(100)),FencePoll::Complete(r)=>break r,_=>panic!()}};same_receipt(w1,w2);let _=capture(&mut a,&mut ar,&mut b,&ctx,&cap);
    for ops in [0,65536]{for g in 0..8{let order=if g%2==0{[0,1]}else{[1,0]};let tag=if g%2==0{"AB"}else{"BA"};
      // Same actual camera revision update before each pair, excluded.
      let look=(g as f32)*0.004-0.015;a.look(look,0.001).unwrap();b.look(look,0.001).unwrap();let seed=0x7e1234bc^(g as u64);let mut samples=[Sample::default(),Sample::default()];
      for i in order{samples[i]=if i==0{sync_run(&mut a,&mut ar,&ctx,ops,seed)}else{fence_run(&mut b,&ctx,ops,seed)}}
      for i in 0..REPS{let x=samples[0].receipts[i].unwrap();let y=samples[1].receipts[i].unwrap();same_receipt(x,y);assert_eq!(x.mode,if cache==0{presenter::RenderMode::Diagnostic}else{presenter::RenderMode::FloatCache});assert_eq!(x.owner_id,a.session().unwrap().owner_id());assert_eq!(y.owner_id,b.session().unwrap().owner_id());assert_ne!(x.owner_id,y.owner_id);}
      assert_eq!(samples[0].receipt_digest,samples[1].receipt_digest);assert_eq!(samples[0].work_digest,samples[1].work_digest);assert_eq!(a.memory().attachment_logical_bytes,b.memory().attachment_logical_bytes);
      let digest=capture(&mut a,&mut ar,&mut b,&ctx,&cap);
      for i in order{let q=&samples[i];println!("{},{},{mode},{ops},{g},{tag},{},{REPS},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x},{:016x},{digest:016x}",sz.width,sz.height,if i==0{"sync"}else{"fence"},q.total_cpu,q.total_wall,q.submit_cpu,q.submit_wall,q.work_cpu,q.work_wall,q.wait_cpu,q.wait_wall,q.transfer_cpu,q.transfer_wall,q.complete_wall,q.pending_wall,q.polls,q.timeouts,q.complete,q.swaps,a.memory().attachment_logical_bytes,if i==0{0}else{b.inline_gate_bytes()},q.work_digest,q.receipt_digest);}
    }}
    ar.retire(&ctx,ar.token()).unwrap();a.close().unwrap();b.close(&ctx).unwrap();
  }cap.destroy();p.destroy();
 }
}
