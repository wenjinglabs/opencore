//! Original deterministic benchmark scenarios, source-coupled reference
//! queues unchanged. Same operation/status checks and exact event trace.
use super::heap::queue::*;
#[derive(Clone,Copy,Debug)]
pub struct Case{pub name:&'static str,pub n:u32,pub horizon:u64,pub reps:usize,pub kind:u8,pub limit:usize}
pub const CASES:[Case;8]=[
    Case{name:"near_spread",n:16384,horizon:65,reps:8,kind:0,limit:16385},
    Case{name:"same_tick_dense",n:16384,horizon:16,reps:8,kind:1,limit:16385},
    Case{name:"long_overflow",n:16384,horizon:4098,reps:6,kind:2,limit:16385},
    Case{name:"sparse_ticks",n:64,horizon:4098,reps:256,kind:3,limit:65},
    Case{name:"mixed",n:16384,horizon:2050,reps:6,kind:4,limit:16385},
    Case{name:"cancel_long",n:16384,horizon:1,reps:8,kind:5,limit:16385},
    Case{name:"dense_churn",n:8192,horizon:4098,reps:4,kind:6,limit:8193},
    Case{name:"sparse_large_limit",n:64,horizon:4098,reps:256,kind:3,limit:MAX_LIVE},
];
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Work{
    pub hash:u64,pub emitted:usize,pub schedules:usize,pub cancels:usize,pub pops:usize,pub advances:usize,pub duplicates:usize,
}
impl Work{pub fn operations(self)->usize{self.schedules+self.cancels+self.pops+self.advances}}
fn hash(h:u64,v:u64)->u64{h.rotate_left(9).wrapping_mul(0x9e37_79b1_85eb_ca87)^v}
fn consume(d:&mut Work,e:Event<u32>){
    for x in [e.due,e.priority as i64 as u64,e.serial,u64::from(e.key)]{d.hash=hash(d.hash,x)}
    d.emitted+=1;
}
fn step(h:&mut u64)->u64{*h^=*h<<13;*h^=*h>>7;*h^=*h<<17;*h}
fn due(c:Case,i:u32,r:u64)->u64{match c.kind{
    0=>1+r%63,1=>10,2=>64+r%4033,3=>r%4097,4=>if i%10<7{r%64}else{64+r%1985},
    6=>if r%4==0{64+r%4033}else{r%64},_=>if i%2==0{0}else{u64::MAX}
}}
fn insert<Q:TickQueue<u32>>(q:&mut Q,d:&mut Work,key:u32,when:u64,priority:i16)->Token<u32>{
    d.schedules+=1;match q.schedule(key,when,priority){Ok(Schedule::Inserted(t))=>t,_=>panic!("expected new event")}
}
fn cancel<Q:TickQueue<u32>>(q:&mut Q,d:&mut Work,t:Token<u32>,success:bool){
    d.cancels+=1;assert_eq!(q.cancel(t),success);
}
/// Caller-owned token storage must already have n capacity. No dynamic
/// allocation here unless explicitly recording an optional full trace.
/// Observe peak-initial fill and drained-empty for separate allocator
/// study without instrumenting the timed executable.
pub fn run<Q:TickQueue<u32>>(q:&mut Q,c:Case,tokens:&mut Vec<Token<u32>>,mut trace:Option<&mut Vec<Event<u32>>>,mut observe:impl FnMut(&Q,bool))->Work{
    tokens.clear();assert!(tokens.capacity()>=c.n as usize);assert_eq!(q.len(),0);
    let mut seed=0x6a09_e667_f3bc_c909;let mut d=Work{hash:0x243f_6a88_85a3_08d3,..Work::default()};
    for key in 0..c.n{
        let r=step(&mut seed);let t=insert(q,&mut d,key,due(c,key,r),((r>>17)%7)as i16-3);tokens.push(t);
        if key%17==0{
            d.schedules+=1;d.duplicates+=1;assert_eq!(q.schedule(key,0,-100),Ok(Schedule::Duplicate(t)));
        }
    }
    observe(q,false);
    if c.kind==5{
        for &t in tokens.iter(){
            cancel(q,&mut d,t,true);cancel(q,&mut d,t,false);
            let v=insert(q,&mut d,t.key,if t.key%2==0{u64::MAX}else{0},2);
            cancel(q,&mut d,t,false);cancel(q,&mut d,v,true);
        }
    }else if c.kind==6{
        // Keep dense live population through three permuted full churn
        // sweeps; each new event receives an absolute due and serial.
        for round in 0..3u32{for j in 0..c.n{
            let i=((j*4093+round*101)%c.n)as usize;let t=tokens[i];
            cancel(q,&mut d,t,true);let r=step(&mut seed);
            let v=insert(q,&mut d,t.key,due(c,t.key,r),((r>>17)%7)as i16-3);tokens[i]=v;
            cancel(q,&mut d,t,false);
            if j%127==0{d.schedules+=1;d.duplicates+=1;assert_eq!(q.schedule(t.key,0,i16::MIN),Ok(Schedule::Duplicate(v)))}
        }}
    }else{
        for &t in tokens.iter().filter(|t|t.key%5==0){
            cancel(q,&mut d,t,true);
            if t.key%10==0{let r=step(&mut seed);let v=insert(q,&mut d,t.key,due(c,t.key,r),-2);assert_ne!(t,v);cancel(q,&mut d,t,false)}
        }
    }
    for tick in 0..=c.horizon{
        assert_eq!(q.now(),tick);
        loop{
            d.pops+=1;let Some(e)=q.pop_due()else{break};
            assert_eq!(e.due,tick);consume(&mut d,e);if let Some(t)=trace.as_deref_mut(){t.push(e);}
            if e.key<c.n&&e.key%31==0{insert(q,&mut d,c.n+e.key,tick,-4);}
        }
        if tick<c.horizon{d.advances+=1;assert_eq!(q.advance(),Ok(tick+1))}
    }
    assert_eq!(q.len(),0);observe(q,true);std::hint::black_box(d)
}
