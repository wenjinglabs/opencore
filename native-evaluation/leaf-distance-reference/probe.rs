//! Same synthetic edit/step workloads full scan vs hierarchical frontier.
#![allow(dead_code)]mod leaf;mod workload;
use workload::*;use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{s:i64,n:i64}unsafe extern "C"{fn clock_gettime(c:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{s:0,n:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.s as u64*1_000_000_000+t.n as u64}
fn run<const F:bool>(p:&Plan,g:usize,order:&str){let mut w=make::<F>(p);let back=w.backing();let mut c=Counts{digest:0xcbf29ce484222325,..Counts::default()};let (mut ec,mut ew,mut sc,mut sw)=(0,0,0,0);
 for phase in &p.phases{let x=cpu();let t=Instant::now();edit_phase(black_box(&mut w),phase,&mut c);ew+=t.elapsed().as_nanos();ec+=cpu()-x;let x=cpu();let t=Instant::now();tick_phase(black_box(&mut w),phase,&mut c);sw+=t.elapsed().as_nanos();sc+=cpu()-x;check_phase(&w,phase,&mut c);}
 check_end(p,&c);assert_eq!(back,w.backing());println!("{},{g},{order},{},{},{},{},{},{},{},{},{},{},{},{:016x},{ec},{ew},{sc},{sw}",p.c.name,if F{"frontier"}else{"scan"},p.shape.len(),p.phases.len(),p.edits,c.changed_edits,c.ticks,c.changes,c.visited,c.evaluated,c.peak_pending,back,c.digest);
}
fn main(){println!("case,group,order,path,cells,phases,edits,changed_edits,ticks,changes,visited,evaluated,peak_pending,backing_bytes,digest,edit_cpu_ns,edit_wall_ns,step_cpu_ns,step_wall_ns");for case in CASES{let p=plan(case);for g in 0..12{if g%2==0{run::<false>(&p,g,"AB");run::<true>(&p,g,"AB")}else{run::<true>(&p,g,"BA");run::<false>(&p,g,"BA")}}}}
