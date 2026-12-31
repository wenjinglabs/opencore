// SPDX-License-Identifier: Apache-2.0
//! Independent read-only geometry oracle: direct exact state identities,
//! Euclidean neighbor coordinates and oriented tangent construction.
use anvil_typed_import::ImportedSection;
use crate::{Neighborhood,Stats,Vertex};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]enum C{A,S,D,U}
fn class(s:&ImportedSection,x:i32,y:i32,z:i32)->C{
    assert!((0..16).contains(&x)&&(0..16).contains(&y)&&(0..16).contains(&z));
    let Some(v)=s.at((x+16*z+256*y)as usize)else{panic!("validated cell missing")};
    if v.properties().next().is_some(){return C::U}
    if v.name()=="minecraft:air"{C::A}else if v.name()=="minecraft:stone"{C::S}else if v.name()=="minecraft:dirt"{C::D}else{C::U}
}
type V=[i32;3];
fn plus(a:V,b:V)->V{std::array::from_fn(|i|a[i]+b[i])}
fn minus(a:V,b:V)->V{std::array::from_fn(|i|a[i]-b[i])}
fn cross(a:V,b:V)->V{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn geometry(f:usize,o:V)->([V;4],V){
    let(delta,u,v,n)=match f{
        0=>([1,0,0],[0,1,0],[0,0,1],[1,0,0]),
        1=>([0,0,1],[0,1,0],[0,0,-1],[-1,0,0]),
        2=>([0,1,1],[1,0,0],[0,0,-1],[0,1,0]),
        3=>([0,0,0],[1,0,0],[0,0,1],[0,-1,0]),
        4=>([1,0,1],[0,1,0],[-1,0,0],[0,0,1]),
        5=>([0,0,0],[0,1,0],[1,0,0],[0,0,-1]),
        _=>panic!("face"),
    };
    let a=plus(o,delta);([a,plus(a,u),plus(plus(a,u),v),plus(a,v)],n)
}
pub fn check(n:&Neighborhood<'_,'_>,vertices:&[Vertex],expected:Stats)->usize{
    let mut st=Stats::default();let mut offset=0;
    for y in 0..16{for z in 0..16{for x in 0..16{
        let center=class(n.center(),x,y,z);
        let material=match center{C::A=>{st.air_cells+=1;continue},C::U=>{st.unsupported_cells+=1;continue},C::S=>{st.stone_cells+=1;0},C::D=>{st.dirt_cells+=1;1}};
        for (f,d) in [[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]].into_iter().enumerate(){
            let q=plus([x,y,z],d);
            let other=if q.iter().all(|i|(0..16).contains(i)){Some(class(n.center(),q[0],q[1],q[2]))}
                else{n.neighbor(f).map(|s|class(s,q[0].rem_euclid(16),q[1].rem_euclid(16),q[2].rem_euclid(16)))};
            match other{Some(C::A)=>{},Some(C::S|C::D)=>{st.hidden_supported_faces+=1;continue},Some(C::U)=>{st.deferred_unsupported_faces+=1;continue},None=>{st.deferred_missing_faces+=1;continue}}
            let(corners,normal)=geometry(f,[x,y,z]);
            assert_eq!(cross(minus(corners[1],corners[0]),minus(corners[2],corners[0])),normal);
            assert_eq!(cross(minus(corners[2],corners[0]),minus(corners[3],corners[0])),normal);
            let base: [f32;3]=if material==0{[0.62,0.64,0.65]}else{[0.54,0.43,0.32]};
            let brightness=[0.79f32,0.66,1.,0.53,0.72,0.86][f];
            let color=base.map(|v|v*brightness);
            for i in [0,1,2,0,2,3]{
                let v=vertices.get(offset).expect("expected vertex");
                assert_eq!(v.xyz,corners[i].map(|n|n as u8));
                assert_eq!(v.tag,(material*6+f)as u8);
                let expanded=v.expand().unwrap();
                assert_eq!(expanded.position.map(f32::to_bits),corners[i].map(|p|(p as f32).to_bits()));
                assert_eq!(expanded.color.map(f32::to_bits),color.map(f32::to_bits));
                offset+=1;
            }
            st.known_faces+=1;
        }
    }}}
    assert_eq!(st,expected);assert!(st.consistent());assert_eq!(offset,vertices.len());offset
}
