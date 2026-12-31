//! Preserve six exact frozen synthetic plans; add density-transition tests.
use super::leaf::*;pub use super::base_workload::{Case,Plan,Phase,Counts,CASES,fold,make,edit_phase,tick_phase,check_phase,check_end};
pub const EXTRA:[Case;2]=[
 Case{name:"medium_restate32768",w:32,h:32,d:32,mode:6,phases:12,ticks:2},
 Case{name:"bulk_to_sparse32768",w:32,h:32,d:32,mode:7,phases:12,ticks:8},
];
fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1);*h^(*h>>31)}
fn oracle(c:Case,raw:&[u8])->(Vec<u8>,usize){let(w,h,d)=(c.w,c.h,c.d);let mut out=raw.to_vec();let at=|x,y,z|(y*d+z)*w+x;let mut count=0;for y in 0..h{for z in 0..d{for x in 0..w{let i=at(x,y,z);if !(1..=7).contains(&raw[i]){continue}let mut v=7;for(dx,dy,dz)in[(-1,0,0),(1,0,0),(0,-1,0),(0,1,0),(0,0,-1),(0,0,1)]{let(a,b,e)=(x as isize+dx,y as isize+dy,z as isize+dz);if a>=0&&b>=0&&e>=0&&a<w as isize&&b<h as isize&&e<d as isize{v=v.min(match raw[at(a as usize,b as usize,e as usize)]{8=>1,1..=6=>raw[at(a as usize,b as usize,e as usize)]+1,_=>7})}}out[i]=v;count+=usize::from(v!=raw[i]);}}}(out,count)}
pub fn plan(c:Case)->Plan{if c.mode<6{return super::base_workload::plan(c)}let shape=Shape::new(c.w,c.h,c.d).unwrap();let n=shape.len();let mut raw=vec![7;n];if c.mode==7{raw[0]=AIR}let initial=raw.clone();raw=oracle(c,&raw).0;let initial_settled=raw.clone();let mut rngs=0xb128ffc7u64;let mut phases=vec![];let mut edits=0;let mut changed_edits=0;let mut changes=0;let mut digest=0xcbf29ce484222325;
 for p in 0..c.phases{let mut es=vec![];if c.mode==6{let count=[n/16,n/8,n/4,n/2][p%4];let mut indices:Vec<_>=(0..n).collect();for i in (1..n).rev(){indices.swap(i,(rng(&mut rngs)as usize)%(i+1))}for &i in &indices[..count]{let v=raw[i];es.push(Edit{index:i,expected:v,value:if v==1{2}else{1}})}}else if p%3==0{for(i,&v)in raw.iter().enumerate().skip(1){es.push(Edit{index:i,expected:v,value:if v==1{2}else{1}})}}else{let v=raw[0];es.push(Edit{index:0,expected:v,value:if v==AIR{LOG}else{AIR}})}
 es.sort_unstable_by_key(|e|e.index);edits+=es.len();for e in &es{assert_eq!(raw[e.index],e.expected);changed_edits+=usize::from(e.value!=e.expected);raw[e.index]=e.value;}let mut changed=vec![];for _ in 0..c.ticks{let(next,count)=oracle(c,&raw);raw=next;changed.push(count);changes+=count;}for &v in &raw{digest=fold(digest,v)}phases.push(Phase{edits:es,expected:raw.clone(),changes:changed});}
 Plan{c,shape,initial,initial_settled,phases,edits,changed_edits,changes,digest}
}
pub const PATHS:[&str;4]=["scan","frontier","conservative","aggressive"];
pub fn orders()->Vec<[usize;4]>{let mut o=vec![];for a in 0..4{for b in a+1..4{let mut rem=(0..4).filter(|&x|x!=a&&x!=b);let v=[a,rem.next().unwrap(),rem.next().unwrap(),b];o.push(v);o.push([v[3],v[2],v[1],v[0]])}}o}
#[derive(Clone,Copy,Default)]pub struct AdaptiveCounts{pub dense:usize,pub input_all:usize,pub next_all:usize,pub edit_all:usize}
pub fn make_adaptive(p:&Plan,policy:AdaptivePolicy)->AdaptiveWorld{let mut w=AdaptiveWorld::new(p.shape,&p.initial,0,policy).unwrap();w.step().unwrap();assert_eq!(w.cells(),p.initial_settled);assert_eq!(w.tick(),1);w}
pub fn edit_adapt(w:&mut AdaptiveWorld,p:&Phase,c:&mut Counts,a:&mut AdaptiveCounts){c.changed_edits+=w.edit(&p.edits).unwrap();c.peak_pending=c.peak_pending.max(w.pending());a.edit_all+=usize::from(w.all_pending())}
pub fn tick_adapt(w:&mut AdaptiveWorld,p:&Phase,c:&mut Counts,a:&mut AdaptiveCounts){for &expect in &p.changes{let z=w.step().unwrap();let r=z.stats;assert_eq!(r.changed,expect);c.changes+=r.changed;c.visited+=r.visited;c.evaluated+=r.evaluated;c.ticks+=1;c.peak_pending=c.peak_pending.max(r.pending_next);a.dense+=usize::from(z.used_dense);a.input_all+=usize::from(z.input_all);a.next_all+=usize::from(z.next_all)}}
pub fn check_adapt(w:&AdaptiveWorld,p:&Phase,c:&mut Counts){assert_eq!(w.cells(),p.expected);assert_eq!(w.tick(),1+c.ticks as u64);for &v in w.cells(){c.digest=fold(c.digest,v)}}
