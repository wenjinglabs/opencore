// SPDX-License-Identifier: Apache-2.0
//! One read-only typed section, rendered by the existing voxel GLES3 renderer.
//! No gameplay state, file I/O, adjacent-world inference, assets, or live edits.
use crate::{render::Renderer,world::Vertex};
use typed_core_safe::{TypedCore,MeshMode,Status};
use typed_core_safe::world::{SECTION_BYTES,SECTION_CELLS};
use typed_core_safe::mesh::Quad;
use std::{cell::RefCell,ffi::c_void};

pub const GL_CREATE:i32=100;
pub const INACTIVE:i32=101;
pub const CAMERA:i32=102;
pub const GL_DRAW:i32=103;
const MAX_VERTICES:usize=SECTION_CELLS*6*6;

// Original abstract colors, not Minecraft textures or game-render equivalence.
// Exact typed registry identities and log material roles only. No fallback.
fn color(q:Quad)->Result<[f32;3],i32>{
    let base=match (q.state(),q.role()){
        (3,0)=>[0.57f32,0.59,0.62],
        (4,0)=>[0.46,0.30,0.17],
        (5,0)=>[0.88,0.77,0.47],
        (6,0)=>[0.10,0.80,0.47],
        (9..=11,1)=>[0.45,0.26,0.12],
        (9..=11,2)=>[0.77,0.57,0.31],
        _=>return Err(Status::Unsupported.code()),
    };
    let shade=match q.face(){0=>0.8f32,1=>0.63,2=>1.0,3=>0.50,4=>0.87,5=>0.70,_=>return Err(Status::Internal.code())};
    Ok(base.map(|v|v*shade))
}

pub struct Geometry{pub vertices:Vec<Vertex>,pub known:usize,pub deferred:u32}
pub fn geometry(bytes:&[u8])->Result<Geometry,i32>{
    if bytes.len()!=SECTION_BYTES{return Err(Status::Length.code())}
    let mut core=TypedCore::new(1,1).map_err(|e|Status::from(e).code())?;
    core.import_mcsr(bytes).map_err(|e|Status::from(e).code())?;
    let origin=std::array::from_fn(|i|i32::from_le_bytes(bytes[8+i*4..12+i*4].try_into().unwrap()));
    // Keep UNIT mode for exact geometry/raster parity with the inspector.
    // Missing neighbors remain unknown: only known unit faces are drawn.
    let info=core.build_mesh(origin,MeshMode::Unit).map_err(|e|Status::from(e).code())?;
    let quads=core.mesh_quads().map_err(|e|Status::from(e).code())?;
    let count=quads.len().checked_mul(6).filter(|&n|n<=MAX_VERTICES).ok_or(Status::Internal.code())?;
    if info.quad_count!=quads.len()||info.deferred_count>6*16*16{return Err(Status::Internal.code())}
    let mut vertices=Vec::new();
    vertices.try_reserve_exact(count).map_err(|_|Status::Allocation.code())?;
    for &q in quads{
        let corners=q.corners();
        let c=color(q)?;
        if q.extents()!=[1,1]||corners.iter().flatten().any(|&v|v>16){return Err(Status::Internal.code())}
        for i in [0,1,2,0,2,3]{vertices.push(Vertex{position:corners[i].map(f32::from),color:c})}
    }
    // The transient typed world and its derived mesh are dropped here.
    Ok(Geometry{vertices,known:info.quad_count,deferred:info.deferred_count})
}
fn dot(a:[f32;3],b:[f32;3])->f32{a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn mul(a:&[f32;16],b:&[f32;16])->[f32;16]{
    std::array::from_fn(|i|{let row=i%4;let col=i/4;(0..4).map(|k|a[k*4+row]*b[col*4+k]).sum()})
}
/// Section-local orbit centered on [8,8,8]. Fit the narrow dimension on
/// portrait or landscape; no dependence on distant signed world origins.
pub fn matrix(width:i32,height:i32,yaw:f32,pitch:f32,zoom:f32)->Result<[f32;16],i32>{
    if width<=0||height<=0||![yaw,pitch,zoom].iter().all(|v|v.is_finite()){return Err(CAMERA)}
    let (sy,cy)=yaw.rem_euclid(std::f32::consts::TAU).sin_cos();
    let (sp,cp)=pitch.clamp(-1.35,1.35).sin_cos();
    let distance=42.0*zoom.clamp(0.75,2.0);
    let forward=[sy*cp,sp,cy*cp]; // camera outward from center
    let right=[cy,0.0,-sy];
    let up=[-sy*sp,cp,-cy*sp];
    let eye=forward.map(|v|8.0+distance*v);
    let view=[
        right[0],up[0],forward[0],0.0,
        right[1],up[1],forward[1],0.0,
        right[2],up[2],forward[2],0.0,
        -dot(right,eye),-dot(up,eye),-dot(forward,eye),1.0
    ];
    let aspect=(width as f32)/(height as f32);
    let fy=2.144_507*aspect.min(1.0); // cot(25 degrees)
    let (near,far)=(0.5f32,128.0f32);
    let projection=[fy/aspect,0.0,0.0,0.0,0.0,fy,0.0,0.0,0.0,0.0,(far+near)/(near-far),-1.0,0.0,0.0,2.0*far*near/(near-far),0.0];
    let result=mul(&projection,&view);
    if result.iter().all(|v|v.is_finite()){Ok(result)}else{Err(CAMERA)}
}

type Handle=*mut c_void;
unsafe extern "C" {fn eglGetCurrentContext()->Handle;fn eglGetCurrentDisplay()->Handle;}
fn context()->Option<(Handle,Handle)>{
    let (d,c)=unsafe{(eglGetCurrentDisplay(),eglGetCurrentContext())};
    if d.is_null()||c.is_null(){None}else{Some((d,c))}
}
pub struct Scene{renderer:Renderer,geometry:Geometry,context:(Handle,Handle),width:i32,height:i32}
impl Scene{
    pub fn new(bytes:&[u8])->Result<Self,i32>{
        let local=context().ok_or(GL_CREATE)?;
        let geometry=geometry(bytes)?;
        let renderer=Renderer::new().map_err(|_|GL_CREATE)?;
        Ok(Self{renderer,geometry,context:local,width:1,height:1})
    }
    pub fn resize(&mut self,w:i32,h:i32){
        if context()!=Some(self.context){return}
        self.width=w.clamp(0,8192);self.height=h.clamp(0,8192);
        self.renderer.resize(self.width,self.height)
    }
    pub fn draw(&mut self,yaw:f32,pitch:f32,zoom:f32)->Result<(),i32>{
        if context()!=Some(self.context){return Err(INACTIVE)}
        if self.width==0||self.height==0{return Ok(())}
        let m=matrix(self.width,self.height,yaw,pitch,zoom)?;
        self.renderer.draw(&self.geometry.vertices,1,&m).map_err(|_|GL_DRAW)
    }
    pub fn destroy(&mut self){
        if context()==Some(self.context){self.renderer.destroy()}
    }
}
// One optional scene per GL thread, not global game STATE. No GL in Drop.
// onSurfaceCreated denotes a context generation boundary; ALWAYS abandon
// old names before constructing anew, even if EGL recycles opaque handles.
thread_local!{static LOCAL:RefCell<Option<Scene>>=const{RefCell::new(None)};}
pub fn create(bytes:&[u8])->i32{
    LOCAL.with(|s|{
        let mut s=s.borrow_mut();*s=None;
        match Scene::new(bytes){Ok(scene)=>{*s=Some(scene);0},Err(code)=>code}
    })
}
pub fn resize(w:i32,h:i32){LOCAL.with(|s|{if let Some(scene)=s.borrow_mut().as_mut(){scene.resize(w,h)}})}
pub fn draw(yaw:f32,pitch:f32,zoom:f32)->i32{
    LOCAL.with(|s|match s.borrow_mut().as_mut(){Some(scene)=>scene.draw(yaw,pitch,zoom).err().unwrap_or(0),None=>INACTIVE})
}
pub fn release(){
    LOCAL.with(|s|{if let Some(mut scene)=s.borrow_mut().take(){scene.destroy()}})
}
// Private C ABI targets, linked only after integration approval. Null/length
// is invalidated without reading attacker-sized buffers or retaining pointers.
// All calls use stack-copy JNI input or three finite-checked float controls.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_typed_viewer_create(src:*const u8,len:usize)->i32{
    std::panic::catch_unwind(||{
        if len!=SECTION_BYTES||src.is_null(){LOCAL.with(|s|{*s.borrow_mut()=None});return if len!=SECTION_BYTES{Status::Length.code()}else{Status::InvalidArgument.code()}}
        create(unsafe{std::slice::from_raw_parts(src,len)})
    }).unwrap_or(Status::Internal.code())
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_typed_viewer_resize(w:i32,h:i32){let _=std::panic::catch_unwind(||resize(w,h));}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_typed_viewer_draw(yaw:f32,pitch:f32,zoom:f32)->i32{std::panic::catch_unwind(||draw(yaw,pitch,zoom)).unwrap_or(Status::Internal.code())}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_typed_viewer_release(){let _=std::panic::catch_unwind(release);}
