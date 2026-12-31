// SPDX-License-Identifier: Apache-2.0
#[path="queue.rs"]mod queue;
use queue::{TickQueue,Sorted,Wheel,Error,Event,Token,Schedule,WHEEL_SIZE};
use std::collections::HashMap;
type K=(i32,u16);
fn rnd(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
struct Ref{now:u64,serial:u64,cap:usize,map:HashMap<K,(u64,i16,u64)>}
impl Ref{
 fn schedule(&mut self,k:K,d:u64,p:i16)->Result<Schedule<K>,Error>{
  if d<self.now{return Err(Error::PastDue)}
  if let Some(&(_,_,serial))=self.map.get(&k){return Ok(Schedule::Duplicate(Token{key:k,serial}))}
  if self.map.len()==self.cap{return Err(Error::Capacity)}
  let serial=self.serial;self.serial=self.serial.checked_add(1).unwrap();self.map.insert(k,(d,p,serial));
  Ok(Schedule::Inserted(Token{key:k,serial}))
 }
 fn after(&mut self,k:K,dt:u64,p:i16)->Result<Schedule<K>,Error>{let due=self.now.checked_add(dt).ok_or(Error::TickOverflow)?;self.schedule(k,due,p)}
 fn cancel(&mut self,t:Token<K>)->bool{
  if self.map.get(&t.key).is_some_and(|x|x.2==t.serial){self.map.remove(&t.key);true}else{false}
 }
 fn pop(&mut self)->Option<Event<K>>{
  let (&key,&(due,priority,serial))=self.map.iter().filter(|(_,v)|v.0==self.now).min_by_key(|(_,v)|(v.1,v.2))?;
  self.map.remove(&key);Some(Event{due,priority,serial,key})
 }
 fn advance(&mut self)->Result<u64,Error>{
  if self.map.values().any(|v|v.0==self.now){return Err(Error::PendingDue)}
  let n=self.now.checked_add(1).ok_or(Error::TickOverflow)?;self.now=n;Ok(n)
 }
}
fn compare_shape(a:&Sorted<K>,b:&Wheel<K>,r:&Ref){
 assert_eq!(a.now(),r.now);assert_eq!(b.now(),r.now);assert_eq!(a.len(),r.map.len());assert_eq!(b.len(),r.map.len());
 assert_eq!(a.physical_events(),a.len());assert_eq!(b.physical_events(),b.len());assert_eq!(a.index_entries(),a.len());assert_eq!(b.index_entries(),b.len());
 let far=r.map.values().filter(|v|v.0-r.now>=WHEEL_SIZE as u64).count();assert_eq!(b.overflow_len(),far);
 assert!(a.metrics().peak_live<=r.cap&&b.metrics().peak_live<=r.cap);
}
fn main(){
 let(mut total,mut popped,mut cancels,mut reentrant,mut wraps,mut errors)=(0u64,0u64,0u64,0u64,0u64,0u64);
 let mut seed=0xb7a98421f3;
 for (start,cap) in [(0,1),(0,17),(63,257),(64,64),(127,129),(u64::MAX-1000,128),(u64::MAX-64,127),(u64::MAX,16)]{
  let(mut a,mut b)=(Sorted::new(start,cap).unwrap(),Wheel::new(start,cap).unwrap());
  let mut r=Ref{now:start,serial:0,cap,map:HashMap::new()};let mut history=Vec::new();
  for step in 0..150000u64{
    let key=((rnd(&mut seed)%79)as i32-39,(rnd(&mut seed)%4)as u16);
    let priority=match step%9{0=>i16::MIN,1=>i16::MAX,_=>(rnd(&mut seed)%11)as i16-5};
    match rnd(&mut seed)%16{
     0..=5=>{
       let delay=match step%11{0=>0,1=>1,2=>62,3=>63,4=>64,5=>65,6=>127,7=>128,8=>4096,9=>u64::MAX,_=>rnd(&mut seed)%100};
       let x=r.after(key,delay,priority);assert_eq!(a.schedule_after(key,delay,priority),x);assert_eq!(b.schedule_after(key,delay,priority),x);
       if let Ok(Schedule::Inserted(t))=x{history.push(t);}if x.is_err(){errors+=1;}
     }
     6|7=>{
       let due=if step%2==0{r.now.saturating_sub(1)}else{r.now.saturating_add(rnd(&mut seed)%150)};
       let x=r.schedule(key,due,priority);assert_eq!(a.schedule(key,due,priority),x);assert_eq!(b.schedule(key,due,priority),x);
       if let Ok(Schedule::Inserted(t))=x{history.push(t);}if x.is_err(){errors+=1;}
     }
     8|9=>{
       let t=if !history.is_empty()&&step%2==0{history[(rnd(&mut seed)as usize)%history.len()]}else{Token{key,serial:u64::MAX}};
       let x=r.cancel(t);assert_eq!(a.cancel(t),x);assert_eq!(b.cancel(t),x);cancels+=1;
     }
     10..=12=>{
       let e=r.pop();assert_eq!(a.pop_due(),e);assert_eq!(b.pop_due(),e);
       if let Some(e)=e{popped+=1;assert!(!a.cancel(e.token())&&!b.cancel(e.token()));
         if step%5==0{
          let x=r.schedule(e.key,r.now,priority);assert_eq!(a.schedule(e.key,r.now,priority),x);assert_eq!(b.schedule(e.key,r.now,priority),x);
          assert!(!a.cancel(e.token())&&!b.cancel(e.token()));
          if let Ok(Schedule::Inserted(t))=x{history.push(t);reentrant+=1;}
         }
       }
     }
     _=>{
       let old=r.now;let x=r.advance();assert_eq!(a.advance(),x);assert_eq!(b.advance(),x);if x.is_err(){errors+=1;}if r.now!=old&&r.now%64==0{wraps+=1;}
     }
    }
    if step%23==0{compare_shape(&a,&b,&r);}
    total+=1;
  }
  for t in history{let x=r.cancel(t);assert_eq!(a.cancel(t),x);assert_eq!(b.cancel(t),x);}
  compare_shape(&a,&b,&r);assert_eq!(r.map.len(),0);
 }
 // Directed near/far horizon and wrap: all delays at 64 boundaries, with
 // cancellation after promotion and same-tick reschedules.
 for start in [0u64,63,u64::MAX-1400]{
   let mut a=Sorted::new(start,1024).unwrap();let mut b=Wheel::new(start,1024).unwrap();
   let mut r=Ref{now:start,serial:0,cap:1024,map:HashMap::new()};
   let mut ts=Vec::new();
   for delay in 0..=1023u64{let k=(delay as i32,0);let pr=(delay%5)as i16;let d=start+delay;
      let x=r.schedule(k,d,pr);assert_eq!(a.schedule(k,d,pr),x);assert_eq!(b.schedule(k,d,pr),x);
      if let Ok(Schedule::Inserted(t))=x{ts.push(t);}
   }
   for i in 0..1024{
     if i%7==0&&i+63<1024{let t=ts[i+63];let x=r.cancel(t);assert_eq!(a.cancel(t),x);assert_eq!(b.cancel(t),x);}
     let e=r.pop();assert_eq!(a.pop_due(),e);assert_eq!(b.pop_due(),e);
     let x=r.advance();assert_eq!(a.advance(),x);assert_eq!(b.advance(),x);compare_shape(&a,&b,&r);total+=1;
   }
   assert_eq!(b.len(),0);
 }
 println!("PASS {total} independent schedule/cancel/pop/advance operations, {popped} exact emitted events, {cancels} stale/live cancels, {reentrant} same-tick reschedules, {wraps} wheel wraps, {errors} exact rejection outcomes");
}
