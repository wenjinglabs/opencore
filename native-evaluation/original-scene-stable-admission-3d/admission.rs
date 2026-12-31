// SPDX-License-Identifier: Apache-2.0
//! Explicit host-study policy; completed Ready draws only. No timer,
//! sampling, guessed future hits, staged credit, or external mutable state.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Admission{Immediate,Stable3}
#[derive(Clone,Copy)]pub(crate) struct History<K>{last:Option<K>,ready:u8}
impl<K:Copy+Eq> History<K>{
 pub(crate) const fn new()->Self{Self{last:None,ready:0}}
 pub(crate) fn admitted(&self,k:K)->bool{self.last==Some(k)&&self.ready==3}
 pub(crate) fn complete(&mut self,k:K){if self.last==Some(k){self.ready=(self.ready+1).min(3)}else{self.last=Some(k);self.ready=1}}
 pub(crate) fn reset(&mut self){*self=Self::new()}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn exact_threshold_and_reset(){
  let mut h=History::new();let a=(1u64,3u64,[0i32,1,2]);let b=(1,4,[0,1,2]);
  for n in 0..=8{assert_eq!(h.admitted(a),n>=3);assert!(!h.admitted(b));h.complete(a)}
  h.complete(b);assert!(!h.admitted(a));assert!(!h.admitted(b));h.complete(b);h.complete(b);assert!(h.admitted(b));
  h.reset();assert!(!h.admitted(a)&&!h.admitted(b));h.complete(b);assert!(!h.admitted(b));
 }
 #[test]fn independent_sequence(){
  let mut h=History::new();let mut recent=Vec::new();let mut state=123u32;
  for _ in 0..20000{
   state=state.wrapping_mul(1664525).wrapping_add(1013904223);
   let key=(u64::from((state>>24)%3),u64::from((state>>16)%4),[(state>>8)%3,state%3]);
   let same=recent.len()>=3&&recent[recent.len()-3..].iter().all(|x|*x==key);
   assert_eq!(h.admitted(key),same);
   match state%11{
    0=>{h.reset();recent.clear()},
    1|2=>{}, // pending or failed draw gives no credit
    _=>{h.complete(key);recent.push(key)}
   }
  }
 }
}
