// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
mod fixtures;mod reference;mod diagnostic;
use owner::{Frame,Shape,Key};
use mesh3::{Anchor,Palette,Path,MAX_SECTION_VERTICES};
use diagnostic::Diagnostic;
use flat_render::Renderer;
include!("egl_helpers.rs");
fn dot(a:[f32;3],b:[f32;3])->f32{a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn sub(a:[f32;3],b:[f32;3])->[f32;3]{std::array::from_fn(|i|a[i]-b[i])}
fn cross(a:[f32;3],b:[f32;3])->[f32;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn norm(v:[f32;3])->[f32;3]{let d=dot(v,v).sqrt();v.map(|x|x/d)}
fn matrix(rows:[[f32;3];3],center:[f32;3],sc:[f32;3])->[f32;16]{
 let r: [[f32;3];3]=std::array::from_fn(|i|rows[i].map(|x|x*sc[i]));
 [r[0][0],r[1][0],r[2][0],0.,r[0][1],r[1][1],r[2][1],0.,r[0][2],r[1][2],r[2][2],0.,-dot(r[0],center),-dot(r[1],center),-dot(r[2],center),1.]
}
fn cameras(rad:u8,h:u8)->[[f32;16];5]{
 let c=[8.,8.*h as f32,8.];let s=0.9/(16.*rad as f32+8.);let y=0.9/(8.*h as f32);
 let top=matrix([[1.,0.,0.],[0.,0.,-1.],[0.,-1.,0.]],c,[s,s,y]);
 let bottom=matrix([[1.,0.,0.],[0.,0.,1.],[0.,1.,0.]],c,[s,s,y]);
 let front=matrix([[1.,0.,0.],[0.,1.,0.],[0.,0.,-1.]],c,[s,y,s]);
 let side=matrix([[0.,0.,-1.],[0.,1.,0.],[-1.,0.,0.]],c,[s,y,s]);
 let f=norm([-1.,-0.7,-1.]);let r=norm(cross(f,[0.,1.,0.]));let up=cross(r,f);
 let span=(16.*rad as f32+8.).max(8.*h as f32);let eye=[c[0]-f[0]*span*3.6,c[1]-f[1]*span*3.6,c[2]-f[2]*span*3.6];
 let z=f.map(|v|-v);let view=[r[0],up[0],z[0],0.,r[1],up[1],z[1],0.,r[2],up[2],z[2],0.,-dot(r,eye),-dot(up,eye),-dot(z,eye),1.];
 let near=0.1;let far=1024.;let q=1.7320508;let proj=[q/(W as f32/H as f32),0.,0.,0.,0.,q,0.,0.,0.,0.,(far+near)/(near-far),-1.,0.,0.,2.*far*near/(near-far),0.];
 let perspective=std::array::from_fn(|i|{let col=i/4;let row=i%4;(0..4).map(|k|proj[k*4+row]*view[col*4+k]).sum()});
 [top,bottom,front,side,perspective]
}
fn compare(fb:&Offscreen,flat:&mut Renderer,d:&mut Diagnostic,o:&owner::PayloadOwner<'_>,p:&Palette,a:&Anchor,m:&[f32;16],rev:&mut u64,path:Path)->Pixels{
 let(v,st)=reference::flat(o,a.key());*rev+=1;
 let pa;let pb;let work;
 if *rev%2==0{
  fb.begin();flat.draw(&v,*rev,m).unwrap();pa=fb.snapshot();
  fb.begin();work=d.draw(o,p,a,m,W,H,path).unwrap();pb=fb.snapshot();
 }else{
  fb.begin();work=d.draw(o,p,a,m,W,H,path).unwrap();pb=fb.snapshot();
  fb.begin();flat.draw(&v,*rev,m).unwrap();pa=fb.snapshot();
 }
 assert_eq!(work.stats,st);assert_eq!(work.upload_bytes,v.len()*24);assert_eq!(work.sections,o.frame().keys().count());
 assert_eq!(pa.color,pb.color);assert_eq!(pa.depth,pb.depth);pb
}
fn main(){unsafe{
 let r=fixtures::registry(false);let p=Palette::new(&r).unwrap();
 let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);
 assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
 let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];
 let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
 let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
 let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
 let gl=glGetString(0x1f01);assert!(!gl.is_null());println!("GL_RENDERER,{}",std::ffi::CStr::from_ptr(gl.cast()).to_string_lossy());
 let fb=Offscreen::new();let mut flat=Renderer::new().unwrap();flat.resize(W,H);
 let mut diag=Diagnostic::new(392,MAX_SECTION_VERTICES).unwrap();let mut rev=0;let mut frames=0;let mut nonempty=0;
 for(rad,h,cx,cy,cz,case)in [(1,3,-1,-1,-1,"vertical"),(0,8,-1_875_000,-64,1_875_000,"vertical"),(1,2,1_874_999,62,-1_874_999,"sparse"),(0,2,0,-1,0,"checker"),(0,3,0,0,0,"solid"),(0,2,0,0,0,"unsupported"),(0,2,0,-1,0,"empty")]{
  let f=Frame::new(Shape::new(rad,h).unwrap(),cx,cz,cy).unwrap();let o=fixtures::load(&r,f,|x,y,z|fixtures::shape(case,41,x,y,z));let a=Anchor::new(f).unwrap();
  for(i,m)in cameras(rad,h).iter().enumerate(){
   let path=[Path::Scalar,Path::Indexed,Path::Classes][i%3];
   let px=compare(&fb,&mut flat,&mut diag,&o,&p,&a,m,&mut rev,path);
   if px.depth.chunks_exact(4).any(|v|v!=[255;4]){nonempty+=1;}
   frames+=1;
  }
 }
 assert!(nonempty>=15);
 // Controlled two-layer vertical seam: lower gray rock exposed against
 // known upper air; insert amber directly above -> exact seam faces
 // suppressed, distinct visible top RGB. Actual checked owner edit.
 let f=Frame::new(Shape::new(0,2).unwrap(),-1_875_000,1_875_000,-1).unwrap();
 let shape=|x:i32,y:i32,z:i32|if x==(-1_875_000*16+8)&&z==(1_875_000*16+8)&&y==-1{3}else{0};
 let mut o=fixtures::load(&r,f,shape);let a=Anchor::new(f).unwrap();let m=cameras(0,2)[0];
 let lower=Key{x:-1_875_000,y:-1,z:1_875_000};let upper=Key{y:0,..lower};
 let old=mesh3::signature(&o,&p,lower).unwrap();let mut scratch=Vec::new();
 let st=mesh3::build(&o,&p,&old,&mut scratch,MAX_SECTION_VERTICES,Path::Indexed).unwrap();assert_eq!(st.known_faces,6);
 let before=compare(&fb,&mut flat,&mut diag,&o,&p,&a,&m,&mut rev,Path::Indexed);frames+=1;
 let idx=8+16*8;let e=o.entry(upper).unwrap();let raw=o.view(upper).unwrap().cells[idx];
 let bound=o.bound_line(crate::materials::ORIGINAL[7]).unwrap();let changed=o.edit(e,idx,raw,bound).unwrap();
 assert!(mesh3::build(&o,&p,&old,&mut scratch,MAX_SECTION_VERTICES,Path::Classes).is_err());
 let now=mesh3::signature(&o,&p,lower).unwrap();let st=mesh3::build(&o,&p,&now,&mut scratch,MAX_SECTION_VERTICES,Path::Classes).unwrap();assert_eq!(st.known_faces,5);
 let after=compare(&fb,&mut flat,&mut diag,&o,&p,&a,&m,&mut rev,Path::Classes);frames+=1;
 assert_ne!(before.color,after.color,"actual vertical amber visible");
 let amber=after.color.chunks_exact(4).filter(|v|(i32::from(v[0])-230).abs()<=2&&(i32::from(v[1])-141).abs()<=2&&(i32::from(v[2])-47).abs()<=2).count();assert!(amber>0);
 let b=o.snapshot(changed).unwrap();o.acknowledge_saved(changed,b.bytes()).unwrap();let old=mesh3::signature(&o,&p,upper).unwrap();
 let f2=Frame::new(Shape::new(0,2).unwrap(),lower.x,lower.z,0).unwrap();let t=o.begin(f2).unwrap();let incoming=o.incoming(t).unwrap().to_vec();assert_eq!(incoming.len(),1);
 for k in incoming{let v=fixtures::section(&r,k,shape);o.stage(t,k,v.bytes()).unwrap();}
 assert_eq!(mesh3::signature(&o,&p,upper).unwrap(),old);
 compare(&fb,&mut flat,&mut diag,&o,&p,&a,&m,&mut rev,Path::Scalar);frames+=1;
 o.commit(t).unwrap();assert!(diag.draw(&o,&p,&a,&m,W,H,Path::Indexed).is_err());
 let a2=Anchor::new(f2).unwrap();let now=mesh3::signature(&o,&p,upper).unwrap();
 assert_eq!(now.center,old.center);assert_ne!(now.neighbors,old.neighbors);
 let st=mesh3::build(&o,&p,&now,&mut scratch,MAX_SECTION_VERTICES,Path::Indexed).unwrap();assert_eq!((st.known_faces,st.deferred_faces),(5,1));
 for m in cameras(0,2){compare(&fb,&mut flat,&mut diag,&o,&p,&a2,&m,&mut rev,Path::Indexed);frames+=1;}
 let mut tiny=Diagnostic::new(392,6).unwrap();fb.begin();assert!(tiny.draw(&o,&p,&a2,&m,W,H,Path::Scalar).is_err());tiny.destroy().unwrap();
 let mut one=Diagnostic::new(1,MAX_SECTION_VERTICES).unwrap();assert!(one.draw(&o,&p,&a2,&m,W,H,Path::Classes).is_err());one.destroy().unwrap();
 let foreign=fixtures::registry(true);let fp=Palette::new(&foreign).unwrap();assert!(diag.draw(&o,&fp,&a2,&m,W,H,Path::Indexed).is_err());
 let other=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!other.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,other),0);
 assert!(diag.draw(&o,&p,&a2,&m,W,H,Path::Indexed).is_err());assert!(diag.destroy().is_err());
 assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);assert_ne!(eglDestroyContext(d,other),0);
 compare(&fb,&mut flat,&mut diag,&o,&p,&a2,&m,&mut rev,Path::Indexed);frames+=1;
 println!("PASS original 3D diagnostic GLES {frames} frames / {} exact RGBA8 and quantized D24 pixels, nonempty random scenes {nonempty}, controlled vertical amber pixels {amber}, scratch/logical VBO {:?}; pending/vertical rebase, bounds, foreign/context",frames*W*H,diag.memory());
 diag.destroy().unwrap();flat.destroy();fb.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
}}
