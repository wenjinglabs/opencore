#![allow(dead_code)]
#[path="../native-world-slots/slots.rs"]pub mod slots;
pub use slots::manifest;
#[path="../native-mod-crafting/crafting.rs"]pub mod crafting;
#[path="pair.rs"]mod pair;
use pair::*;
use slots::{Catalog,Approval,PlayableTypedWorld,TypedSlots,TYPED_BYTES};
use crafting::{Inventory,Stack};
const DEMO:&str=include_str!("../native-mod-manifest/samples/native-demo.nmod");
const AMBER:&str="native_demo:amber_tile";const SLATE:&str="native_demo:slate_chunk";
const APPROVE:Approval=Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[1,2,3]};
const WORLD_RECORD:usize=HEADER;
const WORLD_BODY:usize=HEADER+RECORD_HEADER;
const INV_RECORD:usize=WORLD_BODY+TYPED_BYTES;
const INV_BODY:usize=INV_RECORD+RECORD_HEADER;
fn pack()->manifest::Pack{manifest::assemble(&[DEMO]).unwrap()}
fn cat(p:&manifest::Pack)->Catalog{Catalog::new(p,&[APPROVE]).unwrap()}
fn world(p:&manifest::Pack,slot:u8)->PlayableTypedWorld{
 let w=TypedSlots::new(cat(p)).new_snapshot(slot,7).unwrap();PlayableTypedWorld::from_snapshot(slot,&w,cat(p)).unwrap()
}
fn session(p:&manifest::Pack,slot:u8,count:u8)->Session{
 let amber=p.item_by_name(AMBER).unwrap();let slate=p.item_by_name(SLATE).unwrap();
 let inv=Inventory::from_slots(p,&[if count==0{None}else{Some(Stack{item:amber,count})},Some(Stack{item:slate,count:2}),None]).unwrap();
 Session::new(p,world(p,slot),inv).unwrap()
}
fn fix(b:&mut [u8]){let e=b.len()-4;let crc=slots::crc32(&b[..e]);b[e..].copy_from_slice(&crc.to_le_bytes())}
fn seq(b:&mut [u8],n:u64){
 b[8..16].copy_from_slice(&n.to_le_bytes());b[WORLD_RECORD+8..WORLD_BODY].copy_from_slice(&n.to_le_bytes());b[INV_RECORD+8..INV_BODY].copy_from_slice(&n.to_le_bytes());fix(b)
}
fn old_or_new(p:&manifest::Pack,b:&[u8],old:&[u8],next:&[u8]){
 let s=Session::load(1,p,cat(p),b).unwrap();assert!(b==old||b==next);
 let item=p.item_by_name(AMBER).unwrap();let occupied=s.world().solid(16,8,16);
 let remaining=s.inventory().total(p,item).unwrap();
 assert_eq!(remaining+u16::from(occupied),1);
 assert_eq!(s.generation(),if occupied{2}else{1});assert_eq!(s.save().unwrap(),b);
}
#[test]fn place_last_item_atomic_and_original_legacy_untouched(){
 let p=pack();let mut s=session(&p,1,1);
 let legacy=slots::legacy::World::new(19);let before_legacy=legacy.save();
 let item=p.item_by_name(AMBER).unwrap();let before=s.save().unwrap();
 assert_eq!(s.generation(),1);assert!(!s.world().solid(16,8,16));
 let wrev=s.world().revision();let irev=s.inventory().revision();
 assert_eq!(s.place(&p,item,16,8,16),Ok(Placement{generation:2,remaining:0}));
 assert_eq!(s.inventory().total(&p,item),Ok(0));
 assert_eq!(s.world().revision(),wrev+1);assert_eq!(s.inventory().revision(),irev+1);
 assert_eq!(s.world().get(16,8,16),Some(s.world().catalog().bind_item(&p,item).unwrap()));
 assert_eq!(s.inventory().get_slot(&p,0),Ok(None));assert_eq!(s.inventory().get_slot(&p,1).unwrap().unwrap().count,2);
 let after=s.save().unwrap();assert_ne!(after,before);
 assert_eq!(s.place(&p,item,17,8,16),Err(Error::Inventory(crafting::Error::Insufficient)));
 assert_eq!(s.save().unwrap(),after);
 let replay=Session::load(1,&p,cat(&p),&after).unwrap();assert_eq!(replay.save().unwrap(),after);
 assert_eq!(replay.generation(),2);assert_eq!(replay.world().revision(),1);assert_eq!(replay.inventory().revision(),1);
 assert_eq!(replay.inventory().total(&p,item),Ok(0));assert!(replay.world().solid(16,8,16));
 assert_eq!(legacy.save(),before_legacy);
 old_or_new(&p,&before,&before,&after);old_or_new(&p,&after,&before,&after);
}
#[test]fn all_validation_failure_paths_leave_both_and_revisions(){
 let p=pack();let mut s=session(&p,2,2);let item=p.item_by_name(AMBER).unwrap();let before=s.save().unwrap();
 let rw=s.world().revision();let ri=s.inventory().revision();
 let other=manifest::assemble(&[&DEMO.replace("1.0.0","1.0.1")]).unwrap();
 let foreign=other.item_by_name(AMBER).unwrap();
 assert_eq!(s.place(&other,foreign,16,8,16),Err(Error::PackMismatch));
 assert_eq!(s.place(&p,foreign,16,8,16),Err(Error::World(slots::Error::PackMismatch)));
 assert_eq!(s.place(&p,p.item_by_name(SLATE).unwrap(),16,8,16),Err(Error::World(slots::Error::UnsupportedMaterial)));
 assert_eq!(s.place(&p,item,16,0,16),Err(Error::Occupied));
 for (x,y,z) in [(-1,0,0),(32,10,1),(0,24,0),(0,0,32),(i32::MIN,1,i32::MAX)]{assert_eq!(s.place(&p,item,x,y,z),Err(Error::Bounds))}
 assert_eq!(s.save().unwrap(),before);assert_eq!(s.generation(),1);assert_eq!(s.world().revision(),rw);assert_eq!(s.inventory().revision(),ri);
 // Explicit inventory assignment with foreign pack fails.
 let inv=Inventory::new(&other,1).unwrap();assert!(matches!(Session::new(&p,world(&p,2),inv),Err(Error::PackMismatch)));
 let p2=manifest::assemble(&[&format!("{DEMO}item\tnative_demo:powder\t64\tplain\n")]).unwrap();
 let plain=p2.item_by_name("native_demo:powder").unwrap();
 let mut s2=Session::new(&p2,world(&p2,3),Inventory::from_slots(&p2,&[Some(Stack{item:plain,count:1})]).unwrap()).unwrap();
 let before=s2.save().unwrap();assert_eq!(s2.place(&p2,plain,16,8,16),Err(Error::World(slots::Error::NotBlockItem)));assert_eq!(s2.save().unwrap(),before);
 // Checked persistent generation overflow refuses without consuming stock.
 let mut max=s.save().unwrap();seq(&mut max,u64::MAX);
 let mut max=Session::load(2,&p,cat(&p),&max).unwrap();let b=max.save().unwrap();
 assert_eq!(max.place(&p,item,16,8,16),Err(Error::GenerationLimit));assert_eq!(max.save().unwrap(),b);
}
#[test]fn envelope_strict_bounds_types_records_and_inner_codecs(){
 let p=pack();let c=cat(&p);let s=session(&p,1,1);let good=s.save().unwrap();
 assert_eq!(good.len(),MIN_BYTES+12);assert_eq!(&good[..8],b"NWP1\x01\x01\x00\x00");
 assert_eq!(&good[WORLD_RECORD..WORLD_RECORD+4],b"VXS2");assert_eq!(&good[INV_RECORD..INV_RECORD+4],b"NMIN");
 assert_eq!(&good[WORLD_BODY..INV_RECORD],s.world().save().unwrap());assert_eq!(&good[INV_BODY..good.len()-4],s.inventory().save());
 assert_eq!(validate(1,&p,&c,&good),Ok(Info{slot:1,generation:1,inventory_bytes:56}));
 assert_eq!(validate(0,&p,&c,&good),Err(Error::Slot));assert_eq!(validate(4,&p,&c,&good),Err(Error::Slot));assert_eq!(validate(2,&p,&c,&good),Err(Error::Header));
 let mut b=good.clone();b.push(0);fix(&mut b);assert_eq!(validate(1,&p,&c,&b),Err(Error::Length));
 let mut b=good.clone();b[WORLD_BODY]^=1;assert_eq!(validate(1,&p,&c,&b),Err(Error::Checksum));
 for(offset,e)in [(0,Error::Header),(4,Error::Header),(5,Error::Header),(6,Error::Header),(7,Error::Header),(8,Error::Generation),(16,Error::PackMismatch),(48,Error::RegistryMismatch),(80,Error::PolicyMismatch),(WORLD_RECORD,Error::RecordType),(WORLD_RECORD+4,Error::Length),(WORLD_RECORD+8,Error::Generation),(INV_RECORD,Error::RecordType),(INV_RECORD+4,Error::Length),(INV_RECORD+8,Error::Generation)]{
  let mut b=good.clone();b[offset]^=1;fix(&mut b);assert_eq!(validate(1,&p,&c,&b),Err(e),"offset={offset}");
 }
 let mut b=good.clone();b[WORLD_RECORD+4..WORLD_RECORD+8].copy_from_slice(&u32::MAX.to_le_bytes());fix(&mut b);assert_eq!(validate(1,&p,&c,&b),Err(Error::Length));
 let mut b=good.clone();b[INV_RECORD+4..INV_RECORD+8].copy_from_slice(&u32::MAX.to_le_bytes());fix(&mut b);assert_eq!(validate(1,&p,&c,&b),Err(Error::Length));
 let mut b=good.clone();b[WORLD_BODY]^=1;fix(&mut b);assert_eq!(validate(1,&p,&c,&b),Err(Error::World(slots::Error::Header)));
 let mut b=good.clone();b[INV_BODY]^=1;fix(&mut b);assert_eq!(validate(1,&p,&c,&b),Err(Error::Inventory(crafting::Error::Header)));
 let mut b=good.clone();b[WORLD_BODY+112..WORLD_BODY+114].copy_from_slice(&0u16.to_le_bytes());fix(&mut b[WORLD_BODY..INV_RECORD]);fix(&mut b);
 assert_eq!(validate(1,&p,&c,&b),Err(Error::World(slots::Error::UnknownCode)));
 let mut b=good.clone();b[INV_BODY+40..INV_BODY+42].copy_from_slice(&65535u16.to_le_bytes());let e=b.len()-4;fix(&mut b[INV_BODY..e]);fix(&mut b);
 assert_eq!(validate(1,&p,&c,&b),Err(Error::Inventory(crafting::Error::UnknownItem)));
 let mut b=good.clone();b[INV_BODY+42]=255;let e=b.len()-4;fix(&mut b[INV_BODY..e]);fix(&mut b);
 assert_eq!(validate(1,&p,&c,&b),Err(Error::Inventory(crafting::Error::Count)));
 let other=manifest::assemble(&[&DEMO.replace("1.0.0","1.0.1")]).unwrap();
 assert_eq!(validate(1,&other,&cat(&other),&good),Err(Error::PackMismatch));
 let changed=Catalog::new(&p,&[Approval{canonical:APPROVE.canonical,rgb:[3,2,1]}]).unwrap();
 assert_eq!(validate(1,&p,&changed,&good),Err(Error::PolicyMismatch));
 for n in [0,1,64]{let v=Session::new(&p,world(&p,3),Inventory::new(&p,n).unwrap()).unwrap().save().unwrap();
  assert_eq!(v.len(),MIN_BYTES+4*n);assert_eq!(validate(3,&p,&c,&v).unwrap().inventory_bytes,44+4*n);
 }
 assert_eq!(MAX_BYTES,MIN_BYTES+4*64);
}
#[test]fn old_new_publication_model_partial_and_mixed_reopen(){
 let p=pack();let c=cat(&p);let mut s=session(&p,1,1);let old=s.save().unwrap();
 let item=p.item_by_name(AMBER).unwrap();s.place(&p,item,16,8,16).unwrap();let next=s.save().unwrap();assert_eq!(old.len(),next.len());
 // Atomic in-memory publication model ONLY: incomplete stage never replaces
 // committed bytes. After complete validation, one owned byte buffer moves.
 let mut committed=old.clone();
 for cut in [0,1,8,16,HEADER,WORLD_RECORD+8,WORLD_BODY,WORLD_BODY+112,INV_RECORD,INV_BODY,INV_BODY+44,next.len()-4,next.len()-1]{
  assert!(validate(1,&p,&c,&next[..cut]).is_err());
  old_or_new(&p,&committed,&old,&next);assert_eq!(committed,old);
 }
 let mut staged=Some(next.clone());old_or_new(&p,&committed,&old,&next);
 assert_eq!(validate(1,&p,&c,staged.as_ref().unwrap()).unwrap().generation,2);
 committed=staged.take().unwrap();assert!(staged.is_none());old_or_new(&p,&committed,&old,&next);assert_eq!(committed,next);
 // Torn equal-length prefix/suffix replacements: either exact old/new or
 // strict reject. Test all changed byte boundaries plus deterministic random.
 let mut cuts=vec![0,old.len()];for i in 0..old.len(){if old[i]!=next[i]{cuts.extend([i,i+1]);}}
 let mut x=0x1234_5678u32;for _ in 0..256{x^=x<<13;x^=x>>17;x^=x<<5;cuts.push(x as usize%old.len())}
 for n in cuts{for(a,b)in [(&old,&next),(&next,&old)]{
   let mut torn=b.clone();torn[..n].copy_from_slice(&a[..n]);
   if validate(1,&p,&c,&torn).is_ok(){old_or_new(&p,&torn,&old,&next);}
 }}
 // Mix COMPLETE old-generation record with new pair and repair outer CRC:
 // echoed record generation explicitly rejects even though both inner
 // components were individually valid. No authentication claim for a
 // deliberate payload rewrite with all generation tags and checksums forged.
 let mut mixed=next.clone();mixed[WORLD_RECORD..INV_RECORD].copy_from_slice(&old[WORLD_RECORD..INV_RECORD]);fix(&mut mixed);
 assert_eq!(validate(1,&p,&c,&mixed),Err(Error::Generation));
 let mut mixed=next.clone();let e=mixed.len()-4;mixed[INV_RECORD..e].copy_from_slice(&old[INV_RECORD..e]);fix(&mut mixed);
 assert_eq!(validate(1,&p,&c,&mixed),Err(Error::Generation));
}
#[test]fn sequential_generation_conservation_exact_cells_and_counts(){
 let p=pack();let item=p.item_by_name(AMBER).unwrap();let mut s=session(&p,3,16);
 let baseline=s.world().cells().to_vec();let mut changed=Vec::new();
 for i in 0..16{
  let x=8+i;let y=23;let z=9;
  let r=s.place(&p,item,x,y,z).unwrap();assert_eq!(r.remaining,15-i as u16);assert_eq!(r.generation,2+i as u64);
  changed.push(((y*slots::DEPTH+z)*slots::WIDTH+x)as usize);
  let saved=s.save().unwrap();let restored=Session::load(3,&p,cat(&p),&saved).unwrap();
  assert_eq!(restored.save().unwrap(),saved);assert_eq!(restored.inventory().total(&p,item),Ok(r.remaining));assert_eq!(restored.world().cells(),s.world().cells());
  let marker=s.world().catalog().bind_item(&p,item).unwrap().raw();
  for (j,id) in s.world().cells().iter().enumerate(){assert_eq!(*id,if changed.contains(&j){marker}else{baseline[j]})}
 }
 assert_eq!(s.place(&p,item,0,23,0),Err(Error::Inventory(crafting::Error::Insufficient)));
 assert_eq!(s.generation(),17);assert_eq!(s.inventory().total(&p,item),Ok(0));
}
#[test]fn actual_recipe_output_and_max_inventory_slot_order(){
 let p=pack();let amber=p.item_by_name(AMBER).unwrap();let slate=p.item_by_name(SLATE).unwrap();
 // Real existing declarative recipe, not invented raw inventory item.
 let mut inv=Inventory::from_slots(&p,&[Some(Stack{item:slate,count:2})]).unwrap();
 let r=inv.craft_named(&p,"native_demo:make_amber_tile").unwrap();
 assert_eq!(r.output,amber);assert_eq!(r.consumed,2);assert_eq!(r.count,1);
 let mut s=Session::new(&p,world(&p,1),inv).unwrap();
 assert_eq!(s.inventory().total(&p,slate),Ok(0));assert_eq!(s.inventory().total(&p,amber),Ok(1));
 assert_eq!(s.place(&p,amber,16,8,16),Ok(Placement{generation:2,remaining:0}));
 let bytes=s.save().unwrap();let restored=Session::load(1,&p,cat(&p),&bytes).unwrap();
 assert_eq!(restored.inventory().total(&p,amber),Ok(0));assert!(restored.world().solid(16,8,16));
 let stacks=[Some(Stack{item:amber,count:32});crafting::MAX_SLOTS];
 let mut s=Session::new(&p,world(&p,3),Inventory::from_slots(&p,&stacks).unwrap()).unwrap();
 assert_eq!(s.inventory().total(&p,amber),Ok(2048));assert_eq!(s.save().unwrap().len(),MAX_BYTES);
 assert_eq!(s.place(&p,amber,16,8,16),Ok(Placement{generation:2,remaining:2047}));
 assert_eq!(s.inventory().get_slot(&p,0).unwrap().unwrap().count,31);
 for i in 1..crafting::MAX_SLOTS{assert_eq!(s.inventory().get_slot(&p,i).unwrap().unwrap().count,32)}
 let b=s.save().unwrap();assert_eq!(Session::load(3,&p,cat(&p),&b).unwrap().save().unwrap(),b);
}
