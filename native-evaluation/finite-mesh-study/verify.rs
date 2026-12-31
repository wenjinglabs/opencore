#![allow(dead_code)]
include!("modules.rs");
use candidate::FaceTable;
use world::Vertex;
use fixtures::*;
fn dispatch<const N:usize>(w:&slots::PlayableTypedWorld,t:Option<&FaceTable<N>>,out:&mut Vec<Vertex>){
    if let Some(t)=t{if t.build(w,out).unwrap(){return}}
    typed_runtime::mesh_world_reference(w,out).unwrap();
}
fn check(w:&slots::PlayableTypedWorld,t:&FaceTable<9>,a:&mut Vec<Vertex>,b:&mut Vec<Vertex>)->usize{
    let rev=w.revision();let save=w.save().unwrap();
    typed_runtime::mesh_world_reference(w,a).unwrap();dispatch(w,Some(t),b);exact(a,b);
    assert_eq!(a.capacity(),b.capacity());assert_eq!(w.revision(),rev);assert_eq!(w.save().unwrap(),save);
    a.len()
}
fn main(){
    assert_eq!(std::mem::size_of::<old8::FaceTable>(),std::mem::size_of::<FaceTable<8>>());
    let t=typed_world(7,[230,141,47]);let old=old8::FaceTable::new(&t).unwrap().unwrap();let new=FaceTable::<8>::new(&t).unwrap().unwrap();
    let(mut a,mut b)=(Vec::new(),Vec::new());assert!(old.build(&t,&mut a).unwrap());assert!(new.build(&t,&mut b).unwrap());
    exact(&a,&b);assert_eq!(a.capacity(),b.capacity());
    let mut meshes=0;let mut vertices=0usize;
    for seed in 1..=6{
        for kind in ["terrain","finite_placed","empty","solid","checker","sparse","dense","mixed","boundary"]{
            let mut w=finite_world(seed);fill(&mut w,kind,seed);
            assert_eq!(w.catalog().material_count(),9);assert!(old8::FaceTable::new(&w).unwrap().is_none());
            assert!(FaceTable::<8>::new(&w).unwrap().is_none());
            let t=FaceTable::<9>::new(&w).unwrap().unwrap();
            let (mut a,mut b)=(Vec::new(),Vec::new());
            vertices+=check(&w,&t,&mut a,&mut b);meshes+=1;
            vertices+=check(&w,&t,&mut a,&mut b);meshes+=1;
            let m=mats(&w);
            for (j,(x,y,z)) in [(5,13,8),(15,8,15),(16,8,16),(31,23,31),(0,0,0),(16,0,15)].into_iter().enumerate(){
                w.edit(x,y,z,m[(seed as usize+j)%9]).unwrap();vertices+=check(&w,&t,&mut a,&mut b);meshes+=1;
            }
        }
    }
    // Actual grow/shrink route and unusual preassigned capacity fallback.
    let mut w=finite_world(77);let t=FaceTable::<9>::new(&w).unwrap().unwrap();
    for cap in [0,1,2,3,4,5,6,7,8,9,15,31,100,1000,32769]{
        let mut a=Vec::with_capacity(cap);let mut b=Vec::with_capacity(cap);
        for kind in ["empty","terrain","checker","empty","finite_placed","sparse"]{
            // regenerate from a fixed finite catalog; same numeric ids/policy,
            // table valid across exact semantic world identity.
            w=finite_world(77);fill(&mut w,kind,77);
            if b.capacity()!=0&&(b.capacity()<4||!b.capacity().is_power_of_two()){
                let old=b.clone();let before=b.capacity();assert!(!t.build(&w,&mut b).unwrap());exact(&b,&old);assert_eq!(b.capacity(),before);
            }
            vertices+=check(&w,&t,&mut a,&mut b);meshes+=1;
        }
    }
    let foreign=foreign_world();let before=foreign.save().unwrap();
    let mut out=vec![Vertex{position:[0.;3],color:[0.;3]}];
    assert_eq!(t.build(&foreign,&mut out),Err(slots::Error::PolicyMismatch));assert!(out.is_empty());assert_eq!(foreign.save().unwrap(),before);
    let larger=ten_world();assert_eq!(larger.catalog().material_count(),10);assert!(FaceTable::<9>::new(&larger).unwrap().is_none());
    let mut a=Vec::new();let mut b=Vec::new();typed_runtime::mesh_world_reference(&larger,&mut a).unwrap();dispatch::<9>(&larger,None,&mut b);exact(&a,&b);assert_eq!(a.capacity(),b.capacity());
    let w=finite_world(9);let c=finite::demo_catalog(&finite::demo_pack().unwrap()).unwrap();
    let mut bad=w.save().unwrap();bad[112..114].copy_from_slice(&u16::MAX.to_le_bytes());let e=bad.len()-4;let checksum=slots::crc32(&bad[..e]);bad[e..].copy_from_slice(&checksum.to_le_bytes());
    assert!(matches!(slots::PlayableTypedWorld::from_snapshot(1,&bad,c),Err(slots::Error::UnknownCode)));
    println!("PASS {meshes} exact meshes, {vertices} ordered vertices and capacities/save/revisions; old8 vs generic8 {} B, generic9 {} B, odd capacity/foreign/10+ fallback checked",std::mem::size_of::<FaceTable<8>>(),std::mem::size_of::<FaceTable<9>>());
}
