// SPDX-License-Identifier: Apache-2.0
// Equal original scene and actual renderer work, direct proof only changes
// output route. Baseline uses D24 comparison admission.
use presenter::{DirectScene,DirectError,DirectReceipt,Receipt,RenderMode,DefaultSurface,SwapError,SwapReceipt,read_test_depth};
const D24:Want=Want{depth:24,..RGBA8};
fn original_create<'r>(r:&'r Registry,ctx:&CopyContext,surface:Surface,cache:usize,center:Center,feet:[f32;3])->SceneService<'r>{
 SceneService::new_presentable(r,41,center,feet,PAYLOAD,surface,budget(surface,cache),ctx).unwrap()
}
fn direct_create<'r>(r:&'r Registry,ctx:&CopyContext,surface:Surface,cache:usize,center:Center,feet:[f32;3])->Result<DirectScene<'r>,DirectError>{
 DirectScene::new(r,41,center,feet,PAYLOAD,surface,budget(surface,cache),ctx)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct FrameWork{sequence:u64,epoch:u64,revision:u64,mode:u8,sections:usize,draws:usize,hits:usize,rebuilds:usize,upload:usize}
fn mode(m:RenderMode)->u8{if m==RenderMode::Diagnostic{0}else{1}}
impl From<Receipt>for FrameWork{fn from(v:Receipt)->Self{Self{sequence:v.sequence,epoch:v.owner_epoch,revision:v.scene_revision,mode:mode(v.mode),sections:v.sections,draws:v.draws,hits:v.hits,rebuilds:v.rebuilds,upload:v.upload_bytes}}}
impl From<DirectReceipt>for FrameWork{fn from(v:DirectReceipt)->Self{Self{sequence:v.sequence,epoch:v.owner_epoch,revision:v.scene_revision,mode:mode(v.mode),sections:v.sections,draws:v.draws,hits:v.hits,rebuilds:v.rebuilds,upload:v.upload_bytes}}}
trait Engine{
 fn step(&mut self,dt:f32,s:f32,f:f32);fn look(&mut self,x:f32,y:f32);fn jump(&mut self,dt:f32,s:f32,f:f32);
 fn pose(&self)->[f32;6];fn global(&self)->[f64;3];fn matrix(&self,aspect:f32)->[f32;16];fn revision(&self)->u64;fn epoch(&self)->u64;fn frame(&self)->owner::Frame;
 fn ray(&self,o:[f32;3],d:[f32;3],reach:f32)->Option<([i32;3],Option<[i32;3]>)>;
}
macro_rules! engine{($ty:ident)=>{
 impl Engine for $ty<'_>{
 fn pose(&self)->[f32;6]{self.session().unwrap().pose()}fn global(&self)->[f64;3]{self.session().unwrap().global_position()}fn matrix(&self,aspect:f32)->[f32;16]{self.session().unwrap().window().view_projection(aspect)}
 fn revision(&self)->u64{self.session().unwrap().revision()}fn epoch(&self)->u64{self.session().unwrap().epoch()}fn frame(&self)->owner::Frame{self.session().unwrap().frame()}
 fn step(&mut self,dt:f32,s:f32,f:f32){self.step(dt,s,f).unwrap()}fn look(&mut self,x:f32,y:f32){self.look(x,y).unwrap()}fn jump(&mut self,dt:f32,s:f32,f:f32){self.jump(dt,s,f).unwrap()}
 fn ray(&self,o:[f32;3],d:[f32;3],reach:f32)->Option<([i32;3],Option<[i32;3]>)>{self.session().unwrap().diagnostic_ray(o,d,reach)}
 }
}}
engine!(SceneService);engine!(DirectScene);
fn same_pose(a:&impl Engine,b:&impl Engine,aspect:f32){
 assert_eq!(a.pose().map(f32::to_bits),b.pose().map(f32::to_bits));assert_eq!(a.global().map(f64::to_bits),b.global().map(f64::to_bits));assert_eq!(a.matrix(aspect).map(f32::to_bits),b.matrix(aspect).map(f32::to_bits));assert_eq!(a.revision(),b.revision());assert_eq!(a.epoch(),b.epoch());assert_eq!(a.frame(),b.frame());
}
fn base_swap(s:&mut SceneService<'_>,ctx:&CopyContext,route:&mut DefaultSurface)->SwapReceipt{
 let f=s.front_copy_token(ctx).unwrap();let t=route.token();let q=s.present_default(ctx,f,route,t).unwrap();assert_eq!(q.source,f.receipt());assert!(s.default_status(ctx,route,t).unwrap().current);q
}
fn route_pair(a:&mut SceneService<'_>,b:&mut DirectScene<'_>,ctx:&CopyContext,bc:&CopyContext,route:&mut DefaultSurface,cap:&Capture)->u64{
 let s=cap.s;same_pose(a,b,s.width as f32/s.height as f32);
 let r=a.draw().unwrap();let n=a.front_handles().unwrap();
 let depth=read_test_depth(s,n.0).unwrap();let color=cap.read(n).color;assert!(depth.iter().any(|&v|v!=u32::MAX));assert!(depth.iter().any(|&v|v==u32::MAX));
 route.capture_color_for_test();let q=base_swap(a,ctx,route);assert_eq!(q.source,r);assert_eq!(route.take_preswap_color().unwrap(),color);
 b.capture_for_test();let t=b.request().unwrap();let d=b.draw_swap(bc,t).unwrap();let pixels=b.take_pixels().unwrap();
 assert_eq!(FrameWork::from(r),FrameWork::from(d));assert_eq!(d.owner_id,b.session().unwrap().owner_id());assert_eq!(r.owner_id,a.session().unwrap().owner_id());assert_ne!(r.owner_id,d.owner_id);assert_eq!(q.swap_sequence,d.sequence);
 // Only route-control work parity here; separate strict pre-swap verifier gates actual image/depth identity.
 let cmp=presenter::TestPixels{color:color.clone(),depth:depth.clone()}.compare(&pixels);eprintln!("ROUTE_ONLY,{}, {}, {},{}",s.width,s.height,cmp.color_mismatches,cmp.depth_mismatches);
 assert_eq!(a.counters().1,b.renderer_counters());let am=a.memory();let dm=b.memory();assert_eq!(am.attachment_logical_bytes,(s.width*s.height*16)as usize);assert_eq!(dm.attachment_logical_bytes,0);assert_eq!(MemoryWork::from(am),MemoryWork::from(dm));assert_eq!(a.session().unwrap().owner_memory(),b.session().unwrap().owner_memory());assert_eq!(b.default_logical_bytes(),(s.width*s.height*8)as usize);assert!(b.private_targets_absent());
 let mut h=0xcbf29ce484222325u64;for v in color {h=(h^v as u64).wrapping_mul(0x100000001b3)}for v in depth{h=(h^v as u64).wrapping_mul(0x100000001b3)}h
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct MemoryWork{proof_scratch:usize,proof_inline:usize,renderer_cpu:usize,gpu_live:usize,gpu_peak:usize,mode:Option<RenderMode>,cache_cpu_peak:usize,cache_gpu_peak:usize,diag_scratch_peak:usize,diag_gpu_peak:usize}
impl From<presenter::Memory>for MemoryWork{fn from(m:presenter::Memory)->Self{Self{proof_scratch:m.proof_scratch_peak,proof_inline:m.proof_inline_metadata,renderer_cpu:m.renderer_cpu_named,gpu_live:m.renderer_logical_gpu_live,gpu_peak:m.renderer_logical_gpu_peak,mode:m.mode,cache_cpu_peak:m.cache_cpu_peak,cache_gpu_peak:m.cache_gpu_peak,diag_scratch_peak:m.diagnostic_scratch_peak,diag_gpu_peak:m.diagnostic_gpu_peak}}}
