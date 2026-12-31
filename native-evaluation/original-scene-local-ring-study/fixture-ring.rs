// Synthetic actual full multi-Y study; same caller-owned EGL context and
// exact independent original/ring service scopes, no cross-token access.
use ring_presenter as rp;use ring_service::SceneService as RingService;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct FrameWork{
 sequence:u64,epoch:u64,revision:u64,mode:u8,sections:usize,draws:usize,hits:usize,rebuilds:usize,upload:usize
}
impl From<presenter::Receipt>for FrameWork{fn from(v:presenter::Receipt)->Self{Self{sequence:v.sequence,epoch:v.owner_epoch,revision:v.scene_revision,mode:match v.mode{presenter::RenderMode::Diagnostic=>0,presenter::RenderMode::FloatCache=>1},sections:v.sections,draws:v.draws,hits:v.hits,rebuilds:v.rebuilds,upload:v.upload_bytes}}}
impl From<rp::Receipt>for FrameWork{fn from(v:rp::Receipt)->Self{Self{sequence:v.sequence,epoch:v.owner_epoch,revision:v.scene_revision,mode:match v.mode{rp::RenderMode::Diagnostic=>0,rp::RenderMode::FloatCache=>1},sections:v.sections,draws:v.draws,hits:v.hits,rebuilds:v.rebuilds,upload:v.upload_bytes}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct RenderMem{attachment:usize,proof_scratch:usize,proof_inline:usize,cpu_named:usize,gpu_live:usize,gpu_peak:usize,cache_cpu_peak:usize,cache_gpu_peak:usize,diag_scratch_peak:usize,diag_gpu_peak:usize}
impl From<presenter::Memory>for RenderMem{fn from(x:presenter::Memory)->Self{Self{attachment:x.attachment_logical_bytes,proof_scratch:x.proof_scratch_peak,proof_inline:x.proof_inline_metadata,cpu_named:x.renderer_cpu_named,gpu_live:x.renderer_logical_gpu_live,gpu_peak:x.renderer_logical_gpu_peak,cache_cpu_peak:x.cache_cpu_peak,cache_gpu_peak:x.cache_gpu_peak,diag_scratch_peak:x.diagnostic_scratch_peak,diag_gpu_peak:x.diagnostic_gpu_peak}}}
impl From<rp::Memory>for RenderMem{fn from(x:rp::Memory)->Self{Self{attachment:x.attachment_logical_bytes,proof_scratch:x.proof_scratch_peak,proof_inline:x.proof_inline_metadata,cpu_named:x.renderer_cpu_named,gpu_live:x.renderer_logical_gpu_live,gpu_peak:x.renderer_logical_gpu_peak,cache_cpu_peak:x.cache_cpu_peak,cache_gpu_peak:x.cache_gpu_peak,diag_scratch_peak:x.diagnostic_scratch_peak,diag_gpu_peak:x.diagnostic_gpu_peak}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct SwapWork{source:FrameWork,seq:u64,color_bytes:usize}
fn ring_surface(s:Surface)->rp::Surface{rp::Surface{width:s.width,height:s.height}}
fn ring_center(s:Center)->ring_original::Center{ring_original::Center{x:s.x,layer:s.layer,z:s.z}}
fn ring_shift(d:Shift)->ring_original::Shift{ring_original::Shift{dx:d.dx,dy:d.dy,dz:d.dz}}
fn ring_budget(s:Surface,cache:usize)->rp::RenderBudget{let b=budget(s,cache);rp::RenderBudget{vertex_limit:b.vertex_limit,proof_scratch_bytes:b.proof_scratch_bytes,diagnostic_scratch_bytes:b.diagnostic_scratch_bytes,diagnostic_old_new_gpu_bytes:b.diagnostic_old_new_gpu_bytes,cache_cpu_bytes:b.cache_cpu_bytes,cache_gpu_bytes:b.cache_gpu_bytes,attachment_bytes:b.attachment_bytes}}
struct Base<'r,'c>{s:SceneService<'r>,ctx:&'c CopyContext,route:presenter::DefaultSurface}
struct Ring<'r,'c>{s:RingService<'r>,ctx:&'c rp::CopyContext,route:rp::DefaultSurface}
impl<'r,'c>Base<'r,'c>{fn new(r:&'r Registry,ctx:&'c CopyContext,sz:Surface,cache:usize,center:Center,feet:[f32;3])->Self{let mut s=SceneService::new_presentable(r,41,center,feet,PAYLOAD,sz,budget(sz,cache),ctx).unwrap();let route=s.acquire_default_surface(ctx,sz).unwrap();Self{s,ctx,route}}
 fn close(&mut self){self.route.retire(self.ctx,self.route.token()).unwrap();self.s.close().unwrap();}
}
impl<'r,'c>Ring<'r,'c>{fn new(r:&'r Registry,ctx:&'c rp::CopyContext,sz:Surface,cache:usize,center:Center,feet:[f32;3])->Self{let mut s=RingService::new_presentable(r,41,ring_center(center),feet,PAYLOAD,ring_surface(sz),ring_budget(sz,cache),ctx).unwrap();let route=s.acquire_default_surface(ctx,ring_surface(sz)).unwrap();Self{s,ctx,route}}
 fn close(&mut self){self.route.retire(self.ctx,self.route.token()).unwrap();self.s.close().unwrap();}
}
trait Engine{
 fn pose(&self)->[f32;6];fn global(&self)->[f64;3];fn matrix(&self,aspect:f32)->[f32;16];fn revision(&self)->u64;fn epoch(&self)->u64;
 fn owner_memory(&self)->owner::OwnerMemory;fn memory(&self)->RenderMem;
 fn step(&mut self,dt:f32,s:f32,f:f32);fn look(&mut self,x:f32,y:f32);fn jump(&mut self,dt:f32,s:f32,f:f32);
 fn ray(&self,o:[f32;3],d:[f32;3],reach:f32)->Option<([i32;3],Option<[i32;3]>)>;
 fn draw(&mut self)->FrameWork;fn swap(&mut self)->SwapWork;
 fn front_seq(&self)->Option<u64>;fn swaps(&self)->u64;fn complete(&self)->u64;
}
impl Engine for Base<'_,'_>{
 fn pose(&self)->[f32;6]{self.s.session().unwrap().pose()}fn global(&self)->[f64;3]{self.s.session().unwrap().global_position()}fn matrix(&self,aspect:f32)->[f32;16]{self.s.session().unwrap().window().view_projection(aspect)}
 fn revision(&self)->u64{self.s.session().unwrap().revision()}fn epoch(&self)->u64{self.s.session().unwrap().epoch()}
 fn owner_memory(&self)->owner::OwnerMemory{self.s.session().unwrap().owner_memory()}fn memory(&self)->RenderMem{self.s.memory().into()}
 fn step(&mut self,dt:f32,s:f32,f:f32){self.s.step(dt,s,f).unwrap()}fn look(&mut self,x:f32,y:f32){self.s.look(x,y).unwrap()}fn jump(&mut self,dt:f32,s:f32,f:f32){self.s.jump(dt,s,f).unwrap()}
 fn ray(&self,o:[f32;3],d:[f32;3],reach:f32)->Option<([i32;3],Option<[i32;3]>)>{self.s.session().unwrap().diagnostic_ray(o,d,reach)}
 fn draw(&mut self)->FrameWork{let r=self.s.draw().unwrap();assert_eq!(r.owner_id,self.s.session().unwrap().owner_id());assert_eq!(r.owner_epoch,self.epoch());assert_eq!(r.scene_revision,self.revision());r.into()}
 fn swap(&mut self)->SwapWork{let f=self.s.front_copy_token(self.ctx).unwrap();let t=self.route.token();let v=self.s.present_default(self.ctx,f,&mut self.route,t).unwrap();assert_eq!(v.source,f.receipt());assert!(self.s.default_status(self.ctx,&self.route,t).unwrap().current);SwapWork{source:v.source.into(),seq:v.swap_sequence,color_bytes:v.copy_color_read_write_bytes}}
 fn front_seq(&self)->Option<u64>{self.s.front().map(|f|f.receipt.sequence)}fn swaps(&self)->u64{self.route.counters().completed}fn complete(&self)->u64{self.s.counters().1.complete}
}
impl Engine for Ring<'_,'_>{
 fn pose(&self)->[f32;6]{self.s.session().unwrap().pose()}fn global(&self)->[f64;3]{self.s.session().unwrap().global_position()}fn matrix(&self,aspect:f32)->[f32;16]{self.s.session().unwrap().window().view_projection(aspect)}
 fn revision(&self)->u64{self.s.session().unwrap().revision()}fn epoch(&self)->u64{self.s.session().unwrap().epoch()}
 fn owner_memory(&self)->owner::OwnerMemory{self.s.session().unwrap().owner_memory()}fn memory(&self)->RenderMem{self.s.memory().into()}
 fn step(&mut self,dt:f32,s:f32,f:f32){self.s.step(dt,s,f).unwrap()}fn look(&mut self,x:f32,y:f32){self.s.look(x,y).unwrap()}fn jump(&mut self,dt:f32,s:f32,f:f32){self.s.jump(dt,s,f).unwrap()}
 fn ray(&self,o:[f32;3],d:[f32;3],reach:f32)->Option<([i32;3],Option<[i32;3]>)>{self.s.session().unwrap().diagnostic_ray(o,d,reach)}
 fn draw(&mut self)->FrameWork{let r=self.s.draw().unwrap();assert_eq!(r.owner_id,self.s.session().unwrap().owner_id());assert_eq!(r.owner_epoch,self.epoch());assert_eq!(r.scene_revision,self.revision());r.into()}
 fn swap(&mut self)->SwapWork{let f=self.s.front_copy_token(self.ctx).unwrap();let t=self.route.token();let v=self.s.present_default(self.ctx,f,&mut self.route,t).unwrap();assert_eq!(v.source,f.receipt());assert!(self.s.default_status(self.ctx,&self.route,t).unwrap().current);SwapWork{source:v.source.into(),seq:v.swap_sequence,color_bytes:v.copy_color_read_write_bytes}}
 fn front_seq(&self)->Option<u64>{self.s.front().map(|f|f.receipt.sequence)}fn swaps(&self)->u64{self.route.counters().completed}fn complete(&self)->u64{self.s.counters().1.complete}
}
fn same_pose(a:&impl Engine,b:&impl Engine,aspect:f32){assert_eq!(a.pose().map(f32::to_bits),b.pose().map(f32::to_bits));assert_eq!(a.global().map(f64::to_bits),b.global().map(f64::to_bits));assert_eq!(a.matrix(aspect).map(f32::to_bits),b.matrix(aspect).map(f32::to_bits));assert_eq!(a.revision(),b.revision());assert_eq!(a.epoch(),b.epoch());}
fn storage_sizes()->(usize,isize,isize){(std::mem::size_of::<owner::LocalRing>(),std::mem::size_of::<adapter::RingWindowSession<'static>>()as isize-std::mem::size_of::<adapter::WindowSession<'static>>()as isize,std::mem::size_of::<RingService<'static>>()as isize-std::mem::size_of::<SceneService<'static>>()as isize)}
#[cfg(service_fault)]fn equal_capture(a:&mut Base<'_,'_>,b:&mut Ring<'_,'_>,cap:&Capture)->u64{
 let x=cap.read(a.s.front_handles().unwrap());let y=cap.read(b.s.front_handles().unwrap());same(&x,&y);
 assert!(x.depth.chunks_exact(4).any(|d|d!=[255;4]));a.route.capture_color_for_test();b.route.capture_color_for_test();assert_eq!(a.swap(),b.swap());
 assert_eq!(a.route.take_preswap_color().unwrap(),x.color);assert_eq!(b.route.take_preswap_color().unwrap(),y.color);same(&x,&cap.read(a.s.front_handles().unwrap()));same(&y,&cap.read(b.s.front_handles().unwrap()));
 x.color.iter().chain(&x.depth).fold(0xcbf29ce484222325,|h,&v|(h^v as u64).wrapping_mul(0x100000001b3))
}
