// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
mod fixtures;mod reference;
use owner::{Frame,Shape,Key,PayloadOwner};
use mesh3::{Palette,Anchor,Path,MAX_SECTION_VERTICES};
use flat_render::Renderer;
use std::collections::BTreeSet;
include!("egl_helpers.rs");
type Face=(usize,usize,usize,usize,usize);
fn oracle(o:&PayloadOwner<'_>,k:Key)->BTreeSet<Face>{
    let ids=fixtures::ids(o.registry());let mut s=BTreeSet::new();let dirs=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
    for y in 0..16{for z in 0..16{for x in 0..16{
        let g=[k.x*16+x as i32,k.y*16+y as i32,k.z*16+z as i32];
        let id=ids[..8].iter().position(|&r|Some(r)==o.block_cell(g[0],g[1],g[2]));
        let Some(id)=id else{continue};if id==0{continue}
        for (f,d) in dirs.iter().enumerate(){
            if o.block_cell(g[0]+d[0],g[1]+d[1],g[2]+d[2])==Some(ids[0]){
                assert!(s.insert((f,x,y,z,id)));
            }
        }
    }}}s
}
fn greedy_flat(o:&PayloadOwner<'_>,p:&Palette,a:&Anchor)->(Vec<world::Vertex>,usize,usize,usize){
    let mut vertices=Vec::new();let mut rects=Vec::new();let mut faces=0;let mut merges=0;let mut sections=0;
    for k in o.frame().keys(){
        let s=mesh3::signature(o,p,k).unwrap();
        let st=mesh3::greedy(o,p,&s,&mut rects,MAX_SECTION_VERTICES/6).unwrap();
        let expected=oracle(o,k);assert_eq!(st.known_faces as usize,expected.len());
        let (_,refst,_)=reference::section(o,k);assert_eq!(st,refst);
        let mut found=BTreeSet::new();
        for r in &rects{
            let f=r.face as usize;for dv in 0..r.height as usize{for du in 0..r.width as usize{
                let u=r.u as usize+du;let v=r.v as usize+dv;let plane=r.plane as usize;
                let (x,y,z)=match f{0|1=>(plane,v,u),2|3=>(u,plane,v),4|5=>(u,v,plane),_=>panic!()};
                assert!(found.insert((f,x,y,z,r.material as usize)),"overlapping rects");
            }}
            let off=a.offset(k).unwrap();
            for mut q in mesh3::rect_vertices(*r,p).unwrap(){for j in 0..3{q.position[j]+=off[j]}vertices.push(q)}
        }
        assert_eq!(found,expected);faces+=found.len();merges+=rects.len();sections+=1;
    }(vertices,sections,faces,merges)
}
fn dot(a:[f32;3],b:[f32;3])->f32{a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn cross(a:[f32;3],b:[f32;3])->[f32;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn norm(v:[f32;3])->[f32;3]{let d=dot(v,v).sqrt();v.map(|x|x/d)}
fn perspective(r:u8,h:u8)->[f32;16]{
    let center=[8.,8.*h as f32,8.];let f=norm([-1.,-0.7,-1.]);let right=norm(cross(f,[0.,1.,0.]));let up=cross(right,f);
    let extent=(16.*r as f32+8.).max(8.*h as f32);
    let eye=std::array::from_fn(|i|center[i]-f[i]*extent*3.6);
    let z=f.map(|v|-v);let view=[right[0],up[0],z[0],0.,right[1],up[1],z[1],0.,right[2],up[2],z[2],0.,-dot(right,eye),-dot(up,eye),-dot(z,eye),1.];
    let near=0.1;let far=1024.;let q=1.7320508;
    let proj=[q/(W as f32/H as f32),0.,0.,0.,0.,q,0.,0.,0.,0.,(far+near)/(near-far),-1.,0.,0.,2.*far*near/(near-far),0.];
    std::array::from_fn(|i|{let col=i/4;let row=i%4;(0..4).map(|k|proj[k*4+row]*view[col*4+k]).sum()})
}
fn camera(r:u8,h:u8,kind:usize)->[f32;16]{
    let (x,y,z)=(8.,8.*h as f32,8.);let q=0.9/(16.*r as f32+8.);let b=0.9/(8.*h as f32);
    match kind{
        0=>[q,0.,0.,0.,0.,0.,-b,0.,0.,-q,0.,0.,-x*q,z*q,y*b,1.],
        1=>[q,0.,0.,0.,0.,b,0.,0.,0.,0.,q,0.,-x*q,-y*b,-z*q,1.],
        2=>[0.,0.,q,0.,0.,b,0.,0.,-q,0.,0.,0.,z*q,-y*b,-x*q,1.],
        _=>perspective(r,h),
    }
}
fn main(){unsafe{
    let r=fixtures::registry(false);let p=Palette::new(&r).unwrap();let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());
    let(mut major,mut minor)=(0,0);assert_ne!(eglInitialize(d,&mut major,&mut minor),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];
    let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
    let fb=Offscreen::new();let mut render=Renderer::new().unwrap();render.resize(W,H);
    let mut rev=0u64;let mut frames=0;let mut color_diffs=0;let mut depth_diffs=0;let mut sections=0;let mut faces=0;let mut merges=0;
    for (rad,h,cx,cz,cy,case) in [(1,2,-1,-2,-2,"vertical"),(1,1,0,0,0,"sparse"),(0,2,1_875_000,-1_875_000,62,"checker"),(0,2,-1_875_000,1_875_000,-64,"dense"),(1,2,0,0,0,"uniform"),(1,2,0,0,0,"empty"),(1,2,0,0,0,"layer")]{
        let f=Frame::new(Shape::new(rad,h).unwrap(),cx,cz,cy).unwrap();
        let o=fixtures::load(&r,f,|x,y,z|match case{"uniform"=>3,"layer"=>if y.rem_euclid(16)<=7 {3}else{0},_=>fixtures::shape(case,42,x,y,z)});
        let a=Anchor::new(f).unwrap();let(v,ns,nf,nm)=greedy_flat(&o,&p,&a);let(base,_)=reference::flat(&o,a.key());assert_eq!(base.len(),nf*6);assert_eq!(v.len(),nm*6);
        sections+=ns;faces+=nf;merges+=nm;
        if nm>0{
            let mut limited=Vec::new();
            for key in f.keys(){
                let sig=mesh3::signature(&o,&p,key).unwrap();
                let mut valid=Vec::new();mesh3::greedy(&o,&p,&sig,&mut valid,MAX_SECTION_VERTICES/6).unwrap();
                if !valid.is_empty(){
                    assert_eq!(mesh3::greedy(&o,&p,&sig,&mut limited,0),Err(mesh3::Error::Limit));assert!(limited.is_empty());
                    let mut stale=sig;stale.center.revision=stale.center.revision.wrapping_add(1);
                    assert_eq!(mesh3::greedy(&o,&p,&stale,&mut valid,MAX_SECTION_VERTICES/6),Err(mesh3::Error::Stale));assert!(valid.is_empty());break
                }
            }
        }
        for bad in [mesh3::Rect{face:6,plane:0,u:0,v:0,width:1,height:1,material:1},mesh3::Rect{face:0,plane:0,u:15,v:0,width:2,height:1,material:1},mesh3::Rect{face:0,plane:0,u:0,v:0,width:1,height:1,material:0}]{
            assert!(mesh3::rect_vertices(bad,&p).is_err());
        }
        println!("{case},sections={ns},unit_faces={nf},rectangles={nm},float_bytes={}->{},rect_record_bytes={}",base.len()*24,v.len()*24,nm*std::mem::size_of::<mesh3::Rect>());
        for k in 0..4{
            let m=camera(rad,h,k);rev+=1;fb.begin();render.draw(&base,rev,&m).unwrap();let a=fb.snapshot();
            rev+=1;fb.begin();render.draw(&v,rev,&m).unwrap();let b=fb.snapshot();
            let dc=a.color.chunks_exact(4).zip(b.color.chunks_exact(4)).filter(|(x,y)|x!=y).count();
            let dd=a.depth.chunks_exact(4).zip(b.depth.chunks_exact(4)).filter(|(x,y)|x!=y).count();
            println!("raster,{case},camera={k},color_diff={dc},depth_diff={dd}");
            color_diffs+=dc;depth_diffs+=dd;frames+=1;
        }
    }
    println!("PASS exact unit face coverage sections={sections}, faces={faces}, rectangles={merges}, frames={frames}, pixels={}, color_diffs={color_diffs}, depth_diffs={depth_diffs}; pixel differences are explicit rejection evidence",frames*W*H);
    render.destroy();fb.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
}}
