#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;mod original;mod ring_original;
pub use owner::{Registry,Frame,Shape,Key,BudgetedOwner,BudgetLimits,Ticket,HOT_BYTES,HOT_CELLS,WIRE_BYTES};
pub use adapter::{WindowSession,RingWindowSession,MoveMode,LocalFrame,ORIGINAL};
pub use controller::CellKind;
pub use original::{OriginalSession,Center,Shift,Terrain};
pub use ring_original::RingOriginalSession;
#[cfg(lookup_counts)]
std::thread_local!{static COUNT:std::cell::Cell<(u64,u64)>=const{std::cell::Cell::new((0,0))};}
#[cfg(lookup_counts)]fn note_cell(valid:bool){COUNT.with(|c|{let(a,b)=c.get();c.set((a+1,b+u64::from(valid)))})}
#[cfg(lookup_counts)]pub fn clear_counts(){COUNT.with(|c|c.set((0,0)))}
#[cfg(lookup_counts)]pub fn counts()->(u64,u64){COUNT.with(std::cell::Cell::get)}
pub fn registry()->Registry{let mut lines=ORIGINAL.to_vec();lines.push("native_demo:unsupported");Registry::new(&lines).unwrap()}
pub fn frame(rad:u8,h:u8,x:i32,y:i32,z:i32)->Frame{Frame::new(Shape::new(rad,h).unwrap(),x,z,y).unwrap()}
pub fn limits(f:Frame)->BudgetLimits{let n=f.keys().count();BudgetLimits{bytes:2*n*HOT_BYTES+3*WIRE_BYTES,slots:2*n+3,jobs:2}}
pub fn init<'a>(r:&'a Registry,f:Frame,mut raw:impl FnMut([i32;3])->u16)->BudgetedOwner<'a>{BudgetedOwner::new_original(r,f,limits(f),|k,c|for(i,v)in c.iter_mut().enumerate(){*v=raw([k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32]);}).unwrap()}
pub fn air(r:&Registry)->u16{r.parse_line(ORIGINAL[0]).unwrap().raw()}
pub fn rock(r:&Registry)->u16{r.parse_line(ORIGINAL[3]).unwrap().raw()}
pub fn direct(r:&BudgetedOwner<'_>,frame:LocalFrame,c:[i32;3])->Option<u16>{let[x,y,z]=frame.global_cell(c)?;r.committed_block_for_pose(x,y,z)}
pub struct LocalLookup{map:owner::LocalRing}
impl LocalLookup{pub fn new(o:&BudgetedOwner<'_>)->Self{Self{map:o.ring_for_pose()}}pub fn raw(&self,o:&BudgetedOwner<'_>,c:[i32;3])->Option<u16>{o.committed_local_for_pose(&self.map,c)}}
pub fn map_bytes()->usize{size_of::<owner::LocalRing>()}
pub fn ray_a(s:&OriginalSession<'_>,origin:[f32;3],dir:[f32;3],reach:f32)->Option<([i32;3],Option<[i32;3]>)>{s.diagnostic_ray(origin,dir,reach)}
pub fn ray_b(s:&RingOriginalSession<'_>,origin:[f32;3],dir:[f32;3],reach:f32)->Option<([i32;3],Option<[i32;3]>)>{s.diagnostic_ray(origin,dir,reach)}
pub fn ring_center(x:Center)->ring_original::Center{ring_original::Center{x:x.x,layer:x.layer,z:x.z}}
pub fn ring_shift(x:Shift)->ring_original::Shift{ring_original::Shift{dx:x.dx,dy:x.dy,dz:x.dz}}
pub fn ring_size_diff()->isize{size_of::<RingWindowSession<'_>>()as isize-size_of::<WindowSession<'_>>()as isize}
#[cfg(test)]#[path="study_tests.rs"]mod tests;
