// SPDX-License-Identifier: Apache-2.0
//! QA-only independent full-cell oracle, never retained by SectionRenderer.
use crate::{owner::{Registry,Key},section_play::{Session,LookupCache,Access,ORIGINAL},mesh::{self,Stats},world::Vertex};
const DIR:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
const CORNERS:[[[f32;3];4];6]=[
    [[1.,0.,0.],[1.,1.,0.],[1.,1.,1.],[1.,0.,1.]],
    [[0.,0.,1.],[0.,1.,1.],[0.,1.,0.],[0.,0.,0.]],
    [[0.,1.,1.],[1.,1.,1.],[1.,1.,0.],[0.,1.,0.]],
    [[0.,0.,0.],[1.,0.,0.],[1.,0.,1.],[0.,0.,1.]],
    [[1.,0.,1.],[1.,1.,1.],[0.,1.,1.],[0.,0.,1.]],
    [[0.,0.,0.],[0.,1.,0.],[1.,1.,0.],[1.,0.,0.]],
];
const SHADE:[f32;6]=[0.79,0.66,1.,0.53,0.72,0.86];
const COLORS:[[f32;3];8]=[
    [0.,0.,0.],[0.35,0.65,0.28],[0.48,0.29,0.16],[0.48,0.51,0.54],
    [0.84,0.76,0.49],[0.53,0.34,0.18],[0.19,0.48,0.25],[230f32/255.,141f32/255.,47f32/255.],
];
pub fn section<const STRIPS:bool,C:LookupCache>(s:&Session<'_,STRIPS,C>,reg:&Registry,k:Key)->(Vec<Vertex>,Stats){
    let v=s.view(k).expect("resident");
    let center=s.frame().center();
    // Independent signed integer relative offset, no candidate raw neighbor:
    // ask actual controller's access classification for each adjacent cell.
    let ox=(k.x-center.x)*16;let oz=(k.z-center.z)*16;
    let mut out=Vec::new();let mut stats=Stats::default();
    for y in 0..16i32{for z in 0..16i32{for x in 0..16i32{
        let c=[ox+x,y,oz+z];let index=(x+16*z+256*y)as usize;
        let kind=s.access(c);
        let raw=v.cells[index];let line=reg.canonical(reg.from_raw(raw).unwrap()).unwrap();
        let id=ORIGINAL.iter().position(|&name|name==line);
        match kind{
            Access::Air=>{assert_eq!(id,Some(0));continue},
            Access::Unsupported=>{assert!(id.is_none());stats.unsupported_cells+=1;continue},
            Access::Solid=>assert!(id.is_some_and(|i|i>0)),
            _=>panic!("resident center unavailable"),
        }
        let id=id.unwrap();
        for f in 0..6{
            let d=DIR[f];
            match s.access([c[0]+d[0],c[1]+d[1],c[2]+d[2]]){
                Access::Air=>{},
                Access::Solid=>continue,
                Access::Outside|Access::Missing|Access::Unsupported=>{stats.deferred_faces+=1;continue},
            }
            let color=COLORS[id].map(|v|v*SHADE[f]);
            for i in [0,1,2,0,2,3]{
                let [u,v,w]=CORNERS[f][i];
                out.push(Vertex{position:[x as f32+u,y as f32+v,z as f32+w],color});
            }stats.known_faces+=1;
        }
    }}}
    (out,stats)
}
pub fn flat<const STRIPS:bool,C:LookupCache>(s:&Session<'_,STRIPS,C>,reg:&Registry)->(Vec<Vertex>,Stats){
    let r=mesh::window_radius(s,49).unwrap();let c=s.frame().center();let mut all=Vec::new();let mut stats=Stats::default();
    for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{
        let k=Key{x,z};let (v,st)=section(s,reg,k);stats.add(st);
        let ox=((x-c.x)*16)as f32;let oz=((z-c.z)*16)as f32;
        all.extend(v.into_iter().map(|mut v|{v.position[0]+=ox;v.position[2]+=oz;v}));
    }}(all,stats)
}
pub fn exact(a:&[Vertex],b:&[Vertex]){
    assert_eq!(a.len(),b.len());
    for (a,b)in a.iter().zip(b){
        assert_eq!(a.position.map(f32::to_bits),b.position.map(f32::to_bits));
        assert_eq!(a.color.map(f32::to_bits),b.color.map(f32::to_bits));
    }
}
