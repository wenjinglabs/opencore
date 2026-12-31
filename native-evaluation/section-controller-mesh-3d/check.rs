// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
mod fixtures;mod reference;mod diagnostic;mod controller;mod adapter;
use owner::{Frame,Shape};
use mesh3::{Anchor,Palette,Path,MAX_SECTION_VERTICES};
use diagnostic::Diagnostic;
use flat_render::Renderer;
include!("egl_helpers.rs");
fn main(){unsafe{
    let r=fixtures::registry(false);let p=Palette::new(&r).unwrap();
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());
    let(mut major,mut minor)=(0,0);assert_ne!(eglInitialize(d,&mut major,&mut minor),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];
    let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
    let fb=Offscreen::new();let mut flat=Renderer::new().unwrap();flat.resize(W,H);let mut diag=Diagnostic::new(392,MAX_SECTION_VERTICES).unwrap();
    let mut rev=0u64;let mut baseline:Vec<Pixels>=Vec::new();let mut frames=0;let mut different=0;let mut clips=0;
    for (index,(cx,cz,cy)) in [(0,0,0),(-2,-3,-4),(1_874_999,-1_874_999,-64),(-1_874_999,1_874_999,62)].into_iter().enumerate(){
        let f=Frame::new(Shape::new(1,2).unwrap(),cx,cz,cy).unwrap();
        let a=Anchor::from_local_min(f).unwrap();let origin=[a.key().x*16,a.key().y*16,a.key().z*16];
        assert_eq!(origin,adapter::LocalFrame::from_frame(f).anchor());
        let o=fixtures::load(&r,f,|x,y,z|{
            let(x,y,z)=(x-origin[0],y-origin[1],z-origin[2]);
            if y==14{1}else if (x==10||x==22)&&z>=7&&z<=17&&y>=15&&y<=21{7}else if z==10&&y>=15&&y<=18&&x==4{8}else{0}
        });
        let mut walker=adapter::Walker::new(&o,[8.5,15.001,18.5]).unwrap();let (v,st)=reference::flat(&o,a.key());
        for i in 0..18{
            for tick in 0..12{
                walker.step(0.02,if i<6{0.0}else{0.6},if i<10{0.6}else{0.0},if i<12{0.007}else{-0.014},if i==12{0.01}else{0.},i==1&&tick==0);
            }
            let pose=walker.pose();if pose[1]>=16.{clips+=1}
            let m=walker.view_projection(W as f32/H as f32);
            rev+=1;
            let qa;let qb;let work;
            if i%2==0{
                fb.begin();flat.draw(&v,rev,&m).unwrap();qa=fb.snapshot();
                fb.begin();work=diag.draw(&o,&p,&a,&m,W,H,Path::Indexed).unwrap();qb=fb.snapshot();
            }else{
                fb.begin();work=diag.draw(&o,&p,&a,&m,W,H,Path::Scalar).unwrap();qb=fb.snapshot();
                fb.begin();flat.draw(&v,rev,&m).unwrap();qa=fb.snapshot();
            }
            assert_eq!(work.stats,st);assert_eq!(work.upload_bytes,v.len()*24);assert_eq!(qa.color,qb.color);assert_eq!(qa.depth,qb.depth);
            assert!(qb.depth.chunks_exact(4).any(|x|x!=[255;4]));
            if index==0{
                if i==0{
                    // Negative demonstration: a valid center anchor can render
                    // the wrong pose when paired with a min-based projection.
                    let wrong=Anchor::new(f).unwrap();
                    fb.begin();diag.draw(&o,&p,&wrong,&m,W,H,Path::Indexed).unwrap();let q=fb.snapshot();
                    assert!(q.color!=qb.color||q.depth!=qb.depth);different+=1;
                }
                baseline.push(qb);
            }else{
                assert_eq!(baseline[i].color,qb.color);assert_eq!(baseline[i].depth,qb.depth);
            }
            frames+=1;
        }
    }
    assert!(clips>0&&different==1);
    println!("PASS combined read-only actual signed 3D controller+GLES {frames} exact frames / {} RGBA+D24 pixels, {clips} poses above vertical seam; 4 signed translations identical; incorrect center anchor demonstrably different",frames*W*H);
    diag.destroy().unwrap();flat.destroy();fb.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
}}
