// Independent specification: full ordering, enumerate individual sections and
// erase a section only after admission. It does not use nearest_first or mask.from.
fn oracle(e:&mut Engine,w:&mut World,budget:bool){
 let soft=SOFT.load(std::sync::atomic::Ordering::Relaxed);
 let lr=(e.workers*4).saturating_sub(e.lighting.len());
 w.dirty_light.retain(|k|w.chunks.contains_key(k));
 let mut lights:Vec<_>=w.dirty_light.iter().copied().filter(|&(x,z)|near(x,z).all(|k|w.chunks.contains_key(&k))).collect();
 lights.sort_by_key(|&(x,z)|(e.rank(x,z),x,z));
 for (x,z) in lights.into_iter().take(lr){if w.fail_light.contains(&(x,z)){continue;}
 w.dirty_light.remove(&(x,z));e.sequence+=1;e.lighting.insert((x,z),e.sequence);e.light_snapshots.insert((x,z),e.light_edit_sequence);
 e.jobs.push((Some((x,z)),1,Job::Light(x,z,(),e.sequence,e.sky_light)));}
 let mut ready=vec![];
 let cols=w.dirty_sections.0.clone();
 for ((x,z),m) in cols {if !w.chunks.contains_key(&(x,z)){w.dirty_sections.0.remove(&(x,z));continue;}
 if !e.in_view(x,z){for y in 0..256{if m.contains(y){e.waiting.insert((x,y as i32,z));}}w.dirty_sections.0.remove(&(x,z));continue;}
 if near(x,z).all(|k|e.lit.contains(&k)&&!e.lighting.contains_key(&k)){ready.push((e.rank(x,z),x,z,m));}}
 let room=(e.workers*32).saturating_sub(e.meshing.len()+e.upload_backlog);
 ready.sort_by_key(|&(d,x,z,_)|(d,x,z));let mut slots=room;
 for (_,x,z,m) in ready.into_iter().take(room){if (budget||soft)&&slots==0{break;}
 if w.fail_mesh.contains(&(x,z))||!near(x,z).all(|k|w.chunks.contains_key(&k)){continue;}
 if soft{slots=slots.saturating_sub(m.len());}
 for y in 0..256{if !m.contains(y){continue;}if budget&&slots==0{break;}
 let k=(x,y as i32,z);let first=e.meshed.insert((x,z));e.sequence+=1;e.meshing.insert(k,e.sequence);e.jobs.push((Some((x,z)),if first{2}else{0},Job::Mesh(x,y as i32,z,(),e.sequence,e.settings())));
 w.dirty_sections.0.get_mut(&(x,z)).unwrap().remove(y);if budget{slots-=1;}}
 if w.dirty_sections.0[&(x,z)].is_empty(){w.dirty_sections.0.remove(&(x,z));}}
}
fn check(e:&mut Engine,w:&mut World,b:bool)->(usize,usize,usize){
 let (mut expected,mut world)=(e.clone(),w.clone());expected.jobs.clear();e.jobs.clear();let room=(32*e.workers).saturating_sub(e.meshing.len()+e.upload_backlog);
 oracle(&mut expected,&mut world,b);e.actual(w);
 assert_eq!(*w,world);assert_eq!(e.jobs,expected.jobs);assert_eq!(e.meshing,expected.meshing);assert_eq!(e.waiting,expected.waiting);assert_eq!(e.lighting,expected.lighting);assert_eq!(e.meshed,expected.meshed);assert_eq!(e.sequence,expected.sequence);assert_eq!(e.light_snapshots,expected.light_snapshots);
 let m=e.jobs.iter().filter(|j|matches!(j.2,Job::Mesh(..))).count();if b{assert!(m<=room);}if SOFT.load(std::sync::atomic::Ordering::Relaxed){assert!(m<=if room==0{0}else{room+255});} (room,m,e.jobs.len()-m)
}
fn init(size:i32)->(Engine,World){let mut e=Engine{workers:1,view:99,light_edit_sequence:4,sky_light:true,biome_blend:true,opaque_ice:true,..Default::default()};let mut w=World::default();
 for x in -size..=size{for z in -size..=size{w.chunks.insert((x,z),());e.lit.insert((x,z));}}(e,w)}
fn advance(e:&mut Engine){e.meshing.clear();e.lighting.clear();}
fn rng(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
static SOFT:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
fn main(){
 let soft=std::env::args().nth(1).unwrap()=="soft";SOFT.store(soft,std::sync::atomic::Ordering::Relaxed);
 let b=std::env::args().nth(1).unwrap()=="budget";
 // Exhausted worker and upload rooms must not discard dirty local work, even as
 // missing columns are removed and nonvisible ones are transferred to waiting.
 let(mut e,mut w)=init(4);e.view=1;e.upload_backlog=32;
 for i in 0..4{e.lighting.insert((200+i,200),0);}
 for x in [-1,0,1,2,7]{w.dirty_sections.put(x,1,0);w.dirty_light.insert((x,0));}
 let (_,m,l)=check(&mut e,&mut w,b);assert_eq!((m,l),(0,0));assert!(e.waiting.contains(&(2,1,0)));assert!(!w.dirty_light.contains(&(7,0)));println!("saturation dirty_columns={} parked={} light_checks={} distance_calls={}",w.dirty_sections.0.len(),e.waiting.len(),e.light_checks.get(),e.dist_calls.get());
 // 32 available slots; 32 columns with 256 sections; expected drain exactly once.
 let(mut e,mut w)=init(20); for x in -16..16{w.dirty_sections.insert_column_mask((x,0),SectionMask::ALL);}
 let(_,first,_)=check(&mut e,&mut w,b);let mut issued=first;let mut ticks=1;
 let mut seen=Set::new();for (_,_,j) in &e.jobs{if let Job::Mesh(x,y,z,..)=j {assert!(seen.insert((*x,*y,*z)));}}
 while !w.dirty_sections.0.is_empty(){advance(&mut e);let(_,m,_)=check(&mut e,&mut w,b);assert!(m>0);issued+=m;ticks+=1;for (_,_,j) in &e.jobs{if let Job::Mesh(x,y,z,..)=j {assert!(seen.insert((*x,*y,*z)));}}}
 assert_eq!(issued,8192);assert_eq!(seen.len(),issued);println!("wide initial={} total={} ticks={}",first,issued,ticks);
 // Border indices, failed nearest region and changes in priority; detached old
 // requests must not hide a newly edited section. State transitions bound only
 // this scheduling invocation; old in-flight payloads may remain elsewhere.
 let(mut e,mut w)=init(8);e.upload_backlog=29;
 for x in [-3,0,2,5]{for y in [0,1,62,63,64,127,128,191,192,254,255]{w.dirty_sections.put(x,y,0);}}
 w.fail_mesh.insert((0,0));check(&mut e,&mut w,b);assert!(w.dirty_sections.0.contains_key(&(0,0)));
 advance(&mut e);w.fail_mesh.clear();e.center=(2,0);check(&mut e,&mut w,b);
 let first=e.jobs.iter().find_map(|(_,_,j)|if let Job::Mesh(x,y,z,_,seq,_)=j{Some((*x,*y,*z,*seq))}else{None}).unwrap();w.dirty_sections.put(first.0,first.1 as usize,first.2);e.upload_backlog=0;check(&mut e,&mut w,b);assert!(e.meshing[&(first.0,first.1,first.2)]>first.3);
 // Stress a single hot key: the in-flight map replaces its sequence. A one-slot
 // per-update limit is not a lifetime payload cap or a fairness guarantee.
 if b{
 let(mut h,mut v)=init(3);h.upload_backlog=31;v.dirty_sections.put(0,0,0);v.dirty_sections.put(0,255,0);
 let mut seqs=Set::new();
 for t in 0..25{if t>0{h.upload_backlog=30;v.dirty_sections.put(0,0,0);}
 let(room,m,_)=check(&mut h,&mut v,b);assert_eq!((room,m),(1,1));assert!(v.dirty_sections.0[&(0,0)].contains(255));assert_eq!(h.meshing.len(),1);seqs.insert(h.meshing[&(0,0,0)]);}
 assert_eq!(seqs.len(),25);h.meshing.clear();h.upload_backlog=31;let (_,m,_)=check(&mut h,&mut v,b);
 assert_eq!(m,1);assert!(h.meshing.contains_key(&(0,255,0)));println!("repeated_hot_key=25 unique_inflight=1 high_section_deferred=25 drains_after_churn=1");
 }
 if soft{let(mut e,mut w)=init(3);e.upload_backlog=31;
 w.dirty_sections.insert_column_mask((0,0),SectionMask::ALL);let (r,m,_)=check(&mut e,&mut w,b);
 assert_eq!((r,m),(1,256));assert!(w.dirty_sections.0.is_empty());println!("tight bound reached: initial_room=1 dispatched=256 high_section_included=true");}
 // With active failure/cancellation/edits, check each step versus oracle rather than assume baseline trace identity.
 let mut passes=0usize;let(mut sum_mesh,mut sum_light)=(0,0);
 for seed in 1..=12 {let(mut e,mut w)=init(7);let mut s=0x123458913u64*seed;
 for t in 0..96{e.view=3+(rng(&mut s)%5)as i32;e.center=((rng(&mut s)%9)as i32-4,(rng(&mut s)%9)as i32-4);e.workers=1+(rng(&mut s)%3)as usize;
 e.upload_backlog=match t%6{0=>e.workers*32,1=>e.workers*32-1,2=>e.workers*32+8,_=>(rng(&mut s)%48)as usize};
 e.meshing.retain(|_,_|rng(&mut s)%5==0);e.lighting.retain(|_,_|rng(&mut s)%3==0);
 let waiting=std::mem::take(&mut e.waiting);for (x,y,z) in waiting{if e.in_view(x,z){w.dirty_sections.put(x,y as usize,z)}else{e.waiting.insert((x,y,z));}}
 w.fail_mesh.clear();w.fail_light.clear();
 for _ in 0..32{let x=(rng(&mut s)%13)as i32-6;let z=(rng(&mut s)%13)as i32-6;let c=(x,z);w.dirty_sections.put(x,(rng(&mut s)%256)as usize,z);
 match rng(&mut s)%12 {0=>{w.chunks.remove(&c);},1=>{w.chunks.insert(c,());},2=>{e.lit.remove(&c);},3=>{e.lit.insert(c);},4=>{w.dirty_light.insert(c);},5=>{w.fail_light.insert(c);},6=>{w.fail_mesh.insert(c);},_=>{}}}
 let(_,m,l)=check(&mut e,&mut w,b);sum_mesh+=m;sum_light+=l;passes+=1;
 }}
 println!("seeded {} passes; mesh={} light={}",passes,sum_mesh,sum_light);
}
