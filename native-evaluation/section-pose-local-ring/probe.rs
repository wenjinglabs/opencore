mod workload;use local_ring::*;use workload::*;use std::{hint::black_box,time::Instant};
#[repr(C)]struct Ts{s:i64,n:i64}unsafe extern "C"{fn clock_gettime(c:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{s:0,n:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.s as u64*1_000_000_000+t.n as u64}
fn timed<T>(f:impl FnOnce()->T)->(T,u64,u128){let c=cpu();let t=Instant::now();let a=black_box(f());let w=t.elapsed().as_nanos();(a,cpu()-c,w)}
fn pair(g:usize)->([usize;2],&'static str){if g%2==0{([0,1],"AB")}else{([1,0],"BA")}}
fn path(p:usize)->&'static str{if p==0{"direct"}else{"ring"}}
fn main(){let r=registry();let mode=std::env::args().nth(1).unwrap_or_else(||"raw".into());
 println!("shape,mode,group,order,path,operations,known_or_hits,digest,sidecar_bytes,session_extra_bytes,cpu_ns,wall_ns");
 match mode.as_str(){
 "raw"=>for (rad,h)in[(1,2),(3,8)]{let f=frame(rad,h,-1_874_999+rad as i32,-64,1_874_999-rad as i32);let l=LocalFrame::from_frame(f);let codes=[air(&r),rock(&r),0,r.parse_line("native_demo:unsupported").unwrap().raw()];let o=init(&r,f,|c|sample(c,codes));let m=LocalLookup::new(&o);
   for mode in RAW_CASES{let q=raw_queries(&r,f,mode);let w=raw_expected(&q);assert_eq!(raw_run(&o,&m,l,&q,0),w);assert_eq!(raw_run(&o,&m,l,&q,1),w);
    for g in 0..12{let(order,tag)=pair(g);for p in order{let(v,ns,walls)=timed(||raw_run(black_box(&o),black_box(&m),l,black_box(&q),p));assert_eq!(v,w);
      println!("r{rad}h{h},{mode},{g},{tag},{},{},{},{:016x},{},{},{ns},{walls}",path(p),q.len(),v.1,v.0,if p==0{0}else{map_bytes()},if p==0{0}else{ring_size_diff()});}}
   }
 },
 "motion"=>for mode in MOTION_CASES{let q=controls(mode);let want=oracle_motion(&r,mode,&q);for g in 0..12{let(order,tag)=pair(g);let(mut a,mut b)=setup_motion(&r,mode);for p in order{let(v,ns,w)=if p==0{timed(||motion_run(black_box(&mut a),black_box(&q)))}else{timed(||motion_run(black_box(&mut b),black_box(&q)))};assert_eq!(v,want);
   println!("r1h2,{mode},{g},{tag},{},{},0,{v:016x},{},{},{ns},{w}",path(p),q.len(),if p==0{0}else{map_bytes()},if p==0{0}else{ring_size_diff()});
 }assert_eq!(a.pose_bits(),b.pose_bits());}},
 "ray"=>{let(a,b)=setup_motion(&r,"mixed");for mode in RAY_CASES{let q=rays(mode);for x in &q{assert_eq!(ray_a(&a,x.o,x.d,x.reach),ray_b(&b,x.o,x.d,x.reach));}let want=ray_run(&q,|x|ray_a(&a,x.o,x.d,x.reach));for g in 0..12{let(order,tag)=pair(g);for p in order{let(v,ns,w)=if p==0{timed(||ray_run(black_box(&q),|x|ray_a(black_box(&a),x.o,x.d,x.reach)))}else{timed(||ray_run(black_box(&q),|x|ray_b(black_box(&b),x.o,x.d,x.reach)))};assert_eq!(v,want);println!("r1h2,{mode},{g},{tag},{},{},{},{:016x},{},{},{ns},{w}",path(p),q.len(),v.1,v.0,if p==0{0}else{map_bytes()},if p==0{0}else{ring_size_diff()});}}}},
 _=>panic!()
 }
}
