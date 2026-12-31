type Record=(u32,u64,u64);
struct World{
 a:Arena,d:Device,e:wgpu::CommandEncoder,h:BTreeMap<u32,Record>,flight:Vec<(u32,Vec<wgpu::Buffer>)>,frame:u32,events:u64,digest:u64,
 peak_pages:u64,peak_live:u64,sidecheck:bool,
}
impl World{
 fn new(first_mib:u64,side:bool)->Self{
   let d=Device::default();d.max_side.set(128*M);
   let mut w=Self{a:Arena{pages:vec![],stride:STRIDE,page_limit:256*M/STRIDE,growth_limit:Some(32*M/STRIDE),spare:None,keeps_spare:true,initial_capacity:first_mib*M/STRIDE,usage:wgpu::BufferUsages,closing:None,spilled:false,sources_enabled:side},d,e:Default::default(),h:BTreeMap::new(),flight:vec![],frame:0,events:0,digest:0,peak_pages:0,peak_live:0,sidecheck:side};
   w.a.prewarm(&w.d);w
 }
 // Independent ownership bitmap, built only from external returned handles.
 fn owners(&self,p:u32,cap:u64)->Vec<u32>{
    let mut o=vec![0;(cap/GRAIN)as usize];
    for(&id,&(page,start,v))in &self.h{if page==p{
       let sp=Arena::span(v).min(self.a.page_limit);
       for x in &mut o[(start/GRAIN)as usize..((start+sp)/GRAIN)as usize]{assert_eq!(*x,0);*x=id;}
    }}o
 }
 fn first_existing(&self,sp:u64)->Option<(u32,u64)>{
    for(i,p)in self.a.pages.iter().enumerate(){let Some(p)=p else{continue};if Some(i as u32)==self.a.closing(){continue}
       let need=sp/GRAIN;let mut zeros=0;
       for(j,id)in self.owners(i as u32,p.capacity).into_iter().enumerate(){if id==0{zeros+=1}else{zeros=0};if zeros==need{return Some((i as u32,(j as u64+1-need)*GRAIN));}}
    }None
 }
 fn alloc(&mut self,id:u32,v:u64){
   assert!(id!=0&&!self.h.contains_key(&id));
   let expected=self.first_existing(Arena::span(v).min(self.a.page_limit));
   let pos=self.a.alloc(&self.d,&mut self.e,v).expect("all scripted requests expected to succeed");
   if let Some(first)=expected{assert_eq!(pos,first);}
   let span=Arena::span(v).min(self.a.page_limit);
   let p=self.a.pages[pos.0 as usize].as_ref().unwrap();
   assert_eq!(pos.1%GRAIN,0);assert!(pos.1+span<=p.capacity);
   for b in std::iter::once(&p.buffer).chain(p.sources.iter()){
     b.0.ids.borrow_mut()[(pos.1/GRAIN)as usize..((pos.1+span)/GRAIN)as usize].fill(id);
   }
   self.h.insert(id,(pos.0,pos.1,v));
   self.events+=1;self.observe();
 }
 fn free(&mut self,id:u32){let(p,s,v)=self.h.remove(&id).unwrap();self.a.release(p,s,v);}
 fn observe(&mut self){self.peak_pages=self.peak_pages.max(self.a.pages.iter().flatten().count()as u64);self.peak_live=self.peak_live.max(self.a.bytes());}
 fn verify(&mut self){
   let mut cnt=vec![0u64;self.a.pages.len()];let mut tick=0u64;
   for (&id,&(p,s,v)) in &self.h{
      let page=self.a.pages[p as usize].as_ref().unwrap();let sp=Arena::span(v).min(self.a.page_limit);cnt[p as usize]+=sp;
      let mut buffers=vec![&page.buffer];if self.sidecheck{buffers.extend(page.sources.iter());}
      for b in buffers{assert!(b.0.ids.borrow()[(s/GRAIN)as usize..((s+sp)/GRAIN)as usize].iter().all(|x|*x==id));}
      tick=tick.wrapping_mul(16777619)^(id as u64^v.rotate_left(32));
   }
   for(i,p)in self.a.pages.iter().enumerate(){if let Some(page)=p{assert_eq!(self.a.used(i as u32),cnt[i]);
      let mut owners=self.owners(i as u32,page.capacity);for(&start,&len)in &page.free.0{
         assert_eq!(start%GRAIN,0);assert_eq!(len%GRAIN,0);assert!(len>0&&start+len<=page.capacity);
         for slot in &mut owners[(start/GRAIN)as usize..((start+len)/GRAIN)as usize]{assert_eq!(*slot,0);*slot=u32::MAX;}
      }assert!(!owners.contains(&0));
   }}
   self.digest=self.digest.rotate_left(9)^tick;
 }
 fn end(&mut self){
   self.verify(); self.frame+=1;
   let to_retire=self.a.trim(); if !to_retire.is_empty(){self.flight.push((self.frame+4,to_retire));}
   let copied=std::mem::take(&mut self.e.0);if !copied.is_empty(){self.flight.push((self.frame+2,copied));}
   self.flight.retain(|(due,_)|*due>self.frame);self.observe();
 }
 fn report(&self,n:&str){let s=&self.d.stats;println!("{n},{},{},{},{},{},{},{},{},{},{},{},{},{}",self.frame,self.events,s.copies.get(),s.copy_n.get(),self.peak_live,s.peak.get(),self.peak_pages,self.a.bytes(),self.a.pages.iter().flatten().count(),s.made.get(),s.fail_geom.get(),s.fail_side.get(),self.digest);}
}
fn vb(m:u64)->u64{m*M/STRIDE}
fn targeted(n:&str){
 let side=matches!(n,"unfit_sources"|"source_max"|"sidecar_failure");let mut w=World::new(24,side);
 if n=="source_max"{w.d.max_side.set(24*M/STRIDE*2);}
 if n=="sidecar_failure"{w.sidecheck=false;}
 match n {
 "unfit"|"unfit_sources"|"future_regression"|"oversized"=>{
    w.alloc(1,vb(24));w.end();w.alloc(2,if n=="oversized"{vb(48)}else if n=="future_regression"{vb(32)}else{vb(10)});w.end();
    if n=="future_regression"{w.alloc(3,vb(8));w.end();}
 }
 "exact_tail"|"rounded_fit"|"source_max"|"sidecar_failure"=>{
   w.alloc(1,vb(22));w.end();if n=="sidecar_failure"{w.d.deny_side_count.set(1);}
   w.alloc(2,if n=="rounded_fit"{vb(10)-GRAIN+1}else{vb(10)});w.end();
 }
 "interior_hole"=>{
    w.alloc(1,vb(8));w.alloc(2,vb(8));w.alloc(3,vb(8));w.free(1);w.end();w.alloc(4,vb(10));w.end();
 }
 "closing"=>{
   w.alloc(1,vb(22));w.end();w.a.close(0);w.alloc(2,vb(10));assert_ne!(w.h[&2].0,0);w.end();w.a.reopen();
 }
 "zero_and_limit"=>{
   w.alloc(1,0);w.free(1);w.end();w.alloc(2,256*M/STRIDE+1);w.end();
 }
 "spare_and_slots"=>{
   w.alloc(1,vb(22));w.a.close(0);w.alloc(2,vb(12));w.a.reopen();w.end();w.free(1);w.end();
   assert!(w.a.spare.is_some()&&w.a.has_page(1)&&!w.a.has_page(0));
   w.a.close(1);
   w.free(2);w.end();assert!(w.a.closing().is_none());w.alloc(3,0);w.end();assert_eq!(w.h[&3].0,0);
 }
 "all_fail"=>{
   w.alloc(1,vb(22));w.end();w.d.deny_geom_bytes.set(0);w.d.deny_geom_count.set(3);
   assert!(w.a.alloc(&w.d,&mut w.e,vb(10)).is_none());w.end();assert_eq!(w.a.pages.len(),1);
 }
 "fallback_fit"=>{
    w.alloc(1,vb(22));w.end();w.d.deny_geom_bytes.set(32*M);w.d.deny_geom_count.set(2);w.alloc(2,vb(10));w.end();
 }
 _=>unreachable!()
 }
 w.report(n);
}
fn random(s:&mut u64)->u32{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(*s>>32)as u32}
fn flight(n:&str,seed:u64,mixed:bool,teleport:bool){
 let mut r=seed;let mut w=World::new(2,mixed);let mut ids=std::collections::VecDeque::new();let mut next=1;
 for frame in 0..200{
   if teleport && frame>0&&frame%30==0 {
      let all=std::mem::take(&mut w.h);w.a.release_all(all.into_values());ids.clear();w.end();
   }
   let arrivals=4+(random(&mut r)%6);
   for _ in 0..arrivals{
     let x=random(&mut r);let v=if mixed&&frame%37==13&&x%3==0{vb(10+(x%11)as u64)+(x%64)as u64}
         else if x%20==0{(12000+x%60000)as u64}
         else{(100+x%6000)as u64};
     w.alloc(next,v);ids.push_back(next);next+=1;
   }
   // Re-mesh: replace one known section, then release its old range within the batch.
   if frame%3==0 && !ids.is_empty(){let old=ids.pop_front().unwrap();let v=w.h[&old].2;w.alloc(next,v+1);ids.push_back(next);next+=1;w.free(old);}
   while ids.len()>96{let id=ids.pop_front().unwrap();w.free(id);}
   w.end();
 }
 w.report(n);
}
fn main(){
 println!("case,frames,allocs,copies_B,copy_calls,peak_live_B,peak_with_refs_B,peak_pages,end_live_B,end_pages,created,fail_geom,fail_side,digest");
 for n in ["unfit","exact_tail","rounded_fit","unfit_sources","interior_hole","future_regression","closing","fallback_fit","sidecar_failure","source_max","oversized","zero_and_limit","spare_and_slots","all_fail"]{targeted(n);}
 for i in 1..=8{for(n,seed,mix,tele)in [("regular_flight",i,false,false),("mixed_remesh",i,true,false),("batch_teleport",i,true,true)]{flight(&format!("{n}_{i}"),seed,mix,tele);}}
}
