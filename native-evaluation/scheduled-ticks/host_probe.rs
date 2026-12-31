//! Deterministic paired host benchmark. No FFI/unsafe. CPU ticks from proc
//! are coarse; long repeated batches. VmHWM is process RSS, not queue heap.
#![allow(dead_code)]
mod queue;
use queue::*;
use std::{time::Instant,hint::black_box};
#[derive(Clone,Copy)]
struct Case{name:&'static str,n:u32,horizon:u64,reps:usize,kind:u8}
const CASES:[Case;6]=[
    Case{name:"near_spread",n:16384,horizon:65,reps:24,kind:0},
    Case{name:"same_tick",n:16384,horizon:16,reps:24,kind:1},
    Case{name:"long_overflow",n:16384,horizon:4098,reps:18,kind:2},
    Case{name:"sparse_ticks",n:64,horizon:4098,reps:2048,kind:3},
    Case{name:"mixed",n:16384,horizon:2050,reps:18,kind:4},
    Case{name:"cancel_long",n:16384,horizon:1,reps:24,kind:5},
];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Digest{hash:u64,events:usize}
fn hash(h:u64,v:u64)->u64{h.rotate_left(9).wrapping_mul(0x9e37_79b1_85eb_ca87)^v}
fn consume(d:&mut Digest,e:Event<u32>){
    for x in [e.due,e.priority as i64 as u64,e.serial,u64::from(e.key)]{d.hash=hash(d.hash,x);}
    d.events+=1;
}
fn step(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
fn due(case:Case,i:u32,r:u64)->u64{
    match case.kind{
        0=>1+r%63,1=>10,2=>64+r%4033,3=>r%4097,
        4=>if i%10<7{r%64}else{64+r%1985},
        _=>if i%2==0{0}else{u64::MAX},
    }
}
fn inserted(r:Result<Schedule<u32>,Error>)->Token<u32>{match r{Ok(Schedule::Inserted(v))=>v,_=>panic!("insert")}}
fn run<Q:TickQueue<u32>>(mut q:Q,c:Case,mut trace:Option<&mut Vec<Event<u32>>>)->(Digest,Metrics){
    let mut seed=0x6a09_e667_f3bc_c909;let mut tokens=Vec::with_capacity(c.n as usize);
    for key in 0..c.n{
        let r=step(&mut seed);let when=due(c,key,r);let priority=((r>>17)%7)as i16-3;
        let t=inserted(q.schedule(key,when,priority));tokens.push(t);
        if key%17==0{assert_eq!(q.schedule(key,0,-100),Ok(Schedule::Duplicate(t)));}
    }
    if c.kind==5{
        for t in tokens{
            assert!(q.cancel(t));assert!(!q.cancel(t));
            let v=inserted(q.schedule(t.key,if t.key%2==0{u64::MAX}else{0},2));
            assert!(!q.cancel(t));assert!(q.cancel(v));
        }
    }else{
        for t in tokens.into_iter().filter(|t|t.key%5==0){
            assert!(q.cancel(t));
            if t.key%10==0{
                let r=step(&mut seed);let v=inserted(q.schedule(t.key,due(c,t.key,r),-2));
                assert_ne!(t,v);assert!(!q.cancel(t));
            }
        }
    }
    let mut d=Digest{hash:0x243f_6a88_85a3_08d3,events:0};
    for tick in 0..=c.horizon{
        assert_eq!(q.now(),tick);
        while let Some(e)=q.pop_due(){
            assert_eq!(e.due,tick);consume(&mut d,e);
            if let Some(t)=trace.as_deref_mut(){t.push(e);}
            // Reentrant insertion at current tick and same key family,
            // priority can beat other then-pending events (never past emits).
            if e.key<c.n&&e.key%31==0{
                inserted(q.schedule(c.n+e.key,tick,-4));
            }
        }
        if tick<c.horizon{assert_eq!(q.advance(),Ok(tick+1));}
    }
    assert_eq!(q.len(),0);black_box(d);(d,q.metrics())
}
fn sorted(c:Case,trace:Option<&mut Vec<Event<u32>>>)->(Digest,Metrics){
    run(Sorted::new(0,c.n as usize+1).unwrap(),c,trace)
}
fn wheel(c:Case,trace:Option<&mut Vec<Event<u32>>>)->(Digest,Metrics){
    run(Wheel::new(0,c.n as usize+1).unwrap(),c,trace)
}
fn ticks()->u64{
    let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();let tail=s.rsplit_once(')').unwrap().1;
    let f:Vec<_>=tail.split_whitespace().collect();f[11].parse::<u64>().unwrap()+f[12].parse::<u64>().unwrap()
}
fn rss()->u64{
    let s=std::fs::read_to_string("/proc/self/status").unwrap();
    s.lines().find(|l|l.starts_with("VmHWM:")).unwrap().split_whitespace().nth(1).unwrap().parse().unwrap()
}
fn measure(c:Case,which:u8,expected:Digest)->(u128,u64,Metrics){
    let t0=ticks();let start=Instant::now();let mut m=Metrics::default();
    for _ in 0..c.reps{
        let (d,s)=if which==0{sorted(black_box(c),None)}else{wheel(black_box(c),None)};
        assert!(d==expected);m=s;
    }
    (start.elapsed().as_nanos(),ticks()-t0,m)
}
fn main(){
    let args:Vec<_>=std::env::args().skip(1).collect();
    if args.len()==3&&args[0]=="--rss"{
        let c=*CASES.iter().find(|c|c.name==args[1]).expect("case");
        let (d,m)=match args[2].as_str(){"sorted"=>sorted(c,None),"wheel"=>wheel(c,None),_=>panic!("variant")};
        println!("{},{},{},{},{},{},{},{}",c.name,args[2],d.events,d.hash,m.peak_live,m.peak_overflow,m.peak_bucket,rss());
        return;
    }
    assert!(args.is_empty());
    println!("case,n,horizon,reps,round,order,sorted_wall_ns,wheel_wall_ns,sorted_cpu_ticks,wheel_cpu_ticks,sorted_peak_live,wheel_peak_live,wheel_peak_overflow,wheel_peak_bucket,wheel_promotions,trace_count,trace_digest");
    for c in CASES{
        // Exact full emitted trace comparison, untimed, not hash-only.
        let(mut a,mut b)=(Vec::new(),Vec::new());let(d,ma)=sorted(c,Some(&mut a));let(e,mb)=wheel(c,Some(&mut b));
        assert_eq!(a,b);assert!(d==e);assert_eq!(ma.peak_live,mb.peak_live);drop(a);drop(b);
        sorted(c,None);wheel(c,None);
        for r in 0..12{
            let(x,y,order)=if r%2==0{(measure(c,0,d),measure(c,1,d),"AB")}
                else{let y=measure(c,1,d);(measure(c,0,d),y,"BA")};
            println!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",c.name,c.n,c.horizon,c.reps,r,order,x.0,y.0,x.1,y.1,
                x.2.peak_live,y.2.peak_live,y.2.peak_overflow,y.2.peak_bucket,y.2.promotions,d.events,d.hash);
        }
    }
}
