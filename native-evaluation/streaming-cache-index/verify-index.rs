// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
use owner::{Key,Stamp,residency::MAX_COORD};
use section_play::Frame;
use mesh::Signature;
use key_index::{KeyIndex,Error};
fn rng(s:&mut u64)->u32{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1);(*s>>32)as u32}
fn sig(k:Key,w:u64,g:u64,rev:u64)->Signature{
 let center=Stamp{window:w,key:k,generation:g,revision:rev};
 Signature{center,neighbors:std::array::from_fn(|f|if f%2==0{Some(Stamp{window:w,key:Key{x:k.x+1,z:k.z},generation:g.wrapping_add(f as u64),revision:rev})}else{None}),policy:[w as u8;32]}
}
fn keys(f:Frame,r:i32)->Vec<Key>{let c=f.center();(c.x-r..=c.x+r).flat_map(|x|(c.z-r..=c.z+r).map(move|z|Key{x,z})).collect()}
fn main(){
 let mut rng_state=17u64;let mut generation=0u64;let mut checks=0usize;let mut moves=0;let mut removes=0;let mut inserts=0;let mut misses=0;
 let mut idx=KeyIndex::new();let mut entries:Vec<Signature>=Vec::new();
 // Owner and radius transitions, signed and exact supported far edges,
 // repeated random swap-remove/index rebases and low/full caps.
 for owner in 1..=16u64{
  let r=(owner%4)as i32;let layer=(owner as i32%3)-1;let bound=MAX_COORD-r;
  while !entries.is_empty(){let i=(rng(&mut rng_state)as usize)%entries.len();idx.remove(i,&entries).unwrap();entries.swap_remove(i);removes+=1;}
  let mut center=match owner%4{0=>Key{x:0,z:0},1=>Key{x:-bound,z:bound},2=>Key{x:bound,z:-bound},_=>Key{x:-15,z:7}};
  for turn in 0..100usize{
   if turn!=0&&turn%9==0{center=Key{x:((rng(&mut rng_state)as i32)%5000).clamp(-bound,bound),z:((rng(&mut rng_state)as i32)%5000).clamp(-bound,bound)};}
   else{center=Key{x:(center.x+(rng(&mut rng_state)%3)as i32-1).clamp(-bound,bound),z:(center.z+(rng(&mut rng_state)%3)as i32-1).clamp(-bound,bound)};}
   let f=Frame::new(center,r as u8,layer).unwrap();
   let mut i=0;while i<entries.len(){if !f.contains(entries[i].center.key)||rng(&mut rng_state)%4==0{idx.remove(i,&entries).unwrap();entries.swap_remove(i);removes+=1;}else{i+=1;}}
   idx.bind(f,r,owner,&entries).unwrap();moves+=1;
   let mut ks=keys(f,r);
   // Random insertion order and varied low/rich desired capacity.
   for i in (1..ks.len()).rev(){let j=rng(&mut rng_state)as usize%(i+1);ks.swap(i,j);}
   let cap=(rng(&mut rng_state)as usize%(ks.len()+1)).max(entries.len());
   for k in &ks{
    if entries.len()>=cap{break}
    if entries.iter().any(|e|e.center.key==*k){continue}
    generation+=1;let s=sig(*k,owner,generation,0);
    idx.insert(f,r,&s,entries.len()).unwrap();entries.push(s);inserts+=1;
   }
   idx.verify(f,r,owner,&entries).unwrap();
   for k in ks{
    if let Some(i)=entries.iter().position(|e|e.center.key==k){
        let s=entries[i];assert_eq!(idx.lookup(f,r,&s,&entries),Ok(Some(i)));checks+=1;
        let mut stale=s;stale.center.revision+=1;assert_eq!(idx.lookup(f,r,&stale,&entries),Err(Error::Stale));checks+=1;
        let mut stale=s;stale.policy[0]^=1;assert_eq!(idx.lookup(f,r,&stale,&entries),Err(Error::Stale));checks+=1;
        let mut stale=s;stale.center.window=owner+99;assert_eq!(idx.lookup(f,r,&stale,&entries),Err(Error::Owner));checks+=1;
        let mut stale=s;stale.neighbors[0]=None;assert_eq!(idx.lookup(f,r,&stale,&entries),Err(Error::Stale));checks+=1;
        // Duplicate valid key cannot be inserted.
        if entries.len()<(2*r as usize+1).pow(2){assert_eq!(idx.insert(f,r,&s,entries.len()),Err(Error::Collision));checks+=1;}
        assert_eq!(idx.lookup(f,r,&s,&entries),Ok(Some(i)));
    }else{
        assert_eq!(idx.lookup(f,r,&sig(k,owner,generation,0),&entries),Ok(None));misses+=1;checks+=1;
    }
   }
   let bad_frame=Frame::new(center,r as u8,layer+1).unwrap();
   assert_eq!(idx.lookup(bad_frame,r,&sig(center,owner,generation,0),&entries),Err(Error::Frame));
   assert_eq!(idx.bind(f,4,owner,&entries),Err(Error::Frame));
   assert_eq!(idx.bind(f,r,0,&entries),Err(Error::Owner));
   assert_eq!(idx.remove(entries.len(),&entries),Err(Error::Bounds));
   idx.verify(f,r,owner,&entries).unwrap();
  }
 }
 // Explicit duplicate and wrong-owner rebind rollback; same binding
 // cannot mutate through unsafe input, caller owns exact mutation checks.
 while !entries.is_empty(){let i=entries.len()-1;idx.remove(i,&entries).unwrap();entries.pop();}
 let f=Frame::new(Key{x:-3,z:-5},3,0).unwrap();idx.bind(f,3,100,&entries).unwrap();
 let a=sig(Key{x:-3,z:-5},100,1,0);idx.insert(f,3,&a,0).unwrap();entries.push(a);
 let next=Frame::new(Key{x:-2,z:-5},3,0).unwrap();
 assert_eq!(idx.bind(next,3,100,&[a,a]),Err(Error::Collision));
 assert_eq!(idx.bind(next,3,101,&entries),Err(Error::Owner));
 assert_eq!(idx.lookup(f,3,&a,&entries),Ok(Some(0)));
 idx.verify(f,3,100,&entries).unwrap();
 idx.remove(0,&entries).unwrap();entries.clear();idx.reset();
 assert_eq!(idx.lookup(f,3,&a,&entries),Err(Error::Owner));
 println!("PASS {moves} actual Frame binds, {inserts} inserts, {removes} swap removals, {checks} exact lookup/refusal checks ({misses} misses), invalid/stale/foreign/duplicate/rebind rollback; fixed {} B index",idx.bytes());
}
