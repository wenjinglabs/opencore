// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
use candidate::FaceTable;
use fixtures::{Temp,fill,materials};
use world::Vertex;
use std::path::Path;
fn exact(a:&[Vertex],b:&[Vertex]){
    assert_eq!(a.len(),b.len());
    for (i,(a,b)) in a.iter().zip(b).enumerate(){
        assert_eq!(a.position.map(f32::to_bits),b.position.map(f32::to_bits),"position {i}");
        assert_eq!(a.color.map(f32::to_bits),b.color.map(f32::to_bits),"color {i}");
    }
}
fn check_mesh(a:&typed_runtime::Active,t:&FaceTable,orig:&mut Vec<Vertex>,fast:&mut Vec<Vertex>)->usize{
    let revision=a.game.world.revision();
    a.mesh_reference(orig).unwrap();assert!(t.build(&a.game.world,fast).unwrap());
    exact(orig,fast);assert_eq!(orig.capacity(),fast.capacity(),"same retained capacity");
    // Actual integrated Active owns its cached table and selects fast/fallback;
    // rerun into same Vec, no extra retained mesh.
    a.mesh(fast).unwrap();exact(orig,fast);assert_eq!(orig.capacity(),fast.capacity());
    assert_eq!(a.game.world.revision(),revision,"mesh revision unchanged");orig.len()
}
fn main(){
    let root=std::env::args().nth(1).unwrap();let root=Path::new(&root);
    let mut meshes=0usize;let mut vertices=0usize;let mut table_bytes=0;
    for seed in 1..=8u32{
        for case in ["terrain","empty","solid","checker","sparse","dense","mixed","boundary"]{
            let temp=Temp::new(root);let mut a=temp.active(seed);fill(&mut a,case,seed);
            let t=FaceTable::new(&a.game.world).unwrap().unwrap();table_bytes=t.backing_bytes();
            assert_eq!(a.game.world.catalog().material_count(),8);
            let mut orig=Vec::new();let mut fast=Vec::new();
            let before=a.game.world.save().unwrap();
            vertices+=check_mesh(&a,&t,&mut orig,&mut fast);meshes+=1;
            assert_eq!(a.game.world.save().unwrap(),before,"no material mutation");
            vertices+=check_mesh(&a,&t,&mut orig,&mut fast);meshes+=1;
            let m=materials(&a);
            for (i,(x,y,z)) in [(5,13,8),(15,8,15),(16,8,16),(31,23,31),(0,0,0),(16,0,15)].into_iter().enumerate(){
                a.game.world.edit(x,y,z,m[(seed as usize+i)%8]).unwrap();
                let bytes=a.game.world.save().unwrap();
                vertices+=check_mesh(&a,&t,&mut orig,&mut fast);meshes+=1;
                assert_eq!(a.game.world.save().unwrap(),bytes);
            }
        }
    }
    // Capacity compatibility: caller-owned unusual allocation must not be
    // replaced with a different growth history; caller invokes exact baseline.
    let temp=Temp::new(root);let mut a=temp.active(88);
    let t=FaceTable::new(&a.game.world).unwrap().unwrap();
    for cap in [1,2,3,5,7,9,15,31,100,1000,32769]{
        let mut refv=Vec::with_capacity(cap);let mut candidate=Vec::with_capacity(cap);
        candidate.push(Vertex{position:[0.;3],color:[0.;3]});
        let old_cap=candidate.capacity();let old_len=candidate.len();
        assert!(!t.build(&a.game.world,&mut candidate).unwrap(),"unusual cap fallback {cap}");
        assert_eq!((candidate.capacity(),candidate.len()),(old_cap,old_len));
        a.mesh_reference(&mut refv).unwrap();a.mesh(&mut candidate).unwrap();
        exact(&refv,&candidate);assert_eq!(refv.capacity(),candidate.capacity());
    }
    // Foreign policy/catalog colors never alias, even with equal raw IDs.
    let pack=slots::manifest::assemble(&[include_str!("../native-mod-manifest/samples/native-demo.nmod")]).unwrap();
    let other=slots::Catalog::new(&pack,&[slots::Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[1,2,3]}]).unwrap();
    let mut slots=slots::TypedSlots::new(other);slots.create(1,88).unwrap();let foreign=slots.into_playable().unwrap();
    // Production cache/dispatch actually uses the same approved candidate.
    let mut refv=Vec::new();let mut integrated=Vec::new();
    a.mesh_reference(&mut refv).unwrap();a.mesh(&mut integrated).unwrap();
    exact(&refv,&integrated);assert_eq!(refv.capacity(),integrated.capacity());
    let mut out=Vec::new();out.push(Vertex{position:[0.;3],color:[0.;3]});
    let saved=foreign.save().unwrap();assert_eq!(t.build(&foreign,&mut out),Err(slots::Error::PolicyMismatch));
    assert!(out.is_empty());assert_eq!(foreign.save().unwrap(),saved);
    // Test-only replacement of public Game world bypasses normal owner API;
    // even then cached actual Active table rejects mismatched catalog.
    a.game.world=foreign;
    out.push(Vertex{position:[0.;3],color:[0.;3]});
    assert_eq!(a.mesh(&mut out),Err(typed_runtime::CORRUPT));assert!(out.is_empty());

    // Future 9-material catalog is not truncated or guessed; reference only.
    let larger=slots::Catalog::new(&pack,&[
        slots::Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[230,141,47]},
        slots::Approval{canonical:"native_demo:slate_chunk\tgrade=rough",rgb:[60,70,80]},
    ]).unwrap();
    let mut slots=slots::TypedSlots::new(larger);slots.create(1,22).unwrap();let bigger=slots.into_playable().unwrap();
    assert_eq!(bigger.catalog().material_count(),9);
    assert!(FaceTable::new(&bigger).unwrap().is_none());
    // A repaired-checksum invalid raw code cannot become PlayableTypedWorld.
    let mut bad=bigger.save().unwrap();bad[112..114].copy_from_slice(&65535u16.to_le_bytes());
    let end=bad.len()-4;let crc=slots::crc32(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());
    let larger_again=slots::Catalog::new(&pack,&[
        slots::Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[230,141,47]},
        slots::Approval{canonical:"native_demo:slate_chunk\tgrade=rough",rgb:[60,70,80]},
    ]).unwrap();
    assert!(matches!(slots::PlayableTypedWorld::from_snapshot(1,&bad,larger_again),Err(slots::Error::UnknownCode)));

    println!("PASS exact typed mesh {meshes} rebuilds, {vertices} bit-exact ordered vertices, capacities/save/revision equal; 11 unusual-cap fallbacks, foreign policy rejected, larger catalog fallback; retained table {table_bytes} B");
}
