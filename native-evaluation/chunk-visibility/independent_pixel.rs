#[path="../voxel-opt/native/world.rs"]mod world;
#[path="../voxel-opt/native/game.rs"]mod game;
#[path="../voxel-opt/native/mesh.rs"]mod mesh;
#[path="../voxel-opt/native/render_packed.rs"]mod render_packed;
#[path="frustum.rs"]mod frustum;
#[path="render_visible.rs"]mod render_visible;
use std::{ffi::c_void,ptr};
use render_packed::PackedRenderer;
use render_visible::VisibleRenderer;
use world::World;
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
const W:i32=224;const H:i32=160;
fn frame()->Vec<u8>{let mut v=vec![0;(W*H*4)as usize];unsafe{glReadPixels(0,0,W,H,0x1908,0x1401,v.as_mut_ptr().cast())};assert_eq!(unsafe{glGetError()},0);v}
fn cmp(a:&mut PackedRenderer,b:&mut VisibleRenderer,chunks:&[Vec<mesh::PackedVertex>;4],rev:&[u64;4],m:&[f32;16])->(render_visible::Submission,Vec<u8>){
 a.draw(chunks,rev,m).unwrap();let x=frame();let s=b.draw(chunks,rev,m).unwrap();let y=frame();
 assert_eq!(x,y,"image mismatch at matrix {m:?}");
 (s,x)
}
fn chunks(w:&World)->[Vec<mesh::PackedVertex>;4]{std::array::from_fn(|i|{let mut v=Vec::new();mesh::build_chunk(w,i,&mut v);v})}
fn ortho(x:f32,z:f32,scale:f32)->[f32;16]{[scale,0.,0.,0.,0.,0.,-1./32.,0.,0.,-scale,0.,0.,-x*scale,z*scale,0.,1.]}
fn main(){unsafe{
 let d=eglGetDisplay(ptr::null_mut());let(mut x,mut y)=(0,0);assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
 let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3025,24,0x3038];let mut config=ptr::null_mut();let mut count=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut count),0);assert_eq!(count,1);
 let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
 let mut frames=0;let mut skipped=0;
 for generation in 0..2 {
 let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
 println!("GL {}",std::ffi::CStr::from_ptr(glGetString(0x1f01)).to_string_lossy());
 let mut a=PackedRenderer::new().unwrap();a.resize(W,H);let mut b=VisibleRenderer::new().unwrap();b.resize(W,H);
 let mut g=game::Game::new(0x87231+generation);let mut rev=0u64;
 for scene in 0..6{
   let mut rng=0x4519273_u64+scene;
   for y in 0..24{for z in 0..32{for x in 0..32{
     rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
     let v=match scene{0=>g.world.get(x,y,z),1=>6,2=>if(x+y+z)%2==0{(rng%6+1)as u8}else{0},3=>if rng&3==0{(rng%6+1)as u8}else{0},4=>(rng%7)as u8,_=>0};
     g.world.set(x,y,z,v);
   }}}
   let c=chunks(&g.world);rev+=1;
   let mut matrices=vec![ortho(16.,16.,1./16.),ortho(-10.,-10.,0.25),ortho(32.,32.,0.25),ortho(8.,8.,0.25),
      ortho(24.,24.,0.25),ortho(8.,24.,0.25),ortho(24.,8.,0.25),ortho(16.,16.,0.25),ortho(16.,0.,1.),[0.;16]];
   for _ in 0..10{g.step(0.,0.,0.,0.55,0.03,0);matrices.push(g.view_projection(W as f32/H as f32));}
   for m in &matrices{
      let (s,_)=cmp(&mut a,&mut b,&c,&[rev;4],m);
      let full=c.iter().map(|v|usize::from(!v.is_empty())).sum::<usize>();
      assert!(s.draws<=full);skipped+=full-s.draws;frames+=1;
   }
   // Alter currently culled chunk, keep upload path active, later reveal it.
   let before=rev;let m=ortho(24.,24.,0.25);
   g.world.set(4,14,4,(g.world.get(4,14,4)+1)%7);
   let new=chunks(&g.world);rev+=1;
   let (s,_)=cmp(&mut a,&mut b,&new,&[rev,before,before,before],&m);assert!(s.visible_mask&1==0);frames+=1;
   cmp(&mut a,&mut b,&new,&[rev,before,before,before],&ortho(4.,4.,0.25));frames+=1;
 }
 // Geometry from chunk3 relabeled as chunk0 must *not* be lost by cull;
 // no default fallback on invalid global vertices.
 let mut w=World::new(1);for y in 0..24{for z in 0..32{for x in 0..32{w.set(x,y,z,0);}}}
 w.set(24,8,24,3);let mut c=chunks(&w);assert!(c[0].is_empty()&&!c[3].is_empty());
 c[0]=std::mem::take(&mut c[3]);rev+=1;
 let m=ortho(24.,24.,0.25);assert_eq!(frustum::chunk_mask(&m)&1,0);
 let (s,original)=cmp(&mut a,&mut b,&c,&[rev;4],&m);assert_eq!(s.drawn_mask,1);assert_eq!(s.visible_mask&1,1);frames+=1;
 assert!(original.chunks_exact(4).any(|p|p[..3]!=[110,171,230]));
 let bad=c[0][0];c[0][0].data[0]=255;assert!(b.draw(&c,&[rev+1;4],&m).is_err());assert_eq!(original,frame());c[0][0]=bad;
 // Same revision/content preserved; changed count rejected.
 c[0].pop();assert!(b.draw(&c,&[rev;4],&m).is_err());assert_eq!(original,frame());
 a.destroy();b.destroy();b.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);assert_ne!(eglDestroyContext(d,ctx),0);
 }
 assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
 println!("PASS {frames} exact RGBA frames ({} pixels), {skipped} known submissions skipped, offscreen dirty/reveal/relabeled trust/validation/recreate",frames*W as usize*H as usize);
}}
