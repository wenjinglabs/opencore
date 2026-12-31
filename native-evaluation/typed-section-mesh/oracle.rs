// SPDX-License-Identifier: Apache-2.0
//! Independent naive per-voxel/per-direction geometry oracle, used only for QA.
use crate::{mesh::Mesh,world::{BlockState,FACE_DIRS,Neighborhood,SectionView,StateId}};
use std::collections::BTreeSet;
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct Unit{pub cell:[i32;3],pub face:u8,pub state:u8,pub role:u8}
pub type Faces=BTreeSet<Unit>;
pub type Deferred=BTreeSet<([i32;3],u8)>;
fn classify(id:StateId)->Option<bool>{
    match id.state(){
        BlockState::Air|BlockState::CaveAir|BlockState::VoidAir=>Some(false),
        BlockState::Stone|BlockState::Dirt|BlockState::Sand|BlockState::EmeraldBlock|BlockState::OakLog{..}=>Some(true),
        _=>None,
    }
}
fn role(id:StateId,face:usize)->u8{
    match id.state(){
        BlockState::OakLog{..}=>{
            let canonical=id.state().canonical();
            let end=if canonical.ends_with("axis=x"){face==0||face==1}else if canonical.ends_with("axis=y"){face==2||face==3}else{assert!(canonical.ends_with("axis=z"));face==4||face==5};
            if end{2}else{1}
        },_=>0
    }
}
pub fn expected(n:&Neighborhood<'_>)->(Faces,Deferred){
    let mut faces=Faces::new();let mut deferred=Deferred::new();
    for y in 0..16{for z in 0..16{for x in 0..16{
        let p=[x as i32,y as i32,z as i32];
        let id=n.center.at_xyz(x,y,z).unwrap();
        if !classify(id).expect("expected supported center"){continue}
        for (face,d)in FACE_DIRS.iter().enumerate(){
            let q=[p[0]+d[0],p[1]+d[1],p[2]+d[2]];
            match n.sample(q).unwrap(){
                Some(next) if !classify(next).expect("expected supported neighbor")=>{
                    assert!(faces.insert(Unit{cell:p,face:face as u8,state:id.byte(),role:role(id,face)}));
                }
                Some(_)=>{},
                None=>{assert!(deferred.insert((p,face as u8)));}
            }
        }
    }}}
    (faces,deferred)
}
fn cross(a:[i32;3],b:[i32;3])->[i32;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn sub(a:[i32;3],b:[i32;3])->[i32;3]{[a[0]-b[0],a[1]-b[1],a[2]-b[2]]}
fn uv(face:u8)->(usize,usize){match face{0|1=>(2,1),2|3=>(0,2),4|5=>(0,1),_=>panic!("bad face")}}
pub fn actual(mesh:&Mesh)->(Faces,Deferred){
    let mut faces=Faces::new();let mut deferred=Deferred::new();
    for &q in &mesh.quads{
        let d=FACE_DIRS[q.face()as usize];
        let [w,h]=q.extents();assert!(w>0&&w<=16&&h>0&&h<=16);
        let points=q.corners().map(|p|p.map(i32::from));
        assert!(points.iter().flatten().all(|&x|(0..=16).contains(&x)));
        for t in [[0,1,2],[0,2,3]]{
            let normal=cross(sub(points[t[1]],points[t[0]]),sub(points[t[2]],points[t[0]]));
            assert_eq!(normal,[d[0]*i32::from(w)*i32::from(h),d[1]*i32::from(w)*i32::from(h),d[2]*i32::from(w)*i32::from(h)]);
        }
        let (u,v)=uv(q.face());let axis=q.face()as usize/2;
        let origin=q.origin().map(i32::from);
        let state=StateId::from_byte(q.state()).unwrap();assert!(classify(state).unwrap());
        assert_eq!(q.role(),role(state,q.face()as usize));
        for i in 0..w{for j in 0..h{
            let mut p=origin;p[u]+=i as i32;p[v]+=j as i32;if d[axis]>0{p[axis]-=1}
            assert!(p.iter().all(|&x|(0..16).contains(&x)));
            assert!(faces.insert(Unit{cell:p,face:q.face(),state:q.state(),role:q.role()}),"duplicate face");
        }}
    }
    for (f,rows) in mesh.deferred.iter().enumerate(){
        let (ua,va)=uv(f as u8);
        for(v,&row)in rows.iter().enumerate(){for u in 0..16{
            if row&(1<<u)==0{continue}
            let mut p=[0;3];p[ua]=u as i32;p[va]=v as i32;p[f/2]=if f%2==0{15}else{0};
            assert!(deferred.insert((p,f as u8)));
        }}
    }
    (faces,deferred)
}
#[allow(dead_code)]
pub fn uniform(id:StateId)->SectionView<'static>{SectionView::Uniform(id)}
