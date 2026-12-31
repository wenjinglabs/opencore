// SPDX-License-Identifier: Apache-2.0
use crate::{pair::{self,Policy},finite::{self,Session,Error,Horizon},manifest::{self,Pack,BoundItem},crafting::{self,Inventory,Stack},owner::{Registry,Key,Entry,BudgetLimits,HOT_CELLS,HOT_BYTES,WIRE_BYTES},original::{Center,Shift,Phase},delta::{self,Delta},adapter::EditReceipt,presenter::{Presenter,Surface,RenderBudget},generator};
include!("egl_helpers.rs");include!("context.rs");
const DEMO:&str=include_str!("native-mod-manifest/samples/native-demo.nmod");
const AMBER:&str="native_demo:amber_tile";
const SLATE:&str="native_demo:slate_chunk";
const RECIPE:&str="native_demo:make_amber_tile";
const C:Center=Center{x:-1,layer:-2,z:-1};
const FEET:[f32;3]=[8.2,16.001,12.2];
const UP:[f32;3]=[12.2,17.001,12.2];
const SEED:i32=41;
const WORLD:[u8;16]=*b"finite-world-v2!";
const BUDGET:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
fn reg()->Registry{let mut l=crate::adapter::ORIGINAL.to_vec();l.push(crate::materials::UNSUPPORTED);Registry::new(&l).unwrap()}
fn pack()->Pack{manifest::assemble(&[DEMO]).unwrap()}
fn item(p:&Pack,name:&str)->BoundItem{p.item_by_name(name).unwrap()}
fn initial(p:&Pack,slate:u8,amber:u8,n:usize)->Inventory{
 let mut slots=vec![None;n];
 if slate!=0{slots[0]=Some(Stack{item:item(p,SLATE),count:slate})}
 if amber!=0{slots[if slate==0{0}else{1}]=Some(Stack{item:item(p,AMBER),count:amber})}
 Inventory::from_slots(p,&slots).unwrap()
}
fn new<'r>(p:&'r Pack,r:&'r Registry,n:usize,inventory:Inventory)->Session<'r>{Session::new(p,r,SEED,WORLD,C,FEET,BUDGET,generator::limits(n).unwrap(),inventory).unwrap()}
fn reopen<'r>(p:&'r Pack,r:&'r Registry,n:usize,b:&[u8],c:Center,feet:[f32;3])->Session<'r>{Session::load(p,r,SEED,WORLD,c,feet,BUDGET,generator::limits(n).unwrap(),b).unwrap()}
fn snap(s:&Session<'_>)->Vec<u8>{s.snapshot(s.horizon()).unwrap().0}
#[derive(Debug,PartialEq,Eq)]struct State{
 info:finite::Info,epoch:u64,pose:[u32;6],center:Center,delta_backing:usize,delta:Vec<delta::Entry>,
 inventory:Inventory,sections:Vec<(Entry,Box<[u16;HOT_CELLS]>)>
}
fn state(s:&Session<'_>)->State{
 let g=s.game();State{info:s.info(),epoch:g.epoch(),pose:g.pose().map(f32::to_bits),center:g.center(),delta_backing:g.delta().unwrap().backing(),
 delta:g.delta().unwrap().entries().to_vec(),inventory:s.inventory().clone(),
 sections:g.frame().keys().map(|k|{let v=g.view(k).unwrap();(v.stamp,Box::new(*v.cells))}).collect()}
}
fn aim(s:&mut Session<'_>,yaw:f32,pitch:f32){
 let p=s.game().pose();let mut d=yaw-p[3];if d>std::f32::consts::PI{d-=std::f32::consts::TAU}if d< -std::f32::consts::PI{d+=std::f32::consts::TAU}
 s.look(s.horizon(),d,p[4]-pitch).unwrap();
}
fn aim_left(s:&mut Session<'_>){aim(s,3.*std::f32::consts::FRAC_PI_2,-0.9)}
fn crc(b:&[u8])->u32{let mut v=!0u32;for &x in b{v^=u32::from(x);for _ in 0..8{v=(v>>1)^(0xedb88320&0u32.wrapping_sub(v&1));}}!v}
fn fix(b:&mut [u8]){let n=b.len()-4;let c=crc(&b[..n]);b[n..].copy_from_slice(&c.to_le_bytes())}
fn le32(b:&[u8])->u32{u32::from_le_bytes(b.try_into().unwrap())}
fn le64(b:&[u8])->u64{u64::from_le_bytes(b.try_into().unwrap())}
fn spans(b:&[u8])->(usize,usize,usize){
 let w=pair::HEADER+16;let n=le32(&b[pair::HEADER+4..pair::HEADER+8])as usize;
 let ir=w+n;let i=ir+16;assert_eq!(i+le32(&b[ir+4..ir+8])as usize,b.len()-4);(w,ir,i)
}
fn exact_wire(s:&Session<'_>,p:&Pack,b:&[u8]){
 let pair_gen=s.horizon().generation;assert_eq!(&b[..8],b"NWP2\x02\0\0\0");assert_eq!(le64(&b[8..16]),pair_gen);
 assert_eq!(&b[16..48],&p.fingerprint());assert_eq!(&b[48..80],&p.registry().fingerprint());
 assert_eq!(&b[112..128],&WORLD);assert_eq!(&b[128..132],&SEED.to_le_bytes());
 let d=s.game().delta().unwrap();assert_eq!(&b[132..164],&d.identity().generator);assert_eq!(&b[164..196],&d.identity().registry);
 let(w,ir,i)=spans(b);assert_eq!(&b[pair::HEADER..pair::HEADER+4],b"SWD2");assert_eq!(&b[ir..ir+4],b"NMIN");
 assert_eq!(le64(&b[pair::HEADER+8..w]),pair_gen);assert_eq!(le64(&b[ir+8..i]),pair_gen);
 assert_eq!(le32(&b[b.len()-4..]),crc(&b[..b.len()-4]));
 assert_eq!(&b[w..ir],d.encode(&generator::base).unwrap());assert_eq!(&b[i..b.len()-4],s.inventory().save());
 assert_eq!(le32(&b[ir-4..ir]),crc(&b[w..ir-4]));
 assert_eq!(le32(&b[b.len()-8..b.len()-4]),crc(&b[i..b.len()-8]));
}
fn raw_at(s:&Session<'_>,e:EditReceipt)->u16{
 let k=Key{x:e.key.x,y:e.key.y,z:e.key.z};s.game().view(k).unwrap().cells[e.key.cell as usize]
}
#[test]fn actual_craft_two_stamped_ray_placements_signed_y_seam_and_reopen(){
 let r=reg();let p=pack();let amber=item(&p,AMBER);let slate=item(&p,SLATE);let material=r.parse_line(crate::adapter::ORIGINAL[7]).unwrap().raw();
 let mut s=new(&p,&r,64,initial(&p,4,0,3));let old=snap(&s);
 assert_eq!(s.horizon().generation,1);for n in 0..2{
  let h=s.horizon();let c=s.craft_named(h,RECIPE).unwrap();assert_eq!((c.generation,c.result.output,c.result.count,c.result.consumed),(h.generation+1,amber,1,2));
  assert_eq!(s.horizon().delta_revision,1);assert_eq!(s.horizon().scene_revision,h.scene_revision);assert_eq!(s.inventory().total(&p,amber),Ok(n+1));
 }
 assert_eq!(s.inventory().total(&p,slate),Ok(0));assert_eq!(s.begin_shift(s.horizon(),Shift{dx:1,dy:0,dz:0}),Err(Error::Dirty));
 aim_left(&mut s);let before=s.game().pose().map(f32::to_bits);let h=s.horizon();
 let a=s.place_ray(h,amber).unwrap().expect("lower seam ray");
 assert_eq!((a.edit.key.y,a.edit.key.cell/256),( -2,15));assert_eq!((a.edit.before,a.edit.after),(0,7));
 assert_eq!(raw_at(&s,a.edit),material);assert!(a.edit.stamp.dirty);assert_eq!(s.game().pose().map(f32::to_bits),before);assert_eq!((a.generation,a.remaining),(h.generation+1,1));
 s.teleport_current(s.horizon(),UP).unwrap();aim_left(&mut s);let h=s.horizon();
 let b=s.place_ray(h,amber).unwrap().expect("upper seam ray");
 assert_eq!((b.edit.key.y,b.edit.key.cell/256),(-1,0));assert_eq!((b.edit.before,b.edit.after),(0,7));assert_eq!(raw_at(&s,b.edit),material);
 assert_eq!((b.generation,b.remaining),(h.generation+1,0));assert!(a.edit.key.x<0&&a.edit.key.z<0&&b.edit.key.x<0&&b.edit.key.z<0);
 assert_eq!(s.horizon().generation,5);assert_eq!(s.horizon().delta_revision,3);
 let x=state(&s);let wire=snap(&s);exact_wire(&s,&p,&wire);
 assert_eq!(s.place_ray(s.horizon(),amber),Err(Error::Inventory(crafting::Error::Insufficient)));assert_eq!(state(&s),x);assert_eq!(snap(&s),wire);
 assert_eq!(s.craft_named(s.horizon(),RECIPE),Err(Error::Inventory(crafting::Error::Insufficient)));assert_eq!(state(&s),x);
 // Snapshot alone does not clear the signed owner dirty stamps or authorize
 // moving the live window, and cannot claim a durable acknowledgement.
 assert_eq!(s.begin_shift(s.horizon(),Shift{dx:0,dy:1,dz:0}),Err(Error::Dirty));assert_eq!(state(&s),x);
 let o=pair::validate(&p,&r,SEED,WORLD,generator::limits(64).unwrap(),&wire).unwrap();
 assert_eq!((o.generation,o.delta_revision,o.entries,o.inventory_slots),(5,3,2,3));assert_ne!(wire,old);
 // Explicit fresh owner from exactly complete NWP2 bytes (not disk save).
 let old_h=s.horizon();let mut q=reopen(&p,&r,64,&wire,C,UP);assert_ne!(q.horizon().owner,old_h.owner);assert_eq!(snap(&q),wire);
 assert_eq!(raw_at(&q,a.edit),material);assert_eq!(raw_at(&q,b.edit),material);assert_eq!(q.inventory().total(&p,amber),Ok(0));
 assert_eq!(q.place_ray(old_h,amber),Err(Error::Stale));
 // Actual removal hits the same placed upper cube, deliberately no drops.
 aim_left(&mut q);let inv=q.inventory().clone();let h=q.horizon();
 let n=q.remove_ray_no_drop(h).unwrap().expect("upper amber removal");assert_eq!(n.edit.key,b.edit.key);assert_eq!((n.edit.before,n.edit.after),(7,0));assert_eq!(n.generation,h.generation+1);assert_eq!(q.inventory(),&inv);
 println!("PASS actual two named crafts -> two exact stock placements at signed y=-17/-16 (x/z negative), each stamped and paired, insufficient/stale no change; explicit full pair reopen and actual last cube remove no drop");
}
#[test]fn actual_failure_paths_exact_state_and_wire(){
 let r=reg();let p=pack();let amber=item(&p,AMBER);let slate=item(&p,SLATE);
 let mut s=new(&p,&r,32,initial(&p,2,1,3));aim_left(&mut s);
 let h=s.horizon();let a=state(&s);let b=snap(&s);
 assert_eq!(s.place_ray(h,slate),Err(Error::Pair(pair::Error::UnsupportedItem)));
 let foreign=manifest::assemble(&[&DEMO.replace("1.0.0","1.0.1")]).unwrap();
 assert_eq!(item(&foreign,AMBER).id().raw(),amber.id().raw());
 assert_eq!(s.place_ray(h,item(&foreign,AMBER)),Err(Error::Pair(pair::Error::PackMismatch)));
 assert_eq!(s.craft_named(h,"native_demo:missing"),Err(Error::Inventory(crafting::Error::NoRecipe)));
 let stale=Horizon{generation:h.generation+1,..h};assert_eq!(s.place_ray(stale,amber),Err(Error::Stale));
 s.force_owner_refusal_test_only();assert!(s.place_ray(h,amber).is_err());assert_eq!(state(&s),a);assert_eq!(snap(&s),b);
 // Same real ray on zero delta-entry budget: actual edit preflight rejects,
 // preplanned stock scratch must be discarded in full.
 let mut z=new(&p,&r,0,initial(&p,0,1,1));aim_left(&mut z);let h=z.horizon();let old=state(&z);let b=snap(&z);
 assert!(matches!(z.place_ray(h,amber),Err(Error::Edit(_))));assert_eq!(state(&z),old);assert_eq!(snap(&z),b);
 // Actual world ray into empty sky: neither stock nor persistent revision
 // moves. Action-only pose is bit-identical even on rejected/no-hit.
 aim(&mut s,0.,1.55);s.look(s.horizon(),-f32::MIN_POSITIVE,0.).unwrap();
 let h=s.horizon();let old=state(&s);let b=snap(&s);
 assert_eq!(s.place_ray(h,amber),Ok(None));assert_eq!(s.remove_ray_no_drop(h),Ok(None));assert_eq!(state(&s),old);assert_eq!(snap(&s),b);
 // Recipe has input, but the only stock slot stays occupied after removal.
 let mut full=new(&p,&r,32,initial(&p,64,0,1));let h=full.horizon();let old=state(&full);let b=snap(&full);
 assert_eq!(full.craft_named(h,RECIPE),Err(Error::Inventory(crafting::Error::NoRoom)));assert_eq!(state(&full),old);assert_eq!(snap(&full),b);
 // Exact item alias or plain metadata: same canonical state is not blanket
 // authorization for another item name. Different pack raw IDs refused.
 let ext=format!("{DEMO}item\tnative_demo:alias\t16\tblock_state\tnative_demo:amber_tile\tfinish=matte\nitem\tnative_demo:plain\t64\tplain\n");
 let q=manifest::assemble(&[&ext]).unwrap();let inv=Inventory::from_slots(&q,&[Some(Stack{item:item(&q,"native_demo:alias"),count:1}),Some(Stack{item:item(&q,"native_demo:plain"),count:1})]).unwrap();
 let mut qstate=new(&q,&r,32,inv);aim_left(&mut qstate);let old=state(&qstate);let b=snap(&qstate);
 for name in ["native_demo:alias","native_demo:plain"]{assert_eq!(qstate.place_ray(qstate.horizon(),item(&q,name)),Err(Error::Pair(pair::Error::UnsupportedItem)))}
 assert_eq!(state(&qstate),old);assert_eq!(snap(&qstate),b);
 let invalid=manifest::assemble(&[&DEMO.replace("32\tblock_state\tnative_demo:amber_tile\tfinish=matte","32\tplain")]).unwrap();
 assert!(matches!(Session::new(&invalid,&r,SEED,WORLD,C,FEET,BUDGET,generator::limits(32).unwrap(),Inventory::new(&invalid,1).unwrap()),Err(Error::Pair(pair::Error::Policy))));
 assert!(matches!(Session::new(&p,&r,SEED,WORLD,C,FEET,BUDGET,generator::limits(32).unwrap(),Inventory::new(&foreign,1).unwrap()),Err(Error::Pair(pair::Error::PackMismatch))));
 println!("PASS stale/foreign same raw/unsupported alias+plain/missing recipe/delta cap/actual owner refusal/sky miss/full inventory atomic exact pair/world/stamps/pose/revision, no grant");
}
#[test]fn pending_clean_transition_and_checked_serial(){
 let r=reg();let p=pack();let amber=item(&p,AMBER);let mut s=new(&p,&r,32,initial(&p,2,1,3));let h=s.horizon();let bytes=snap(&s);
 let t=s.begin_teleport(h,Center{x:-2,layer:-2,z:-1},FEET).unwrap();
 assert!(matches!(s.game().phase(),Phase::Pending{..}));
 let old=state(&s);assert_eq!(s.craft_named(s.horizon(),RECIPE),Err(Error::Pending));
 assert_eq!(s.place_ray(s.horizon(),amber),Err(Error::Pending));assert_eq!(s.remove_ray_no_drop(s.horizon()),Err(Error::Pending));
 assert_eq!(s.snapshot(s.horizon()).err(),Some(Error::Pending));assert_eq!(state(&s),old);
 assert!(s.stage_next(s.horizon(),t).unwrap());s.cancel(s.horizon(),t).unwrap();assert_eq!(snap(&s),bytes);assert!(s.stage_next(s.horizon(),t).is_err());
 let mut max=bytes;let(w,ir,i)=spans(&max);for range in [8..16,pair::HEADER+8..w,ir+8..i]{max[range].copy_from_slice(&u64::MAX.to_le_bytes())}fix(&mut max);
 let mut s=reopen(&p,&r,32,&max,C,FEET);aim_left(&mut s);let h=s.horizon();let old=state(&s);
 assert_eq!(s.place_ray(h,amber),Err(Error::Generation));assert_eq!(s.remove_ray_no_drop(h),Err(Error::Generation));assert_eq!(s.craft_named(h,RECIPE),Err(Error::Generation));assert_eq!(state(&s),old);assert_eq!(snap(&s),max);
}
#[test]fn checked_pair_codec_refuses_bad_outer_and_inner(){
 let r=reg();let p=pack();let mut s=new(&p,&r,32,initial(&p,2,1,3));s.craft_named(s.horizon(),RECIPE).unwrap();aim_left(&mut s);assert!(s.place_ray(s.horizon(),item(&p,AMBER)).unwrap().is_some());
 let b=snap(&s);exact_wire(&s,&p,&b);let(w,ir,i)=spans(&b);let l=generator::limits(32).unwrap();
 let verify=|v:&[u8]|pair::validate(&p,&r,SEED,WORLD,l,v);
 assert!(verify(&b).is_ok());for n in 0..b.len(){assert!(verify(&b[..n]).is_err())}
 let mut bad=b.clone();bad.extend_from_slice(&[0,0,0,0]);fix(&mut bad);assert!(verify(&bad).is_err());
 let mut count=0;
 for index in [0,4,7,8,16,48,80,112,128,132,164,pair::HEADER,pair::HEADER+4,pair::HEADER+8,ir,ir+4,ir+8]{
  let mut c=b.clone();c[index]^=0x80;fix(&mut c);assert!(verify(&c).is_err(),"outer field {index}");count+=1;
 }
 for at in [w,w+4,w+8,w+12,w+44,w+76,w+92,w+100,w+104,ir-4,i,i+4,i+6,i+7,i+8,i+40,b.len()-8]{
  let mut c=b.clone();c[at]^=0x80;fix(&mut c);assert!(verify(&c).is_err(),"nested corrupt {at}");count+=1;
 }
 // Even repaired inner/outer checksums cannot hide invalid signed layer,
 // invalid raw item, wrong paired record generation, etc.
 let mut c=b.clone();c[w+108..w+112].copy_from_slice(&64i32.to_le_bytes());fix(&mut c[w..ir]);fix(&mut c);assert!(verify(&c).is_err());
 let mut c=b.clone();c[i+40..i+42].copy_from_slice(&u16::MAX.to_le_bytes());c[i+42]=1;fix(&mut c[i..b.len()-4]);fix(&mut c);assert!(verify(&c).is_err());
 let mut c=b.clone();c[8..16].copy_from_slice(&1u64.to_le_bytes());c[pair::HEADER+8..w].copy_from_slice(&1u64.to_le_bytes());c[ir+8..i].copy_from_slice(&1u64.to_le_bytes());fix(&mut c);assert_eq!(verify(&c),Err(pair::Error::Generation));
 // Cross world/seed/pack identities are not migration. Exact old inner
 // payloads alone and old NWP1 magic refused.
 assert!(pair::validate(&p,&r,SEED,[1;16],l,&b).is_err());assert!(pair::validate(&p,&r,SEED+1,WORLD,l,&b).is_err());
 let foreign=manifest::assemble(&[&DEMO.replace("1.0.0","1.0.1")]).unwrap();assert!(pair::validate(&foreign,&r,SEED,WORLD,l,&b).is_err());
 assert!(verify(&b[w..ir]).is_err());assert!(verify(&b[i..b.len()-4]).is_err());let mut c=b.clone();c[..4].copy_from_slice(b"NWP1");fix(&mut c);assert!(verify(&c).is_err());
 assert_eq!(snap(&s),b);
 println!("PASS all {} truncated prefixes, {count} independent outer/inner corruption fields plus repaired invalid semantic wire/identity/generation/old format refusals",b.len());
}
#[test]fn exact_max_pair_bytes_and_full_delta_actual_reopen(){
 let r=reg();let p=pack();let id=generator::identity(&r,SEED,WORLD).unwrap();let l=generator::limits(delta::MAX_ENTRIES).unwrap();let mut d=Delta::new(id,l).unwrap();
 // Explicit authored maximum fixture for format/cap tests only (not a
 // claimed gameplay history or migration route).
 for j in 0..delta::MAX_ENTRIES{
  let k=delta::Key{x:99,y:-64+(j/HOT_CELLS)as i32,z:-99,cell:(j%HOT_CELLS)as u16};let b=generator::base(id,k);
  assert!(d.edit(d.revision(),k,b,(b+1)%8,&generator::base).unwrap());
 }
 let a=item(&p,AMBER);let inv=Inventory::from_slots(&p,&[Some(Stack{item:a,count:1});64]).unwrap();
 let (wire,m)=pair::encode(&p,&Policy::new(&p,&r).unwrap(),d.revision(),&d,&inv).unwrap();drop(d);
 assert_eq!(wire.len(),pair::MAX_BYTES);assert_eq!(m.inner_delta_capacity,generator::MAX_SAVE_WIRE);assert_eq!(m.inner_inventory_capacity,300);assert_eq!(m.outer_capacity,pair::MAX_BYTES);
 assert_eq!(m.named_external_peak,m.inner_delta_capacity+m.inner_inventory_capacity+m.outer_capacity);
 let v=pair::validate(&p,&r,SEED,WORLD,l,&wire).unwrap();assert_eq!((v.entries,v.inventory_slots),(delta::MAX_ENTRIES,64));
 let mut s=reopen(&p,&r,delta::MAX_ENTRIES,&wire,C,FEET);aim_left(&mut s);let old=state(&s);
 assert!(s.place_ray(s.horizon(),a).is_err());assert_eq!(state(&s),old);assert_eq!(snap(&s),wire);
 println!("PASS exact maximum NWP2 {} bytes, delta16,384/NMIN64 slots, actual full cap ray refusal retains stock; named external snapshot peak {} bytes (+live delta backing {})",wire.len(),m.named_external_peak,m.delta_backing);
}
#[test]fn actual_renderer_and_pair_reopen_same_pixels(){
 let r=reg();let p=pack();let a=item(&p,AMBER);let mut s=new(&p,&r,32,initial(&p,2,0,3));
 let ctx=Context::new();let v=16384;let rb=RenderBudget{vertex_limit:v,proof_scratch_bytes:v*24,diagnostic_scratch_bytes:v*24,diagnostic_old_new_gpu_bytes:2*v*24,cache_cpu_bytes:512*1024,cache_gpu_bytes:2*1024*1024,attachment_bytes:(W*H*16)as usize};
 let mut renderer=Presenter::new(&r,Surface{width:W,height:H},rb).unwrap();
 let draw=|p:&mut Presenter,s:&Session<'_>|{let rc=p.draw(s.game()).unwrap();assert_eq!(rc.scene_revision,s.game().revision());let handles=p.front_handles().unwrap();let got=crate::host_oracle::snapshot(s.game(),handles,false);assert_eq!(got,crate::host_oracle::snapshot(s.game(),handles,true));got};
 aim_left(&mut s);let before=draw(&mut renderer,&s);
 s.craft_named(s.horizon(),RECIPE).unwrap();let after_craft=draw(&mut renderer,&s);assert_eq!(after_craft,before);
 assert!(s.place_ray(s.horizon(),a).unwrap().is_some());assert!(!renderer.front_status(s.game()).unwrap().current);
 let after_place=draw(&mut renderer,&s);assert_ne!(after_place,before);let wire=snap(&s);
 let mut q=reopen(&p,&r,32,&wire,C,FEET);aim_left(&mut q);assert_eq!(draw(&mut renderer,&q),after_place);
 renderer.close().unwrap();ctx.destroy();
 println!("PASS 4 actual same shared GLES3 Presenter + independent flat RGBA8 and quantized D24 frames, {} pixels/format, craft no geometry change, stamped place changes pixels, fresh checked pair reopen exact",4*W*H);
}
