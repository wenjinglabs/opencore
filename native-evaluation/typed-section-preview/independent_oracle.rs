// SPDX-License-Identifier: Apache-2.0
#[path="../voxel-opt/native/world.rs"]mod world;
#[path="../voxel-opt/native/render.rs"]mod render;
#[path="preview.rs"]mod preview;
use std::{collections::BTreeSet,ffi::c_void,ptr};
use typed_core_safe::world::{StateSection,StateId};
fn id(x:u8)->StateId{StateId::from_byte(x).unwrap()}
fn data(origin:[i32;3],cells:&[u8;4096])->Vec<u8>{StateSection::new(origin,cells.iter().map(|&v|id(v)).collect()).unwrap().save()}
fn idx(p:[i32;3])->usize{(p[0]+16*p[2]+256*p[1])as usize}
const DIR:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
type Face=([i32;3],usize,u8);
fn expected(c:&[u8;4096])->(BTreeSet<Face>,u32){
 let mut set=BTreeSet::new();let mut unknown=0;
 for y in 0..16{for z in 0..16{for x in 0..16{
   let p=[x,y,z];let own=c[idx(p)];if own<3{continue}
   for (f,d) in DIR.iter().enumerate(){let q=std::array::from_fn(|i|p[i]+d[i]);if q.iter().any(|x|!(0..16).contains(x)){unknown+=1}
    else if c[idx(q)]<3{assert!(set.insert((p,f,own)));}}
 }}}
 (set,unknown)
}
fn sub(a:[i32;3],b:[i32;3])->[i32;3]{std::array::from_fn(|i|a[i]-b[i])}
fn cross(a:[i32;3],b:[i32;3])->[i32;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn color(state:u8,face:usize)->[f32;3]{
 let base=match state{3=>[0.57f32,0.59,0.62],4=>[0.46,0.30,0.17],5=>[0.88,0.77,0.47],6=>[0.10,0.80,0.47],9..=11=>if(state-9)as usize==face/2{[0.77,0.57,0.31]}else{[0.45,0.26,0.12]},_=>panic!("unexpected state")};
 base.map(|v|v*[0.8,0.63,1.0,0.50,0.87,0.70][face])
}
fn geometry(c:&[u8;4096])->usize{
 let g=preview::geometry(&data([-30_000_000,96,30_000_000],c)).unwrap();
 let (wanted,deferred)=expected(c);assert_eq!(g.known,wanted.len());assert_eq!(g.deferred,deferred);
 assert_eq!(g.vertices.len(),6*g.known);
 let mut got=BTreeSet::new();
 for q in g.vertices.chunks_exact(6){
    let p:Vec<[i32;3]>=q.iter().map(|v|{
      assert!(v.position.iter().all(|&x|x.fract()==0.&&(0.0..=16.0).contains(&x)));v.position.map(|x|x as i32)
    }).collect();
    assert_eq!(p[0],p[3]);assert_eq!(p[2],p[4]);
    let n=cross(sub(p[1],p[0]),sub(p[2],p[0]));let face=DIR.iter().position(|&d|d==n).unwrap();
    assert_eq!(cross(sub(p[4],p[3]),sub(p[5],p[3])),n);
    let axis=face/2;let mut own=std::array::from_fn(|i|p.iter().map(|x|x[i]).min().unwrap());if face%2==0{own[axis]-=1}
    assert!(own.iter().all(|x|(0..16).contains(x)));
    let state=c[idx(own)];assert!(got.insert((own,face,state)));let want=color(state,face).map(f32::to_bits);
    for v in q{assert_eq!(v.color.map(f32::to_bits),want);}
 }
 assert_eq!(got,wanted);g.vertices.len()
}
type E=*mut c_void;
unsafe extern "C" {
 fn eglGetDisplay(native:E)->E;fn eglInitialize(display:E,major:*mut i32,minor:*mut i32)->u32;
 fn eglBindAPI(api:u32)->u32;fn eglChooseConfig(display:E,attrib:*const i32,configs:*mut E,config_size:i32,num:*mut i32)->u32;
 fn eglCreatePbufferSurface(display:E,config:E,attrib:*const i32)->E;
 fn eglCreateContext(display:E,config:E,share:E,attrib:*const i32)->E;
 fn eglMakeCurrent(display:E,draw:E,read:E,context:E)->u32;
 fn eglDestroySurface(display:E,surface:E)->u32;fn eglDestroyContext(display:E,context:E)->u32;fn eglTerminate(display:E)->u32;
 fn glReadPixels(x:i32,y:i32,w:i32,h:i32,fmt:u32,typ:u32,pixels:*mut c_void);
 fn glGetError()->u32;fn glGetString(name:u32)->*const i8;
}
const W:i32=224;const H:i32=160;
fn screen()->Vec<u8>{let mut v=vec![0;(W*H*4)as usize];unsafe{glReadPixels(0,0,W,H,0x1908,0x1401,v.as_mut_ptr().cast())};assert_eq!(unsafe{glGetError()},0);v}
fn sky(p:&[u8])->bool{p[..3].iter().zip([110u8,171,230]).all(|(&a,b)|a.abs_diff(b)<=1)}
fn gpu()->u64{unsafe{
 let d=eglGetDisplay(ptr::null_mut());let(mut a,mut b)=(0,0);assert_ne!(eglInitialize(d,&mut a,&mut b),0);assert_ne!(eglBindAPI(0x30a0),0);
 let attrs=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3025,24,0x3038];let mut cfg=ptr::null_mut();let mut count=0;
 assert_ne!(eglChooseConfig(d,attrs.as_ptr(),&mut cfg,1,&mut count),0);assert_eq!(count,1);
 let surface=eglCreatePbufferSurface(d,cfg,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surface.is_null());
 let mut cell=[0;4096];for y in 6..10{for z in 6..10{for x in 6..10{cell[idx([x,y,z])]=if x%2==0{3}else{11};}}}
 let source=data([0,0,0],&cell);assert_eq!(preview::create(&source),preview::GL_CREATE);
 let mut frames=0;
 for _ in 0..3{
    let ctx=eglCreateContext(d,cfg,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());assert_ne!(eglMakeCurrent(d,surface,surface,ctx),0);
    assert_eq!(preview::create(&source),0);
    preview::resize(W,H);assert_eq!(preview::draw(0.5,0.3,1.0),0);let first=screen();assert!(first.chunks_exact(4).any(|p|!sky(p)));frames+=1;
    assert_eq!(preview::draw(0.5,0.3,1.),0);assert_eq!(first,screen());frames+=1;
    assert_eq!(preview::draw(1.7,0.6,0.85),0);assert_ne!(first,screen());frames+=1;
    assert_eq!(preview::draw(f32::NAN,0.5,1.),preview::CAMERA);
    // Context mismatch must fail closed without drawing or GL deletion.
    assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_eq!(preview::draw(0.,0.,1.),preview::INACTIVE);
    assert_ne!(eglMakeCurrent(d,surface,surface,ctx),0);
    assert_eq!(preview::draw(0.5,0.3,1.),0);assert_eq!(first,screen());frames+=1;
    preview::release();preview::release();assert_eq!(preview::draw(0.,0.,1.),preview::INACTIVE);
    assert_eq!(preview::create(&data([0;3],&[3;4096])),0);preview::resize(W,H);
    assert_eq!(preview::draw(0.5,0.3,1.),0);assert!(screen().chunks_exact(4).all(sky));frames+=1; // all opaque boundary deferred, no known faces
    preview::release();
    assert_eq!(preview::create(&data([0;3],&[7;4096])),16);
    assert_eq!(preview::draw(0.,0.,1.),preview::INACTIVE);
    assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);
 }
 assert_ne!(eglDestroySurface(d,surface),0);assert_ne!(eglTerminate(d),0);
 frames
}}
fn main(){
 let mut seed=123439u64;let allowed=[0,1,2,3,4,5,6,9,10,11];let mut total=0;
 for n in 0..110{
    let mut c=[0u8;4096];for (i,v)in c.iter_mut().enumerate(){seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;*v=match n%7{0=>allowed[n%10],1=>allowed[(seed%10)as usize],2=>if(i%16+i/16%16+i/256)%2==0{3}else{0},3=>if i%17==0{9}else{2},4=>if i/256<8{4}else{1},5=>if i%37==0{11}else{0},_=>6};}total+=geometry(&c);
 }
 for v in (0..72).filter(|x|!allowed.contains(x)){let mut c=[0;4096];c[137]=v;assert!(matches!(preview::geometry(&data([0;3],&c)),Err(16)));}
 assert!(matches!(preview::geometry(&[0;4119]),Err(9)));
 for (w,h) in [(1920,1080),(1080,1920),(1,8192),(8192,1)]{
    for i in 0..24{
      let m=preview::matrix(w,h,i as f32*0.3,0.8-(i as f32)*0.06,1.).unwrap();
      let corners=[[0.,0.,0.],[0.,0.,16.],[0.,16.,0.],[0.,16.,16.],[16.,0.,0.],[16.,0.,16.],[16.,16.,0.],[16.,16.,16.]];
      for p in corners{let clip:[f32;4]=std::array::from_fn(|j|m[j]*p[0]+m[4+j]*p[1]+m[8+j]*p[2]+m[12+j]);assert!(clip[3]>0.0);assert!(clip[..3].iter().all(|x|x.abs()<=clip[3]+1e-3));}
    }
 }
 let frames=gpu();println!("PASS independent typed preview {total} exact UNIT vertices/color/winding/unknown counts + {frames} real EGL pixel/lifecycle frames ({} pixels), invalid shape/no context/mismatch/camera gates",frames*W as u64*H as u64);
}
