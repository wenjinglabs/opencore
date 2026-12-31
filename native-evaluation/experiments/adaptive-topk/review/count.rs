// Comparison diagnostics only; no assertions about time from this instrumented binary.
mod b { include!(env!("BOUNDED_RS")); }
mod c { include!(env!("RING_RS")); }
mod d { include!(env!("BATCH_RS")); }
use std::{cell::Cell,cmp::Ordering as O};
thread_local!{static CT:Cell<usize>=const{Cell::new(0)};}
#[derive(Clone,Copy,PartialEq,Eq,Debug)] struct K(i32);
impl Ord for K {fn cmp(&self,other:&Self)->O{CT.with(|c|c.set(c.get()+1));self.0.cmp(&other.0)}}
impl PartialOrd for K{fn partial_cmp(&self,other:&Self)->Option<O>{Some(self.cmp(other))}}
fn main(){
 for i in 0..13{let mut v=(0..8192).rev().map(K).collect::<Vec<_>>();let n=v.len();
 let label=match i {0=>"exact".to_owned(),1..=6=>{let p=[0,63,64,n/2,n-65,n-2][i-1];v.swap(p,p+1);format!("swap({p},{})",p+1)},
 7=>{v.reverse();"ascending".into()},8=>{for j in(0..n-1).step_by(64){v.swap(j,j+1)}"1_swap_per_64".into()},
 9=>{v.rotate_left(128);"rotate_left_128".into()},10=>{for w in v.chunks_mut(16){w.reverse()}"sawtooth16".into()},
 11=>{let mut s=1234567u64;for j in (1..n).rev(){s^=s<<13;s^=s>>7;s^=s<<17;v.swap(j,s as usize%(j+1))}"shuffled".into()},
 _=>{v.fill(K(1));"exact duplicates".into()}};
 let mut want=v.clone();want.sort_unstable();want.truncate(64);
 CT.with(|c|c.set(0));let mut a=Vec::new();let mut cutoff=None;
 for &k in &v{b::push_nearest(&mut a,64,&mut cutoff,k)}b::nearest_first(&mut a,64);
 let cb=CT.with(|c|c.replace(0));let mut ring=c::Adaptive::new(64);for &k in &v{ring.push(k)}let c=ring.finish();
 let cc=CT.with(|c|c.replace(0));let mut d=d::BatchTopK::new(64);for &k in &v{d.push(k)}let out=d.finish();let cd=CT.with(|c|c.replace(0));
 assert_eq!(want,a);assert_eq!(want,c);assert_eq!(out,&want);
 println!("{label},{cb},{cc},{cd}"); }
}
