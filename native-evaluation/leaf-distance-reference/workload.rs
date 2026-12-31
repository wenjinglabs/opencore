//! Synthetic reference workloads, independent coordinate-loop oracle.
use super::leaf::*;
#[derive(Clone,Copy)]pub struct Case{pub name:&'static str,pub w:usize,pub h:usize,pub d:usize,pub mode:u8,pub phases:usize,pub ticks:usize}
pub const CASES:[Case;6]=[
 Case{name:"tiny_line",w:9,h:1,d:1,mode:0,phases:40,ticks:8},
 Case{name:"sparse_line65536",w:64,h:16,d:64,mode:1,phases:16,ticks:8},
 Case{name:"sparse_clusters262144",w:64,h:64,d:64,mode:2,phases:12,ticks:8},
 Case{name:"idle_dense65536",w:64,h:16,d:64,mode:3,phases:6,ticks:16},
 Case{name:"dense_log_sources32768",w:32,h:32,d:32,mode:4,phases:12,ticks:8},
 Case{name:"dense_restate32768",w:32,h:32,d:32,mode:5,phases:8,ticks:2},
];
pub struct Phase{pub edits:Vec<Edit>,pub expected:Vec<u8>,pub changes:Vec<usize>}
pub struct Plan{pub c:Case,pub shape:Shape,pub initial:Vec<u8>,pub initial_settled:Vec<u8>,pub phases:Vec<Phase>,pub edits:usize,pub changed_edits:usize,pub changes:usize,pub digest:u64}
fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1);*h^(*h>>31)}
pub fn fold(h:u64,x:u8)->u64{(h^u64::from(x)).wrapping_mul(0x100000001b3)}
fn oracle(c:Case,raw:&[u8])->(Vec<u8>,usize){
 let (w,h,d)=(c.w,c.h,c.d);let mut out=raw.to_vec();let at=|x:usize,y:usize,z:usize|(y*d+z)*w+x;let mut changes=0;
 for y in 0..h{for z in 0..d{for x in 0..w{let i=at(x,y,z);let old=raw[i];if !(1..=7).contains(&old){continue}let mut best=7;
    for(dx,dy,dz)in [(-1,0,0),(1,0,0),(0,-1,0),(0,1,0),(0,0,-1),(0,0,1)]{let(a,b,e)=(x as isize+dx,y as isize+dy,z as isize+dz);
      if a<0||b<0||e<0||a>=w as isize||b>=h as isize||e>=d as isize{continue}let v=raw[at(a as usize,b as usize,e as usize)];let n=match v{8=>1,1..=6=>v+1,_=>7};best=best.min(n);}
    out[i]=best;changes+=usize::from(best!=old);
 }}}(out,changes)
}
pub fn plan(c:Case)->Plan{
 let shape=Shape::new(c.w,c.h,c.d).unwrap();let mut raw=vec![AIR;shape.len()];let mut sources=vec![];let at=|x,y,z|shape.index(x,y,z).unwrap();
 match c.mode{
    0=>{sources.push(0);raw[1..8].fill(7);raw[8]=UNKNOWN},
    1=>{sources.push(at(30,8,32));for x in 31..=37{raw[at(x,8,32)]=7}raw[at(38,8,32)]=BARRIER},
    2=>{for y in (2..64).step_by(8){for z in (2..64).step_by(8){sources.push(at(30,y,z));for x in 31..=37{raw[at(x,y,z)]=7}raw[at(38,y,z)]=UNKNOWN}}},
    3|5=>raw.fill(7),
    4=>{raw.fill(7);for y in (0..32).step_by(4){for z in (0..32).step_by(4){for x in (0..32).step_by(4){let i=at(x,y,z);sources.push(i);raw[i]=AIR}}}},
    _=>unreachable!(),
 }
 let initial=raw.clone();raw=oracle(c,&raw).0;let initial_settled=raw.clone();let mut phases=vec![];let mut h=0x44271acbd81u64;let mut edits=0;let mut changed_edits=0;let mut changes=0;let mut digest=0xcbf29ce484222325;
 for p in 0..c.phases{let mut es=Vec::new();match c.mode{
    0|1|4=>{for &i in &sources{es.push(Edit{index:i,expected:raw[i],value:if raw[i]==AIR{LOG}else{AIR}})}},
    2=>{let i=sources[(p/2*11)%sources.len()];es.push(Edit{index:i,expected:raw[i],value:if raw[i]==AIR{LOG}else{AIR}})},
    3=>{},
    5=>{for(i,&v)in raw.iter().enumerate(){es.push(Edit{index:i,expected:v,value:1+(rng(&mut h)%7)as u8})}},_=>unreachable!()
 };es.sort_unstable_by_key(|e|e.index);for e in &es{changed_edits+=usize::from(e.value!=e.expected);assert_eq!(raw[e.index],e.expected);raw[e.index]=e.value;}edits+=es.len();let mut step_changes=vec![];
 for _ in 0..c.ticks{let (next,count)=oracle(c,&raw);step_changes.push(count);changes+=count;raw=next;}
 for &v in &raw{digest=fold(digest,v)}phases.push(Phase{edits:es,expected:raw.clone(),changes:step_changes});
 }Plan{c,shape,initial,initial_settled,phases,edits,changed_edits,changes,digest}
}
pub fn make<const F:bool>(p:&Plan)->World<F>{let mut w=World::new(p.shape,&p.initial,0).unwrap();w.step().unwrap();assert_eq!(w.cells(),p.initial_settled);assert_eq!(w.tick(),1);w}
#[derive(Clone,Copy,Debug,Default)]pub struct Counts{pub changed_edits:usize,pub visited:usize,pub evaluated:usize,pub changes:usize,pub ticks:usize,pub peak_pending:usize,pub digest:u64}
pub fn edit_phase<const F:bool>(w:&mut World<F>,p:&Phase,c:&mut Counts){c.changed_edits+=w.edit(&p.edits).unwrap();c.peak_pending=c.peak_pending.max(w.pending())}
pub fn tick_phase<const F:bool>(w:&mut World<F>,p:&Phase,c:&mut Counts){for &expect in &p.changes{let r=w.step().unwrap();assert_eq!(r.changed,expect);c.changes+=r.changed;c.visited+=r.visited;c.evaluated+=r.evaluated;c.ticks+=1;c.peak_pending=c.peak_pending.max(r.pending_next)}}
pub fn check_phase<const F:bool>(w:&World<F>,p:&Phase,c:&mut Counts){assert_eq!(w.cells(),p.expected);assert_eq!(w.tick(),1+c.ticks as u64);for &v in w.cells(){c.digest=fold(c.digest,v)}}
pub fn check_end(p:&Plan,c:&Counts){assert_eq!(c.digest,p.digest);assert_eq!(c.ticks,p.c.phases*p.c.ticks);assert_eq!(c.changes,p.changes);assert_eq!(c.changed_edits,p.changed_edits);}
