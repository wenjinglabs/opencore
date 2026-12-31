// SPDX-License-Identifier: Apache-2.0
#[path="../native-world-slots/slots.rs"]mod slots;
pub use slots::legacy as world;
mod controller;mod session;
mod baseline{include!(env!("SLOT_GAME_BASELINE"));pub fn vertical(g:&Game)->f32{g.vertical}}
use session::{Session,ActiveMesh};
use slots::{Catalog,Approval,WorldSlots,Error};
use world::{World,WIDTH,HEIGHT,DEPTH};
const DEMO:&str=include_str!("../native-mod-manifest/samples/native-demo.nmod");
const APPROVED:[Approval<'static>;1]=[Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[230,141,47]}];
fn catalog()->Catalog{Catalog::new(&slots::manifest::assemble(&[DEMO]).unwrap(),&APPROVED).unwrap()}
fn session(bytes:&[u8])->Session{Session::new(WorldSlots::from_legacy(bytes,catalog()).unwrap()).unwrap()}
fn flat(seed:u32)->World{
    let mut w=World::new(seed);
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{w.set(x,y,z,if y==0{1}else{0});}}}
    assert!(w.set(16,2,13,3));w
}
fn same_player(a:&baseline::Game,s:&Session,aspect:f32){
    assert_eq!(a.position.map(f32::to_bits),s.controller.position.map(f32::to_bits));
    assert_eq!(a.pitch.to_bits(),s.controller.pitch.to_bits());assert_eq!(a.yaw.to_bits(),s.controller.yaw.to_bits());
    assert_eq!(baseline::vertical(a).to_bits(),s.controller.vertical().to_bits());
    assert_eq!(a.view_projection(aspect).map(f32::to_bits),s.controller.view_projection(aspect).map(f32::to_bits));
}
fn directed(){
    let before=flat(9).save();
    let mut s=session(&before);
    let mut mesh=ActiveMesh::new();assert!(mesh.update(&s).unwrap());assert!(!mesh.update(&s).unwrap());
    let mut original=Vec::new();s.legacy().mesh(&mut original);assert_eq!(mesh.vertices(),original);
    let initial_generation=mesh.generation();
    assert_eq!(s.switch(1),Err(Error::Missing));assert_eq!(s.switch(255),Err(Error::Slot));
    assert_eq!(s.active(),0);assert_eq!(s.export(0).unwrap(),before);
    // Explicit copy, no switch or overwrite, preserve legacy exactly.
    s.migrate(1).unwrap();assert_eq!(s.migrate(1),Err(Error::Occupied));assert_eq!(s.active(),0);
    assert_eq!(s.export(0).unwrap(),before);
    assert!(!mesh.update(&s).unwrap());assert_eq!(mesh.generation(),initial_generation);
    s.select_legacy(6);assert!(s.switch(1).unwrap());assert!(!s.switch(1).unwrap());
    assert!(mesh.update(&s).unwrap());assert_eq!(mesh.vertices(),original,"migrated mesh exact including all face shades");
    assert!(mesh.generation()>initial_generation);
    let pack=slots::manifest::assemble(&[DEMO]).unwrap();
    let amber=pack.item_by_name("native_demo:amber_tile").unwrap();
    let slate=pack.item_by_name("native_demo:slate_chunk").unwrap();
    let previous=s.selected_typed().unwrap();assert!(s.select_item(&pack,slate).is_err());assert_eq!(previous,s.selected_typed().unwrap());
    let air=s.catalog().bind_legacy(0).unwrap();assert_eq!(s.select_typed(air),Err(Error::UnsupportedMaterial));
    let foreign=Catalog::new(&pack,&[Approval{canonical:APPROVED[0].canonical,rgb:[1,2,3]}]).unwrap().bind_item(&pack,amber).unwrap();
    assert_eq!(s.select_typed(foreign),Err(Error::PolicyMismatch));
    let typed_before=s.export(1).unwrap();s.select_item(&pack,amber).unwrap();let chosen=s.selected_typed().unwrap();
    assert_ne!(chosen,previous);assert_eq!(s.export(1).unwrap(),typed_before);assert!(!mesh.update(&s).unwrap());
    s.controller.pitch=0.;assert!(s.step(0.,0.,0.,0.,0.,2).unwrap());
    let placed=s.typed(1).unwrap().get(16,2,14).unwrap();assert_eq!(placed,chosen);
    assert_eq!(s.catalog().canonical(placed).unwrap(),APPROVED[0].canonical);
    assert_eq!(s.export(0).unwrap(),before);assert!(mesh.update(&s).unwrap());
    assert!(mesh.vertices().iter().any(|v|v.color==[230f32/255.,141f32/255.,47f32/255.]));
    let changed=s.export(1).unwrap();assert_ne!(typed_before,changed);
    let mut restored=session(&before);restored.import(1,&changed).unwrap();restored.switch(1).unwrap();
    assert_eq!(restored.typed(1).unwrap().get(16,2,14).unwrap().raw(),placed.raw());assert_eq!(restored.export(1).unwrap(),changed);
    assert_eq!(restored.export(0).unwrap(),before);
    // Remove wins over place and affects only active slot; selected material survives.
    assert!(s.step(0.,0.,0.,0.,0.,3).unwrap());assert_eq!(s.typed(1).unwrap().get(16,2,14).unwrap(),air);
    assert_eq!(s.export(1).unwrap(),typed_before);assert_eq!(s.export(0).unwrap(),before);
    assert!(s.switch(0).unwrap());assert_eq!(s.legacy_material(),6);assert!(s.switch(1).unwrap());assert_eq!(s.selected_typed().unwrap(),chosen);
    // Another independent slot is generated/migrated explicitly, never affected by slot 1.
    s.create(2,123).unwrap();let independent=s.export(2).unwrap();
    assert!(s.switch(2).unwrap());assert_ne!(s.selected_typed().unwrap(),chosen);
    assert!(s.switch(1).unwrap());assert_eq!(s.export(2).unwrap(),independent);
    // Restore of same revision invalidates mesh even with equal revision number.
    s.switch(0).unwrap();assert!(mesh.update(&s).unwrap());
    let old=mesh.generation();let original_revision=s.legacy().revision();
    let mut altered=World::load(&before).unwrap();altered.set(3,23,4,2);let other=altered.save();
    s.load_legacy(&other).unwrap();assert_eq!(s.legacy().revision(),original_revision);
    assert!(mesh.update(&s).unwrap());assert!(mesh.generation()>old);
    let mut oracle=Vec::new();s.legacy().mesh(&mut oracle);assert_eq!(mesh.vertices(),oracle);
    s.switch(1).unwrap();assert_eq!(s.load_legacy(&before),Err(Error::LegacySlot));
    assert_eq!(s.export(0).unwrap(),other);
    // Keep previous ownership even after invalidation, so another slot never
    // inherits a high-water mesh backing allocation. Construct exact empty VXL.
    let mut empty=World::new(17);
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{empty.set(x,y,z,0);}}}
    s.migrate_vxl1(3,&empty.save()).unwrap();
    assert!(mesh.update(&s).unwrap());assert!(mesh.backing_bytes()>0);
    mesh.invalidate();s.switch(3).unwrap();assert!(mesh.update(&s).unwrap());
    assert!(mesh.vertices().is_empty());assert_eq!(mesh.backing_bytes(),0);
    // Distinct sessions can start at exactly the same slot/epoch/revision.
    // Reusing one cache must check owner identity, not just those counters.
    let mut cache=ActiveMesh::new();let a=session(&before);let b=session(&empty.save());
    assert_eq!(a.active(),b.active());assert_eq!(a.legacy().revision(),b.legacy().revision());
    assert!(cache.update(&a).unwrap());assert!(cache.backing_bytes()>0);
    assert!(cache.update(&b).unwrap());assert!(cache.vertices().is_empty());assert_eq!(cache.backing_bytes(),0);
    assert!(cache.update(&a).unwrap());assert_eq!(cache.vertices(),original);


    println!("PASS directed slot/catalog original mesh, approved custom place/remove/save, wrong policy/air/unapproved fail, isolation, per-slot selection, equal-revision load/switch invalidation");
    println!("sample cell backing legacy {} typed {}, active cache capacity {} bytes",WIDTH*HEIGHT*DEPTH,s.typed(1).unwrap().backing_bytes(),mesh.backing_bytes());
}
fn next(r:&mut u32)->u32{*r^=*r<<13;*r^=*r>>17;*r^=*r<<5;*r}
fn signed(r:&mut u32)->f32{(next(r)%4097)as f32/2048.-1.}
fn replay(rotating:bool){
    let mut steps=0;let mut edits=0;let mut snapshots=0;let mut matched_vertices=0usize;
    for seed in 1u32..=8{
        let mut a=baseline::Game::new(seed);
        let fixture=if seed%2==0{flat(seed).save()}else{a.world.save()};
        a.replace_world(World::load(&fixture).unwrap());
        let mut legacy=session(&fixture);let mut typed=session(&fixture);typed.migrate(1).unwrap();typed.switch(1).unwrap();
        let raw:[u16;7]=std::array::from_fn(|i|typed.catalog().bind_legacy(i as u8).unwrap().raw());
        let mut r=0xb8c6_4cf1u32^seed;
        for i in 0..12500{
            let q=next(&mut r);
            let id=if rotating{1+(q%6)as i32}else{1};
            assert!(a.select_material(id)&&legacy.select_legacy(id));typed.select_typed(typed.catalog().bind_legacy(id as u8).unwrap()).unwrap();
            let (dt,s,f,lx,ly,act)=if i==0&&seed%2==0{(0.,0.,0.,0.,-0.24,2)}
              else if i==1&&seed%2==0{(0.,0.,0.,0.,0.,3)}
              else{([0.,0.0083,0.0167,0.05,0.1,0.25,f32::NAN][(q as usize)%7],signed(&mut r),signed(&mut r),
                if q%101==0{f32::INFINITY}else{signed(&mut r)*0.5},if q%127==0{f32::NAN}else{signed(&mut r)*0.4},q>>13&7)};
            let revision=a.world.revision();
            a.step(dt,s,f,lx,ly,act);
            let l=legacy.step(dt,s,f,lx,ly,act).unwrap();
            let t=typed.step(dt,s,f,lx,ly,act).unwrap();
            assert_eq!(l,a.world.revision()!=revision);assert_eq!(t,l);
            let aspect=if q%113==0{f32::NAN}else{0.2+(q%600)as f32/100.};
            same_player(&a,&legacy,aspect);same_player(&a,&typed,aspect);
            assert_eq!(a.world.mesh_blocks(),legacy.legacy().mesh_blocks());
            assert_eq!(a.world.revision(),legacy.legacy().revision());for j in 0..4{assert_eq!(a.world.chunk_revision(j),legacy.legacy().chunk_revision(j))}
            // Every typed cell compares as exact corresponding legacy material.
            assert!(typed.typed(1).unwrap().cells().iter().copied().eq(a.world.mesh_blocks().iter().map(|&id|raw[id as usize])));
            if l{edits+=1}
            if i%128==0||i==12499{
                assert_eq!(a.world.save(),legacy.export(0).unwrap());assert_eq!(typed.export(0).unwrap(),fixture);snapshots+=1;
            }
            if i%2000==0||i==12499{
                let mut va=Vec::new();let mut vl=Vec::new();let mut vt=Vec::new();
                a.world.mesh(&mut va);legacy.mesh(&mut vl).unwrap();typed.mesh(&mut vt).unwrap();
                assert_eq!(va,vl);assert_eq!(va,vt);matched_vertices+=va.len();
            }
            steps+=1;
        }
    }
    assert!(edits>0);
    println!("PASS replay rotating={rotating} steps={steps} exact legacy+typed player/all cells/revisions, edits={edits}, snapshots={snapshots}, exact sampled mesh vertices={matched_vertices}");
}
fn main(){
    directed();replay(false);replay(true);
    println!("PASS unified slot controller/geometry oracle");
}
