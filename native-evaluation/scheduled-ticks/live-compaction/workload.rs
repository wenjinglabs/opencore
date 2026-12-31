//! Matched original queue workloads; caller-owned token buffer reused.
use super::heap::{Indexed,CompactLimits,CompactReport,queue::*};
pub const PEAK:usize=16384;
#[derive(Clone,Copy,Debug)]
pub struct Case{pub label:&'static str,pub live:usize,pub mode:u8,pub iterations:usize}
pub const CASES:[Case;6]=[
    Case{label:"one_live_compact_only",live:1,mode:0,iterations:0},
    Case{label:"sparse_idle64",live:64,mode:1,iterations:4096},
    Case{label:"sparse_churn64",live:64,mode:2,iterations:32768},
    Case{label:"due_drain1024",live:1024,mode:3,iterations:128},
    Case{label:"half_live_churn8192",live:8192,mode:2,iterations:8192},
    Case{label:"next_burst64",live:64,mode:4,iterations:128},
];
fn near(c:Case)->bool{matches!(c.mode,3|4)}
fn due(c:Case,key:u32)->u64{if near(c){1+u64::from(key%127)}else{6000+u64::from(key%127)}}
fn ins(r:Result<Schedule<u32>,Error>)->Token<u32>{match r{Ok(Schedule::Inserted(t))=>t,_=>panic!("new event")}}
pub fn setup(c:Case,tokens:&mut Vec<Token<u32>>)->Indexed<u32>{
    assert!(tokens.capacity()>=PEAK);tokens.clear();
    let mut q=Indexed::new(0,PEAK+1).unwrap();
    for i in 0..PEAK as u32{
        let t=ins(q.schedule(i,due(c,i),((i%13)as i16)-6));
        if (i as usize)<c.live{tokens.push(t)}
    }
    for i in c.live as u32..PEAK as u32{assert!(q.cancel(Token{key:i,serial:u64::from(i)}));}
    assert_eq!(q.len(),c.live);assert_eq!(q.metrics().peak_live,PEAK);
    q
}
pub fn compact(q:&mut Indexed<u32>)->CompactReport{
    q.compact_live(CompactLimits{max_peak_vector_bytes:usize::MAX,min_vector_saving_bytes:1}).expect("verified live sparse window")
}
fn fold(h:u64,x:u64)->u64{(h^x).wrapping_mul(0x100000001B3)}
fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);*h^(*h>>29)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Work{pub ops:usize,pub emitted:usize,pub digest:u64,pub clock:u64,pub live:usize}
impl Work{fn new()->Self{Self{ops:0,emitted:0,digest:0xCBF29CE484222325,clock:0,live:0}}}
fn event(w:&mut Work,e:Event<u32>,trace:Option<&mut Vec<Event<u32>>>){
    for x in [e.due,e.priority as i64 as u64,e.serial,u64::from(e.key)]{w.digest=fold(w.digest,x)}
    w.emitted+=1;if let Some(t)=trace{t.push(e)}
}
fn drain_steps(q:&mut Indexed<u32>,steps:usize,w:&mut Work,mut trace:Option<&mut Vec<Event<u32>>>,reentrant:bool){
    for _ in 0..steps{
        loop{
            w.ops+=1;let Some(e)=q.pop_due()else{break};
            assert_eq!(e.due,q.now());event(w,e,trace.as_deref_mut());
            if reentrant&&e.key<PEAK as u32&&e.key%31==0{
                w.ops+=1;ins(q.schedule(PEAK as u32+e.key,q.now(),-8));
            }
        }
        let now=q.now();w.ops+=1;assert_eq!(q.advance(),Ok(now+1));
    }
}
pub fn phase(q:&mut Indexed<u32>,c:Case,tokens:&mut Vec<Token<u32>>,trace:Option<&mut Vec<Event<u32>>>)->Work{
    let mut w=Work::new();
    match c.mode{
        0=>{},
        1=>drain_steps(q,c.iterations,&mut w,trace,false),
        2=>{
            let mut h=0xf6a8e13c551u64;
            for i in 0..c.iterations{
                let ix=(rng(&mut h)%c.live as u64)as usize;let old=tokens[ix];
                w.ops+=1;assert!(q.cancel(old));
                w.ops+=1;let fresh=ins(q.schedule(old.key,6000+rng(&mut h)%127,((h>>29)%17)as i16-8));tokens[ix]=fresh;
                w.digest=fold(w.digest,fresh.serial);
                w.ops+=1;assert!(!q.cancel(old));
                if i%128==0{drain_steps(q,1,&mut w,None,false)}
            }
        },
        3=>drain_steps(q,c.iterations,&mut w,trace,true),
        4=>{
            // Restore a new high-water burst: existing survivors keep
            // original token/serial from setup. Append canceled keys
            // freshly, then partial cancellation and reentrant drain.
            for i in c.live as u32..PEAK as u32{
                w.ops+=1;let t=ins(q.schedule(i,due(c,i),((i%11)as i16)-5));tokens.push(t);
            }
            assert_eq!(q.len(),PEAK);
            for &t in tokens.iter().filter(|t|t.key%5==0){
                w.ops+=1;assert!(q.cancel(t));
                if t.key%10==0{w.ops+=1;let fresh=ins(q.schedule(t.key,due(c,t.key),-3));w.digest=fold(w.digest,fresh.serial);w.ops+=1;assert!(!q.cancel(t));}
            }
            drain_steps(q,c.iterations,&mut w,trace,true);
        },
        _=>unreachable!(),
    }
    w.clock=q.now();w.live=q.len();w
}
/// Untimed exact tail oracle: no logical tick skipping, drain remaining
/// future events and record their full event sequence.
pub fn finish(q:&mut Indexed<u32>,trace:Option<&mut Vec<Event<u32>>>)->Work{
    let mut w=Work::new();
    let remain=6200u64.checked_sub(q.now()).unwrap()as usize;
    drain_steps(q,remain,&mut w,trace,false);
    assert_eq!(q.len(),0);w.clock=q.now();w.live=q.len();w
}
