// SPDX-License-Identifier: Apache-2.0
// Host-only EGL pbuffer correctness smoke; no physical GPU/FPS claim.
#[path="../native/render.rs"] mod render;
#[path="../native/render_packed.rs"] mod render_packed;
#[path="../native/mesh.rs"] mod mesh;
#[path="../native/world.rs"] mod world;
#[path="../native/game.rs"] mod game;
use std::{ffi::c_void,ptr};
use render::Renderer;
use world::{Vertex,World};
use render_packed::PackedRenderer;
type E=*mut c_void;
unsafe extern "C" {
    fn eglGetDisplay(native:E)->E;
    fn eglInitialize(display:E,major:*mut i32,minor:*mut i32)->u32;
    fn eglBindAPI(api:u32)->u32;
    fn eglChooseConfig(display:E,attrib:*const i32,configs:*mut E,config_size:i32,num:*mut i32)->u32;
    fn eglGetConfigAttrib(display:E,config:E,attribute:i32,value:*mut i32)->u32;
    fn eglCreatePbufferSurface(display:E,config:E,attrib:*const i32)->E;
    fn eglCreateContext(display:E,config:E,share:E,attrib:*const i32)->E;
    fn eglMakeCurrent(display:E,draw:E,read:E,context:E)->u32;
    fn eglDestroySurface(display:E,surface:E)->u32;
    fn eglDestroyContext(display:E,context:E)->u32;
    fn eglTerminate(display:E)->u32;
    fn glGetString(name:u32)->*const i8;
    fn glReadPixels(x:i32,y:i32,width:i32,height:i32,format:u32,kind:u32,pixels:*mut c_void);
    fn glGetError()->u32;
}
const W:i32=160;const H:i32=120;
const SKY:[u8;3]=[110,171,230];
fn frame()->Vec<u8>{
    let mut data=vec![0u8;(W*H*4)as usize];
    unsafe{glReadPixels(0,0,W,H,0x1908,0x1401,data.as_mut_ptr().cast())};
    assert_eq!(unsafe{glGetError()},0);data
}
fn is_sky(p:&[u8])->bool{p[..3].iter().zip(SKY).all(|(&a,b)|a.abs_diff(b)<=2)}
fn compare(label:&str,baseline:&mut Renderer,packed:&mut PackedRenderer,
           base_vertices:&[Vertex],chunks:&[Vec<mesh::PackedVertex>;4],rev:u64,revs:&[u64;4],matrix:&[f32;16]){
    baseline.draw(base_vertices,rev,matrix).unwrap();let a=frame();
    packed.draw(chunks,revs,matrix).unwrap();let b=frame();
    let mut exact=0;let(mut coverage,mut colors,mut max_error)=(0usize,0usize,0u8);
    for (idx,(x,y)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate(){
        if x==y{exact+=1}
        if is_sky(x)!=is_sky(y){coverage+=1}
        let error=x.iter().zip(y).map(|(&a,&b)|a.abs_diff(b)).max().unwrap();
        if error>2{
            colors+=1;
            let px=idx as i32%W;let py=idx as i32/W;
            let neighbor=|image:&[u8],target:&[u8]|{
                (-1..=1).any(|dy|(-1..=1).any(|dx|{
                    let nx=px+dx;let ny=py+dy;
                    if (dx==0&&dy==0)||nx<0||ny<0||nx>=W||ny>=H{return false}
                    let p=((ny*W+nx)*4)as usize;
                    image[p..p+4].iter().zip(target).all(|(&a,&b)|a.abs_diff(b)<=2)
                }))
            };
            println!("  boundary pixel ({px},{py}): baseline={x:?}, packed={y:?}");
            assert!(neighbor(&a,y)&&neighbor(&b,x),"non-boundary pixel color mismatch");
        }max_error=max_error.max(error);
    }
    println!("{label}: pixels_exact={exact}/{} coverage_difference={coverage} rgb_error_gt2={colors} max_channel_error={max_error}",W*H);
    assert!(coverage==0 && colors<=8, "unexpected raster difference in {label}");
}
fn rebuild(world:&World,base:&mut Vec<Vertex>,chunks:&mut [Vec<mesh::PackedVertex>;4],revs:&mut[u64;4],first:bool){
    world.mesh(base);
    for i in 0..4{
        let revision=world.chunk_revision(i).unwrap();
        if first || revision!=revs[i]{mesh::build_chunk(world,i,&mut chunks[i]);revs[i]=revision;}
    }
}
fn main(){
    unsafe{
        let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());
        let(mut a,mut b)=(0,0);assert_ne!(eglInitialize(d,&mut a,&mut b),0);
        assert_ne!(eglBindAPI(0x30a0),0);
        let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3025,24,0x3038];
        let mut config=ptr::null_mut();let mut count=0;
        assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut count),0);assert_eq!(count,1);
        let mut depth=0;assert_ne!(eglGetConfigAttrib(d,config,0x3025,&mut depth),0);assert!(depth>=24);
        let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
        let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());
        assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
        for (name,key) in [("GL_RENDERER",0x1f01),("GL_VERSION",0x1f02)] {
            let s=glGetString(key);assert!(!s.is_null());println!("{name}: {}",std::ffi::CStr::from_ptr(s).to_string_lossy());
        }
        let mut baseline=Renderer::new().unwrap();baseline.resize(W,H);
        let mut packed=PackedRenderer::new().unwrap();packed.resize(W,H);
        let mut game=game::Game::new(0x45a9_77c1);
        let mut base=Vec::new();let mut chunks=std::array::from_fn(|_|Vec::new());let mut revs=[0;4];
        rebuild(&game.world,&mut base,&mut chunks,&mut revs,true);
        let top=[1./16.,0.,0.,0.,0.,0.,-1./32.,0.,0.,-1./16.,0.,0.,-1.,1.,0.,1.];
        for (name,matrix) in [("first-person",game.view_projection(W as f32/H as f32)),("overhead",top)] {
            compare(name,&mut baseline,&mut packed,&base,&chunks,game.world.revision(),&revs,&matrix);
        }
        game.step(0.0,0.,0.,0.85,-0.2,0);
        compare("turned camera",&mut baseline,&mut packed,&base,&chunks,game.world.revision(),&revs,&game.view_projection(W as f32/H as f32));
        let initial=revs;
        assert!(game.world.set(9,9,10,3));rebuild(&game.world,&mut base,&mut chunks,&mut revs,false);
        assert_eq!(initial.iter().zip(revs).filter(|&(&a,b)|a!=b).count(),1);
        compare("interior edit",&mut baseline,&mut packed,&base,&chunks,game.world.revision(),&revs,&top);
        let before=revs;
        assert!(game.world.set(15,9,10,4));rebuild(&game.world,&mut base,&mut chunks,&mut revs,false);
        assert_eq!(before.iter().zip(revs).filter(|&(&a,b)|a!=b).count(),2);
        compare("chunk seam edit",&mut baseline,&mut packed,&base,&chunks,game.world.revision(),&revs,&top);
        // Same revision with altered content deliberately violates caller contract:
        // GPU must NOT consume new bytes until the corresponding revision advances.
        packed.draw(&chunks,&revs,&top).unwrap();let orig=frame();
        let original=chunks[0].clone();
        chunks[0].truncate(original.len()-6);
        assert!(packed.draw(&chunks,&revs,&top).is_err(),"same-revision count change rejected");
        chunks[0]=original.clone();
        for v in &mut chunks[0]{v.data[3]=if v.data[3]/6==4{18+v.data[3]%6}else{24+v.data[3]%6};}
        packed.draw(&chunks,&revs,&top).unwrap();assert_eq!(orig,frame(),"unchanged revision");
        revs[0]+=1;packed.draw(&chunks,&revs,&top).unwrap();assert_ne!(orig,frame(),"dirty chunk upload");
        chunks[0]=original;revs[0]+=1;packed.draw(&chunks,&revs,&top).unwrap();assert_eq!(orig,frame(),"restored chunk upload");
        chunks[0].clear();revs[0]+=1;packed.draw(&chunks,&revs,&top).unwrap();assert_ne!(orig,frame(),"zero-sized chunk removed");
        packed.destroy();packed.destroy();baseline.destroy();
        assert!(packed.draw(&chunks,&revs,&top).is_err());
        assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
        assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    }
    println!("PASS packed GLES3 pixel/coverage/dirty-chunk/revision/empty/destroy");
}
