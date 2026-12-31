// Same actual SceneService geometry/render/default-swap route, optional
// local-map lookup only. Time complete host operation, not screen pacing.
include!("modules-ring.rs");include!("egl_helpers.rs");include!("fixture-copy.rs");include!("capture-copy.rs");include!("pbuffer.rs");include!("fixture-ring.rs");include!("workload-ring.rs");
use std::time::Instant;use std::hint::black_box;
#[repr(C)]struct Ts{s:i64,n:i64}unsafe extern "C"{fn clock_gettime(c:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{s:0,n:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.s as u64*1_000_000_000+t.n as u64}
fn now()->(u64,Instant){(cpu(),Instant::now())}fn elapsed(a:(u64,Instant))->(u64,u128){(cpu()-a.0,a.1.elapsed().as_nanos())}
#[derive(Clone,Copy)]struct Sample{control:CpuWork,draw:FrameWork,swap:SwapWork,scene_cpu:u64,scene_wall:u128,draw_cpu:u64,draw_wall:u128,swap_cpu:u64,swap_wall:u128,total_cpu:u64,total_wall:u128}
fn full_frame(e:&mut impl Engine,profile:&str,i:usize)->Sample{
 let all=now();let t=now();let control=black_box(cpu_scene(black_box(e),profile,i));let(scene_cpu,scene_wall)=elapsed(t);
 let t=now();let draw=black_box(e.draw());let(draw_cpu,draw_wall)=elapsed(t);
 let t=now();let swap=black_box(e.swap());let(swap_cpu,swap_wall)=elapsed(t);
 let(total_cpu,total_wall)=elapsed(all);assert_eq!(swap.source,draw);
 Sample{control,draw,swap,scene_cpu,scene_wall,draw_cpu,draw_wall,swap_cpu,swap_wall,total_cpu,total_wall}
}
fn main(){
 let r=fixtures::registry(false);let (map,session,service)=storage_sizes();
 println!("width,height,requested_mode,profile,group,order,path,frame,steps,looks,jumps,rays,hits,pose_digest,ray_digest,sequence,epoch,revision,actual_mode,sections,draws,cache_hits,rebuilds,upload_bytes,swap_sequence,color_bytes,scene_cpu_ns,scene_wall_ns,draw_cpu_ns,draw_wall_ns,swap_cpu_ns,swap_wall_ns,total_cpu_ns,total_wall_ns,pixel_digest,attachment_bytes,renderer_cpu_named,renderer_gpu_live,owner_payload_bytes,owner_metadata_bytes,map_inline_bytes,session_extra_bytes,service_extra_bytes");
 for sz in [Surface{width:160,height:120},Surface{width:512,height:512}]{let p=Pbuffer::new(sz,RGBA8).unwrap();let ctx=CopyContext::new().unwrap();let rc=rp::CopyContext::new().unwrap();let cap=Capture::new(sz);
  for cache in [0,1024*1024]{let mode=if cache==0{"diagnostic"}else{"float_cache"};
   for profile in ["static","mixed","contact"]{
    let mut a=Base::new(&r,&ctx,sz,cache,center(),start_pose(profile));let mut b=Ring::new(&r,&rc,sz,cache,center(),start_pose(profile));
    let x=a.draw();let y=b.draw();assert_eq!(x,y);assert_eq!(x.mode,usize::from(cache!=0)as u8);same_pose(&a,&b,sz.width as f32/sz.height as f32);let _=equal_capture(&mut a,&mut b,&cap);
    for g in 0..PAIRS{
      let order=if g%2==0{[0,1]}else{[1,0]};let tag=if g%2==0{"AB"}else{"BA"};
      let(mut aa,mut bb)=([None;REPS],[None;REPS]);let sc=(a.swaps(),b.swaps());let cc=(a.complete(),b.complete());
      for arm in order{for j in 0..REPS{
        let i=g*REPS+j;if arm==0{aa[j]=Some(full_frame(&mut a,profile,i));}else{bb[j]=Some(full_frame(&mut b,profile,i));}
      }}
      for j in 0..REPS{let x=aa[j].unwrap();let y=bb[j].unwrap();assert_eq!(x.control,y.control);assert_eq!(x.draw,y.draw);assert_eq!(x.swap,y.swap);assert_eq!(x.draw.mode,usize::from(cache!=0)as u8);}
      assert_eq!(a.swaps()-sc.0,REPS as u64);assert_eq!(b.swaps()-sc.1,REPS as u64);assert_eq!(a.complete()-cc.0,REPS as u64);assert_eq!(b.complete()-cc.1,REPS as u64);
      same_pose(&a,&b,sz.width as f32/sz.height as f32);assert_eq!(a.owner_memory(),b.owner_memory());assert_eq!(a.memory(),b.memory());let owner=a.owner_memory();let mem=a.memory();
      let pix=equal_capture(&mut a,&mut b,&cap); // actual correctness only; extra swap not timed
      for arm in order{for j in 0..REPS{let s=if arm==0{aa[j].unwrap()}else{bb[j].unwrap()};let w=s.control;let d=s.draw;let q=s.swap;
       println!("{},{},{mode},{profile},{g},{tag},{},{j},{},{},{},{},{},{:016x},{:016x},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{pix:016x},{},{},{},{},{},{},{},{}",sz.width,sz.height,if arm==0{"direct"}else{"ring"},w.steps,w.looks,w.jumps,w.rays,w.hits,w.pose_digest,w.ray_digest,d.sequence,d.epoch,d.revision,d.mode,d.sections,d.draws,d.hits,d.rebuilds,d.upload,q.seq,q.color_bytes,s.scene_cpu,s.scene_wall,s.draw_cpu,s.draw_wall,s.swap_cpu,s.swap_wall,s.total_cpu,s.total_wall,mem.attachment,mem.cpu_named,mem.gpu_live,owner.resident_bytes,owner.metadata_bytes,if arm==0{0}else{map},if arm==0{0}else{session},if arm==0{0}else{service});
      }}
    }
    a.close();b.close();
   }
  }cap.destroy();p.destroy();
 }
}
