#![allow(dead_code)]
mod residency;
use residency::{Window,Key,LoadAck,Plan};
use std::{hint::black_box,time::Instant};
#[derive(Clone,Copy)]struct Case{label:&'static str,radius:u8,moves:u32,mode:u8}
#[derive(Debug,PartialEq,Eq)]struct Work{examined:usize,entered:usize,left:usize,peak_plan:usize,peak_acks:usize,capacity:usize,digest:u64}
fn cpu()->u64{
    let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();let t=s.rsplit_once(')').unwrap().1.split_whitespace().collect::<Vec<_>>();
    t[11].parse::<u64>().unwrap()+t[12].parse::<u64>().unwrap()
}
fn acks(p:&Plan)->Vec<LoadAck>{p.enter().iter().map(|&key|LoadAck{window:p.window(),request:p.request(),key}).collect()}
fn inputs(c:Case)->Vec<(Key,bool)>{
    let mut center=Key{x:-12,z:15};let mut rng=0x19af6c846be2u64;let mut dest=Vec::new();
    for i in 0..c.moves{
        rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
        let p=rng%100;let tele=Key{x:if i%2==0{1000}else{-1000},z:if i%3==0{1000}else{-1000}};
        let local=Key{x:center.x+if rng&128!=0{1}else{-1},z:center.z+if rng&512!=0{0}else if rng&256!=0{1}else{-1}};
        center=match c.mode{
            0=>if p<10{center}else if p<15{tele}else{local},
            1=>if p<95{center}else if p<97{tele}else{local},
            2=>if p<70{tele}else{local},
            3=>Key{x:center.x+if i%4==0{15}else if i%4==1{-16}else if i%4==2{16}else{-15},z:center.z},
            4=>Key{x:if i%2==0{1000}else{-1000},z:if i%2==0{1000}else{-1000}},
            5=>center,
            _=>unreachable!(),
        };
        dest.push((center,c.mode==0&&rng%10==0));
    }
    dest
}
fn run<const AD:bool>(c:Case,input:&[(Key,bool)])->(u128,u64,Work){
    let mut w=Window::<false>::new(c.radius,0).unwrap();let mut center=Key{x:-12,z:15};
    let p=w.prepare(center).unwrap();let a=acks(&p);w.commit(p,&a).unwrap();
    let(mut examined,mut entered,mut left,mut peak_plan,mut peak_acks)=(0,0,0,0,0);
    let c0=cpu();let t0=Instant::now();
    for &(next,dirty) in input{
        if dirty{let s=black_box(&w).entry(center).unwrap().stamp;let s=black_box(&mut w).mark_dirty(s).unwrap();black_box(&mut w).acknowledge_saved(s).unwrap();}
        let p=if AD{black_box(&mut w).prepare_adaptive(black_box(next)).unwrap()}else{black_box(&mut w).prepare(black_box(next)).unwrap()};
        examined+=p.examined();entered+=p.enter().len();left+=p.leave().len();peak_plan=peak_plan.max(p.capacity_bytes());
        let ack=acks(&p);peak_acks=peak_acks.max(ack.capacity()*std::mem::size_of::<LoadAck>());
        black_box(&mut w).commit(p,&ack).unwrap();center=next;
    }
    let ns=t0.elapsed().as_nanos();let c1=cpu();assert_eq!(w.center(),Some(center));black_box(&w);
    let mut digest=0xCBF29CE484222325u64;let r=i32::from(c.radius);
    for x in center.x-r..=center.x+r{for z in center.z-r..=center.z+r{
        let e=w.entry(Key{x,z}).unwrap();
        for n in [x as u64,z as u64,e.stamp.generation,e.stamp.revision,u64::from(e.dirty),u64::from(e.pinned)]{digest=(digest^n).wrapping_mul(0x100000001B3);}
    }}
    (ns,c1-c0,Work{examined,entered,left,peak_plan,peak_acks,capacity:w.capacity_bytes(),digest})
}
fn main(){
    let cases=[
        Case{label:"mixed_r2",radius:2,moves:100_000,mode:0},
        Case{label:"mixed_r7",radius:7,moves:30_000,mode:0},
        Case{label:"mixed_r15",radius:15,moves:10_000,mode:0},
        Case{label:"mixed_r16",radius:16,moves:8000,mode:0},
        Case{label:"mixed_r31",radius:31,moves:5000,mode:0},
        Case{label:"stationary_heavy_r31",radius:31,moves:20_000,mode:1},
        Case{label:"teleport_heavy_r31",radius:31,moves:1200,mode:2},
        Case{label:"overlap_edge_r31",radius:31,moves:1500,mode:3},
        Case{label:"only_teleport_r31",radius:31,moves:500,mode:4},
        Case{label:"only_stationary_r31",radius:31,moves:400_000,mode:5},
    ];
    println!("case,pair,order,moves,a_wall_ns,c_wall_ns,a_cpu_100hz,c_cpu_100hz,a_examined,c_examined,entered,left,a_plan_peak_bytes,c_plan_peak_bytes,a_ack_peak_bytes,c_ack_peak_bytes,a_resident_meta_bytes,c_resident_meta_bytes,digest");
    for c in cases{let input=inputs(c);for p in 0..12{
        let(a,b)=if p%2==0{(run::<false>(c,&input),run::<true>(c,&input))}else{let b=run::<true>(c,&input);(run::<false>(c,&input),b)};
        assert_eq!((a.2.entered,a.2.left,a.2.digest,a.2.capacity,a.2.peak_plan,a.2.peak_acks),(b.2.entered,b.2.left,b.2.digest,b.2.capacity,b.2.peak_plan,b.2.peak_acks));assert!(b.2.examined<=a.2.examined);
        println!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",c.label,p,if p%2==0{"AC"}else{"CA"},c.moves,a.0,b.0,a.1,b.1,a.2.examined,b.2.examined,a.2.entered,a.2.left,a.2.peak_plan,b.2.peak_plan,a.2.peak_acks,b.2.peak_acks,a.2.capacity,b.2.capacity,a.2.digest);
    }}
}
