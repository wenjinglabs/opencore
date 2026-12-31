#[path="../voxel-opt/native/world.rs"] mod world;
#[path="../voxel-opt/native/game.rs"] mod game;
#[path="../voxel-opt/native/mesh.rs"] mod mesh;
#[path="../voxel-opt/native/render_packed.rs"] mod render_packed;
#[path="quad_mesh.rs"] mod quad_mesh;
#[path="render_quads.rs"] mod render_quads;
use std::{ffi::c_void,ptr};
use world::World;
use render_packed::PackedRenderer;
use render_quads::QuadRenderer;
type E=*mut c_void;
unsafe extern "C"{
 fn eglGetDisplay(native:E)->E;
 fn eglInitialize(display:E,major:*mut i32,minor:*mut i32)->u32;
 fn eglBindAPI(api:u32)->u32;
 fn eglChooseConfig(display:E,attrib:*const i32,configs:*mut E,config_size:i32,num:*mut i32)->u32;
 fn eglCreatePbufferSurface(display:E,config:E,attrib:*const i32)->E;
 fn eglCreateContext(display:E,config:E,share:E,attrib:*const i32)->E;
 fn eglMakeCurrent(display:E,draw:E,read:E,context:E)->u32;
 fn eglDestroySurface(display:E,surface:E)->u32;
 fn eglDestroyContext(display:E,context:E)->u32;
 fn eglTerminate(display:E)->u32;
 fn glGetString(name:u32)->*const i8;
 fn glReadPixels(x:i32,y:i32,w:i32,h:i32,fmt:u32,kind:u32,pixels:*mut c_void);
 fn glGetError()->u32;
}
const W:i32=320;const H:i32=240;
fn frame()->Vec<u8>{
 let mut p=vec![0;(W*H*4)as usize];
 unsafe{glReadPixels(0,0,W,H,0x1908,0x1401,p.as_mut_ptr().cast())};
 assert_eq!(unsafe{glGetError()},0);p
}
fn compare(a:&mut PackedRenderer,b:&mut QuadRenderer,w:&World,m:&[f32;16],rev:&[u64;4])->Vec<u8>{
 let av=std::array::from_fn(|i|{let mut v=Vec::new();mesh::build_chunk(w,i,&mut v);v});
 let bv=std::array::from_fn(|i|{let mut v=Vec::new();quad_mesh::build_chunk(w,i,&mut v);v});
 a.draw(&av,rev,m).unwrap(); let pa=frame();
 b.draw(&bv,rev,m).unwrap(); let pb=frame();
 let diff=pa.chunks_exact(4).zip(pb.chunks_exact(4)).filter(|(a,b)|a!=b).count();
 assert_eq!(diff,0);
 pa
}
fn main(){
 unsafe{
 let d=eglGetDisplay(ptr::null_mut());let(mut a,mut b)=(0,0);assert_ne!(eglInitialize(d,&mut a,&mut b),0);
 assert_ne!(eglBindAPI(0x30a0),0);
 let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3025,24,0x3038];
 let mut config=ptr::null_mut();let mut count=0;
 assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut count),0);assert_eq!(count,1);
 let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
 let mut total=0;
 // Recreate context twice, no shared resources.
 for generation in 0..2 {
 let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());
 assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
 println!("EGL renderer {}",std::ffi::CStr::from_ptr(glGetString(0x1f01)).to_string_lossy());
 let mut a=PackedRenderer::new().unwrap(); a.resize(W,H);
 let mut b=QuadRenderer::new().unwrap(); b.resize(W,H);
 let mut g=game::Game::new(0x832f4a21+generation);
 let top=[1./16.,0.,0.,0.,0.,0.,-1./32.,0.,0.,-1./16.,0.,0.,-1.,1.,0.,1.];
 let mut revision=0u64;
 for mode in 0..8{
  let mut rnd=0xc87293ea_u64+mode;
  for y in 0..24{for z in 0..32{for x in 0..32{
   rnd^=rnd<<13;rnd^=rnd>>7;rnd^=rnd<<17;
   let v=match mode {0=>g.world.get(x,y,z),1=>0,2=>1,3=>if(x+y+z)%2==0{(rnd%6+1)as u8}else{0},
    4=>if [0,15,16,31].contains(&x)||[0,15,16,31].contains(&z){(rnd%6+1)as u8}else{0},
    5=>if rnd&63==0{(rnd%6+1)as u8}else{0},6=>(rnd%7)as u8,_=>if y<12{6}else{0}};
   g.world.set(x,y,z,v);
  }}}
  revision+=1;
  for camera in 0..3{
   if camera==1{g.step(0.,0.,0.,0.8,-0.1,0);}
   let m=if camera==2{top}else{g.view_projection(W as f32/H as f32)};
   compare(&mut a,&mut b,&g.world,&m,&[revision;4]);total+=1;
  }
  for (x,z) in [(15,15),(16,16)]{g.world.set(x,12,z,(g.world.get(x,12,z)+1)%7);}
  revision+=1; compare(&mut a,&mut b,&g.world,&top,&[revision;4]);total+=1;
 }
 // Render fresh valid data, then deliberately fail validations; no dirty
 // upload should occur on any chunk when another chunk is malformed.
 revision+=1;
 let mut v:[Vec<quad_mesh::Quad>;4]=std::array::from_fn(|i|{let mut v=Vec::new();quad_mesh::build_chunk(&g.world,i,&mut v);v});
 let mut rev=[revision;4];
 b.draw(&v,&rev,&top).unwrap();let original=frame();
 let q0=v[0].clone();let q1=v[1].clone();
 v[0][0].data[3]=if q0[0].data[3]/6==5{6+q0[0].data[3]%6}else{30+q0[0].data[3]%6};
 v[1][0].data[4]=0;rev[0]+=1;rev[1]+=1;
 assert!(b.draw(&v,&rev,&top).is_err());assert_eq!(original,frame());
 v[1]=q1;v[0]=q0;
 b.draw(&v,&rev,&top).unwrap();assert_eq!(original,frame());
 let copy=v[0].clone();v[0].pop();
 assert!(b.draw(&v,&rev,&top).is_err());assert_eq!(original,frame());
 v[0]=copy;
 let mut bad=top;bad[0]=f32::NAN;assert!(b.draw(&v,&rev,&bad).is_err());
 v[0].clear();rev[0]+=1;b.draw(&v,&rev,&top).unwrap();assert_ne!(original,frame());
 b.destroy();b.destroy();a.destroy();assert!(b.draw(&v,&rev,&top).is_err());
 assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
 assert_ne!(eglDestroyContext(d,ctx),0);
 }
 assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
 println!("PASS {total} independent exact frames ({} RGBA pixels), malformed/partial upload, revision, zero upload, matrix and context-recreation cases",total*W*H);
 }
}
