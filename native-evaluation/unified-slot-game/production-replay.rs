// SPDX-License-Identifier: Apache-2.0
//! Test the ACTUAL generic production Game implementation against 0.11.
#[path="../voxel-opt/native/world.rs"]pub mod world;
#[path="../native-world-slots/slots.rs"]mod slots;
#[path="../native-world-slots/store.rs"]mod store;
#[path="../native-world-slots/android_store.rs"]mod android_store;
#[path="../voxel-opt/native/typed_runtime.rs"]mod typed_runtime;
mod game{include!(env!("SLOT_GENERIC_GAME"));pub fn vertical<W:PlayWorld>(g:&Game<W>)->f32{g.vertical}}
mod baseline{include!(env!("SLOT_GAME_BASELINE"));pub fn vertical(g:&Game)->f32{g.vertical}}
use world::{World,WIDTH,HEIGHT,DEPTH};
use slots::{Catalog,Approval,TypedSlots,PlayableTypedWorld};
const DEMO:&str=include_str!("../native-mod-manifest/samples/native-demo.nmod");
const APPROVED:[Approval<'static>;1]=[Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[230,141,47]}];
fn catalog()->Catalog{Catalog::new(&slots::manifest::assemble(&[DEMO]).unwrap(),&APPROVED).unwrap()}
fn typed(bytes:&[u8])->game::Game<PlayableTypedWorld>{
    let mut slots=TypedSlots::new(catalog());slots.migrate_vxl1(1,bytes).unwrap();
    let world=slots.into_playable().unwrap();let material=world.catalog().bind_legacy(1).unwrap();
    game::Game::from_play_world(world,material)
}
fn flat(seed:u32)->World{
    let mut w=World::new(seed);for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{w.set(x,y,z,if y==0{1}else{0});}}}
    assert!(w.set(16,2,13,3));w
}
fn same_player<W:game::PlayWorld>(a:&baseline::Game,b:&game::Game<W>,aspect:f32){
    assert_eq!(a.position.map(f32::to_bits),b.position.map(f32::to_bits));
    assert_eq!(a.yaw.to_bits(),b.yaw.to_bits());assert_eq!(a.pitch.to_bits(),b.pitch.to_bits());
    assert_eq!(baseline::vertical(a).to_bits(),game::vertical(b).to_bits());
    assert_eq!(a.view_projection(aspect).map(f32::to_bits),b.view_projection(aspect).map(f32::to_bits));
}
fn next(r:&mut u32)->u32{*r^=*r<<13;*r^=*r>>17;*r^=*r<<5;*r}
fn signed(r:&mut u32)->f32{(next(r)%4097)as f32/2048.-1.}
fn main(){
    for rotating in [false,true]{
        let mut steps=0;let mut edits=0;let mut snapshots=0;
        for seed in 1u32..=8{
            let mut a=baseline::Game::new(seed);let fixture=if seed%2==0{flat(seed).save()}else{a.world.save()};
            a.replace_world(World::load(&fixture).unwrap());
            let mut legacy=game::Game::new(seed);legacy.replace_world(World::load(&fixture).unwrap());
            let mut typed=typed(&fixture);let raw:[u16;7]=std::array::from_fn(|i|typed.world.catalog().bind_legacy(i as u8).unwrap().raw());
            let mut r=0xb8c6_4cf1u32^seed;
            for i in 0..12500{
                let q=next(&mut r);let id=if rotating{1+(q%6)as i32}else{1};
                assert!(a.select_material(id)&&legacy.select_material(id));
                typed.set_validated_selection(typed.world.catalog().bind_legacy(id as u8).unwrap());
                let (dt,s,f,lx,ly,act)=if i==0&&seed%2==0{(0.,0.,0.,0.,-0.24,2)}
                  else if i==1&&seed%2==0{(0.,0.,0.,0.,0.,3)}
                  else{([0.,0.0083,0.0167,0.05,0.1,0.25,f32::NAN][(q as usize)%7],signed(&mut r),signed(&mut r),
                    if q%101==0{f32::INFINITY}else{signed(&mut r)*0.5},if q%127==0{f32::NAN}else{signed(&mut r)*0.4},q>>13&7)};
                let old_revision=a.world.revision();a.step(dt,s,f,lx,ly,act);legacy.step(dt,s,f,lx,ly,act);
                let changed=typed.step_shared(dt,s,f,lx,ly,act).unwrap();
                assert_eq!(changed,a.world.revision()!=old_revision);
                let aspect=if q%113==0{f32::NAN}else{0.2+(q%600)as f32/100.};
                same_player(&a,&legacy,aspect);same_player(&a,&typed,aspect);
                assert_eq!(a.world.mesh_blocks(),legacy.world.mesh_blocks());
                assert_eq!(a.world.revision(),legacy.world.revision());assert_eq!(a.world.revision(),typed.world.revision());
                for j in 0..4{assert_eq!(a.world.chunk_revision(j),legacy.world.chunk_revision(j))}
                assert!(typed.world.cells().iter().copied().eq(a.world.mesh_blocks().iter().map(|&id|raw[id as usize])));
                if changed{edits+=1}
                if i%128==0||i==12499{
                    assert_eq!(a.world.save(),legacy.world.save());
                    let saved=typed.world.save().unwrap();
                    let restored=PlayableTypedWorld::from_snapshot(1,&saved,catalog()).unwrap();
                    assert_eq!(restored.cells(),typed.world.cells());assert_eq!(restored.save().unwrap(),saved);snapshots+=1;
                }steps+=1;
            }
        }
        println!("PASS ACTUAL production generic legacy+typed rotating={rotating} steps={steps}, edits={edits}, exact pose/velocity/angles/matrix/all material cells/revisions, {snapshots} VXL1+VXS2 snapshot comparisons");
    }
}
