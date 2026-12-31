// SPDX-License-Identifier: Apache-2.0
//! Chunk-local compact mesh renderer; same finite original world and save format.
mod world;
mod game;
mod mesh;
mod render_packed;
mod render;
mod typed_inspector;
mod native_mod_inspector;
#[allow(dead_code)]#[path="../../native-world-slots/slots.rs"] mod slots;
#[allow(dead_code)]#[path="../../native-world-slots/store.rs"] mod store;
#[allow(dead_code)]#[path="../../native-world-slots/android_store.rs"] mod android_store;
#[allow(dead_code)]mod typed_runtime;
pub(crate) use slots::manifest;
#[allow(dead_code)]#[path="../../native-mod-crafting/crafting.rs"]mod crafting;
#[allow(dead_code)]#[path="../../native-inventory-world-pair/pair.rs"]mod pair;
#[allow(dead_code)]#[path="../../native-inventory-world-pair/pair_store.rs"]mod pair_store;
#[allow(dead_code)]#[path="../../native-finite-game/finite.rs"]mod finite;
mod finite_runtime;
#[path="../../typed-section-preview/preview.rs"] mod typed_preview;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::cell::{Cell,RefCell};
use std::sync::{Mutex, OnceLock};
use world::{World,Vertex};
use render::Renderer;
use mesh::{PackedVertex, CHUNK_COUNT};
use game::Game;
use render_packed::PackedRenderer;
const SAVE_LIMIT: usize = 64 * 1024;
const SEED: u32 = 0x45a9_77c1;

struct State {
    game: Game,
    // Lazily allocated only for an explicitly activated typed slot. Legacy
    // world stays resident unchanged; no duplicate legacy world or typed cache.
    typed:Option<Box<typed_runtime::Active>>,
    finite:Option<Box<finite_runtime::Active>>,
    typed_selection:[u8;3],
    legacy_packed_before_typed:bool,
    game_generation:u64,
    packed_enabled: bool,
    baseline: Vec<Vertex>,
    baseline_revision: Option<u64>,
    baseline_upload: u64,
    width:i32,height:i32,
    chunks: [Vec<PackedVertex>; CHUNK_COUNT],
    mesh_revisions: [Option<u64>; CHUNK_COUNT],
    upload_revisions: [u64; CHUNK_COUNT],
    aspect: f32,
    rebuild_count: u64,
    last_rebuilt: usize,
}
impl State {
    fn new() -> Self {
        Self { game: Game::new(SEED), typed:None,finite:None,typed_selection:[1;3],legacy_packed_before_typed:false,game_generation:0,packed_enabled:false, baseline:Vec::new(), baseline_revision:None, baseline_upload:0, width:1,height:1, chunks: std::array::from_fn(|_| Vec::new()),
            mesh_revisions: [None; CHUNK_COUNT], upload_revisions: [0; CHUNK_COUNT],
            aspect: 1.0, rebuild_count: 0, last_rebuilt: 0 }
    }
    // One globally current game GL generation under the existing state
    // mutex. Old still-live TLS contexts cannot edit the new active slot.
    #[inline]fn owns_game_generation(&self)->bool{
        let token=GAME_GENERATION.try_with(Cell::get).unwrap_or(0);
        token!=0&&token==self.game_generation
    }
    fn stale_game_caller(&self)->bool{
        GAME_THREAD_SEEN.try_with(Cell::get).unwrap_or(true)&&!self.owns_game_generation()
    }
    fn rebuild_dirty(&mut self) {
        self.last_rebuilt = 0;
        for i in 0..CHUNK_COUNT {
            let revision = self.game.world.chunk_revision(i);
            if self.mesh_revisions[i] != revision {
                mesh::build_chunk(&self.game.world, i, &mut self.chunks[i]);
                self.mesh_revisions[i] = revision;
                self.upload_revisions[i] = self.upload_revisions[i].wrapping_add(1);
                self.rebuild_count = self.rebuild_count.saturating_add(1);
                self.last_rebuilt += 1;
            }
        }
    }
    fn frame(&mut self, dt: f32, strafe: f32, forward: f32, look_x: f32, look_y: f32, actions: u32) -> i32 {
        if !self.owns_game_generation(){return 1;}
        if self.finite.is_some(){if !game_gl_thread(){return 1;}return self.finite_frame(dt,strafe,forward,look_x,look_y,actions);}
        if self.typed.is_some(){return self.typed_frame(dt,strafe,forward,look_x,look_y,actions);}
        RENDERER.with(|cell| {
            let mut renderer = cell.borrow_mut();
            let Some(renderer) = renderer.as_mut() else { return 1 };
            let clean = |v: f32| if v.is_finite() { v } else { 0.0 };
            self.game.step(clean(dt).clamp(0.0, 0.1), clean(strafe).clamp(-1.0, 1.0),
                clean(forward).clamp(-1.0, 1.0), clean(look_x).clamp(-3.142,3.142),
                clean(look_y).clamp(-3.142,3.142), actions & 7);
            let matrix = self.game.view_projection(self.aspect);
            if !matrix.iter().all(|n| n.is_finite()) { return 2; }
            let r=match renderer {
                ActiveRenderer::Packed(r)=>{
                    self.rebuild_dirty();
                    r.draw(&self.chunks, &self.upload_revisions, &matrix)
                }
                ActiveRenderer::Baseline(r)=>{
                    let rev=self.game.world.revision();
                    if self.baseline_revision!=Some(rev) {
                        self.game.world.mesh(&mut self.baseline);
                        self.baseline_revision=Some(rev);
                        self.baseline_upload=self.baseline_upload.wrapping_add(1);
                    }
                    r.draw(&self.baseline,self.baseline_upload,&matrix)
                }
            };
            if r.is_ok(){0}else{3}
        })
    }
    fn typed_frame(&mut self,dt:f32,strafe:f32,forward:f32,look_x:f32,look_y:f32,actions:u32)->i32{
        RENDERER.with(|cell|{
            let mut slot=cell.borrow_mut();
            let Some(ActiveRenderer::Baseline(renderer))=slot.as_mut()else{return 1;};
            let Some(active)=self.typed.as_mut()else{return 1;};
            let clean=|v:f32|if v.is_finite(){v}else{0.};
            if active.game.step_shared(clean(dt).clamp(0.,0.1),clean(strafe).clamp(-1.,1.),clean(forward).clamp(-1.,1.),clean(look_x).clamp(-3.142,3.142),clean(look_y).clamp(-3.142,3.142),actions&7).is_err(){return 9;}
            let m=active.game.view_projection(self.aspect);
            if !m.iter().all(|x|x.is_finite()){return 2;}
            let revision=active.game.world.revision();
            if self.baseline_revision!=Some(revision){
                if active.mesh(&mut self.baseline).is_err(){self.baseline_revision=None;return 3;}
                self.baseline_revision=Some(revision);self.baseline_upload=self.baseline_upload.wrapping_add(1);
            }
            if renderer.draw(&self.baseline,self.baseline_upload,&m).is_ok(){0}else{3}
        })
    }
    fn finite_frame(&mut self,dt:f32,strafe:f32,forward:f32,look_x:f32,look_y:f32,actions:u32)->i32{
        RENDERER.with(|cell|{
            let mut slot=cell.borrow_mut();
            let Some(ActiveRenderer::Baseline(renderer))=slot.as_mut()else{return 1;};
            let Some(active)=self.finite.as_mut()else{return 1;};
            let clean=|v:f32|if v.is_finite(){v}else{0.};
            if active.step(clean(dt).clamp(0.,0.1),clean(strafe).clamp(-1.,1.),clean(forward).clamp(-1.,1.),clean(look_x).clamp(-3.142,3.142),clean(look_y).clamp(-3.142,3.142),actions&7).is_err(){return 9;}
            let m=active.view_projection(self.aspect);
            if !m.iter().all(|x|x.is_finite()){return 2;}
            let revision=active.revision();
            if self.baseline_revision!=Some(revision){
                if active.mesh(&mut self.baseline).is_err(){self.baseline_revision=None;return 3;}
                self.baseline_revision=Some(revision);self.baseline_upload=self.baseline_upload.wrapping_add(1);
            }
            if renderer.draw(&self.baseline,self.baseline_upload,&m).is_ok(){0}else{3}
        })
    }
    fn active_slot(&self)->u8{if self.finite.is_some(){finite_runtime::SLOT as u8}else{self.typed.as_ref().map_or(0,|a|a.slot())}}
    fn invalidate_meshes_for_slot(&mut self){
        self.baseline=Vec::new();self.baseline_revision=None;
        self.chunks=std::array::from_fn(|_|Vec::new());self.mesh_revisions=[None;CHUNK_COUNT];
        self.last_rebuilt=0;
    }
    fn activate_slot(&mut self,path:&std::path::Path,id:i32)->i32{
        use typed_runtime::*;
        if !(0..=finite_runtime::SLOT).contains(&id){return BAD_ARG;}
        if self.active_slot()==id as u8{
            if self.finite.as_ref().is_some_and(|active|!active.same_path(path)){return BAD_ARG;}
            return 0;
        }
        // Never silently discard unsaved or uncertain typed/finite state.
        if self.typed.as_ref().is_some_and(|active|active.dirty())||self.finite.as_ref().is_some_and(|active|active.dirty()){return DIRTY;}
        if id==0{
            if !self.set_mode(self.legacy_packed_before_typed){return INTERNAL;}
            self.typed=None;self.finite=None;self.invalidate_meshes_for_slot();return 0;
        }
        let old_packed=self.packed_enabled;
        let was_legacy=self.active_slot()==0;
        if id==finite_runtime::SLOT{
            let next=match finite_runtime::Active::load(path){Ok(v)=>v,Err(e)=>return e};
            if !self.set_mode(false){return INTERNAL;}
            if was_legacy{self.legacy_packed_before_typed=old_packed;}
            self.typed=None;self.finite=Some(Box::new(next));self.invalidate_meshes_for_slot();return 0;
        }
        let slot=id as u8;
        let next=match Active::load(path,slot,self.typed_selection[(slot-1)as usize]){Ok(v)=>v,Err(e)=>return e};
        if !self.set_mode(false){return INTERNAL;}
        if was_legacy{self.legacy_packed_before_typed=old_packed;}
        self.finite=None;self.typed=Some(Box::new(next));self.invalidate_meshes_for_slot();0
    }
    fn save_typed(&mut self,path:&std::path::Path,id:i32)->i32{
        use typed_runtime::*;
        if !(1..=3).contains(&id){return BAD_ARG;}
        let Some(active)=self.typed.as_mut()else{return BAD_ARG;};
        if active.slot()!=id as u8{return BAD_ARG;}
        active.save(path).err().unwrap_or(0)
    }
    fn reload_typed(&mut self,path:&std::path::Path,id:i32)->i32{
        use typed_runtime::*;
        if !(1..=3).contains(&id)||self.active_slot()!=id as u8{return BAD_ARG;}
        let next=match Active::load(path,id as u8,self.typed_selection[(id-1)as usize]){Ok(v)=>v,Err(e)=>return e};
        self.typed=Some(Box::new(next));self.invalidate_meshes_for_slot();0
    }
    fn set_mode(&mut self,enabled:bool)->bool {
        if self.packed_enabled==enabled { return true }
        RENDERER.with(|cell| {
            let mut slot=cell.borrow_mut();
            if slot.is_none(){return false}
            // Construct fresh resources first, without uploading vertices. A failed
            // initialization keeps the current render path. Both share one Rust world.
            let Ok(mut next)=ActiveRenderer::new(enabled) else {return false};
            next.resize(self.width,self.height);
            if let Some(old)=slot.as_mut(){old.destroy();}
            *slot=Some(next);
            self.packed_enabled=enabled;
            // Never retain both CPU mesh representations after a successful switch.
            self.baseline=Vec::new();self.baseline_revision=None;
            self.chunks=std::array::from_fn(|_|Vec::new());self.mesh_revisions=[None;CHUNK_COUNT];
            self.last_rebuilt=0;
            true
        })
    }
    fn stats(&self)->[i64;5] {
        let vertices:usize=self.chunks.iter().map(Vec::len).sum();
        let capacity:usize=self.chunks.iter().map(Vec::capacity).sum();
        [vertices as i64,
         (vertices * std::mem::size_of::<PackedVertex>()) as i64,
         (capacity * std::mem::size_of::<PackedVertex>()) as i64,
         self.rebuild_count.min(i64::MAX as u64) as i64,
         self.last_rebuilt as i64]
    }
}
static STATE: OnceLock<Mutex<State>> = OnceLock::new();
enum ActiveRenderer { Baseline(Renderer), Packed(PackedRenderer) }
impl ActiveRenderer {
    fn new(packed:bool)->Result<Self,&'static str>{
        if packed{PackedRenderer::new().map(Self::Packed)}else{Renderer::new().map(Self::Baseline)}
    }
    fn resize(&mut self,w:i32,h:i32){match self{Self::Baseline(r)=>r.resize(w,h),Self::Packed(r)=>r.resize(w,h)}}
    fn destroy(&mut self){match self{Self::Baseline(r)=>r.destroy(),Self::Packed(r)=>r.destroy()}}
}
type EglOwner=(*mut std::ffi::c_void,*mut std::ffi::c_void);
unsafe extern "C" {
    fn eglGetCurrentContext()->*mut std::ffi::c_void;
    fn eglGetCurrentDisplay()->*mut std::ffi::c_void;
}
fn current_egl_owner()->Option<EglOwner>{
    let (display,context)=unsafe{(eglGetCurrentDisplay(),eglGetCurrentContext())};
    if display.is_null()||context.is_null(){None}else{Some((display,context))}
}
thread_local! {
    static RENDERER: RefCell<Option<ActiveRenderer>> = const { RefCell::new(None) };
    // Material control ownership only; never consulted by the frame hot path.
    static GAME_EGL_OWNER:Cell<Option<EglOwner>> = const { Cell::new(None) };
    static GAME_GENERATION:Cell<u64> = const { Cell::new(0) };
    static GAME_THREAD_SEEN:Cell<bool> = const { Cell::new(false) };
}

fn run<T: Copy>(fallback: T, f: impl FnOnce(&mut State) -> T) -> T {
    catch_unwind(AssertUnwindSafe(|| {
        let state = STATE.get_or_init(|| Mutex::new(State::new()));
        let Ok(mut state) = state.lock() else { return fallback };
        f(&mut state)
    })).unwrap_or(fallback)
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_surface_created() -> i32 {
    // onSurfaceCreated is a generation boundary, including on initialization
    // failure. Never retain an old context identity for a new generation.
    GAME_EGL_OWNER.with(|owner|owner.set(None));
    GAME_GENERATION.with(|g|g.set(0));
    GAME_THREAD_SEEN.with(|seen|seen.set(true));
    let result=run(0, |state| RENDERER.with(|cell| {
        // Never delete obsolete GL handles in a replacement context. No GL Drop.
        *cell.borrow_mut() = None;
        let Some(generation)=state.game_generation.checked_add(1)else{return 0;};
        let success=match ActiveRenderer::new(state.packed_enabled) {
            Ok(renderer) => { *cell.borrow_mut()=Some(renderer); 1 }
            Err(_) if state.packed_enabled => {
                // Restore the original renderer if the optional path cannot initialize.
                match ActiveRenderer::new(false){
                    Ok(renderer)=>{state.packed_enabled=false;state.chunks=std::array::from_fn(|_|Vec::new());state.mesh_revisions=[None;CHUNK_COUNT];*cell.borrow_mut()=Some(renderer);1}
                    Err(_)=>0
                }
            }
            Err(_) => 0,
        };
        // Failed attempts do not steal ownership from another surviving game
        // context. Successful generation claims global State atomically.
        if success!=0{
            state.game_generation=generation;
            GAME_GENERATION.with(|g|g.set(generation));
        }
        success
    }));
    if result!=0{GAME_EGL_OWNER.with(|owner|owner.set(current_egl_owner()));}
    result
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_resize(w: i32,h: i32) {
    run((),|state| {
        if !state.owns_game_generation()||(state.finite.is_some()&&!game_gl_thread()){return;}
        if w > 0 && h > 0 {
            state.aspect = (w as f32/h as f32).clamp(0.1,10.0); state.width=w;state.height=h;
            RENDERER.with(|cell| { if let Some(renderer)=cell.borrow_mut().as_mut() { renderer.resize(w,h); } });
        }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_frame(dt:f32,strafe:f32,forward:f32,lx:f32,ly:f32,actions:u32) -> i32 {
    run(9, |s|s.frame(dt,strafe,forward,lx,ly,actions))
}
/// Writes exactly five local logical counters if caller supplies five writable i64s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_stats(dst:*mut i64,count:usize)->i32 {
    if dst.is_null() || count != 5 { return 0 }
    run(0, |s| {
        if s.stale_game_caller()||!s.packed_enabled{return 0;}
        let stats=s.stats();
        unsafe{std::ptr::copy_nonoverlapping(stats.as_ptr(),dst,stats.len());}
        1
    })
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_save(dst:*mut u8,cap:usize)->usize {
    if dst.is_null() || cap == 0 || cap > SAVE_LIMIT { return 0 }
    run(0, |s| {
        if s.stale_game_caller()||s.typed.is_some()||s.finite.is_some(){return 0;}
        let data = s.game.world.save();
        if data.is_empty() || data.len()>cap { return 0 }
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(),dst,data.len()); }
        data.len()
    })
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_load(src:*const u8,len:usize)->i32 {
    if src.is_null() || len==0 || len>SAVE_LIMIT { return 0 }
    run(0, |s| {
        if s.stale_game_caller()||s.typed.is_some()||s.finite.is_some(){return 0;}
        let bytes=unsafe{std::slice::from_raw_parts(src,len)};
        match World::load(bytes) {
            Ok(world) => {
                s.game.replace_world(world);
                // Loaded chunk revisions restart; invalidate ALL meshes irrespective of equality.
                s.mesh_revisions=[None;CHUNK_COUNT]; s.baseline_revision=None; 1
            }
            Err(_) => 0,
        }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_set_packed(enabled:i32)->i32{
    if !game_gl_thread(){return 0;}
    run(0,|s|if !s.owns_game_generation()||((s.typed.is_some()||s.finite.is_some())&&enabled!=0){0}else if s.set_mode(enabled!=0){1}else{0})
}
// Material selection runs only on the initialized game GL thread, not the
// launcher/diagnostic viewer or UI thread. No GL call or world change in setter.
fn game_gl_thread()->bool{
    if GAME_GENERATION.try_with(Cell::get).unwrap_or(0)==0||!RENDERER.try_with(|r|r.try_borrow().is_ok_and(|r|r.is_some())).unwrap_or(false){return false;}
    let Some(current)=current_egl_owner()else{return false;};
    GAME_EGL_OWNER.try_with(|owner|owner.get()==Some(current)).unwrap_or(false)
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_set_material(id:i32)->i32{
    if !(1..=7).contains(&id)||!game_gl_thread(){return 0;}
    run(0,|s|{
        if !s.owns_game_generation()||s.finite.is_some(){return 0;}
        if let Some(active)=s.typed.as_mut(){
            if active.select(id).is_err(){return 0;}
            s.typed_selection[(active.slot()-1)as usize]=id as u8;1
        }else{i32::from(s.game.select_material(id))}
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_get_material()->i32{
    if !game_gl_thread(){return 0;}
    run(0,|s|if !s.owns_game_generation()||s.finite.is_some(){0}else if let Some(active)=s.typed.as_ref(){active.selected_id()}else{i32::from(s.game.material())})
}
// Fixed bounded local slot operations. Worker list/create/copy are entirely
// independent of STATE; only explicit activate/save/reload enter game GL owner.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_list_typed_slots(src:*const u8,len:usize,dst:*mut i32,count:usize)->i32{
    if dst.is_null()||count!=3{return 0;}
    let values=catch_unwind(||match unsafe{typed_runtime::decode_path(src,len)}{
        Ok(path)=>typed_runtime::list(path),Err(_)=>[4;3]
    }).unwrap_or([4;3]);
    unsafe{std::ptr::copy_nonoverlapping(values.as_ptr(),dst,3)};
    1
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_create_typed_slot(src:*const u8,len:usize,id:i32,seed:i32)->i32{
    catch_unwind(||{
        let path=match unsafe{typed_runtime::decode_path(src,len)}{Ok(v)=>v,Err(e)=>return e};
        let slot=match typed_runtime::checked_slot(id){Ok(v)=>v,Err(e)=>return e};
        typed_runtime::create(path,slot,seed as u32).err().unwrap_or(0)
    }).unwrap_or(typed_runtime::INTERNAL)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_copy_legacy_slot(src:*const u8,len:usize,id:i32,vxl:*const u8,vxl_len:usize)->i32{
    catch_unwind(||{
        let path=match unsafe{typed_runtime::decode_path(src,len)}{Ok(v)=>v,Err(e)=>return e};
        let slot=match typed_runtime::checked_slot(id){Ok(v)=>v,Err(e)=>return e};
        if vxl.is_null()||vxl_len!=slots::LEGACY_BYTES{return typed_runtime::CORRUPT;}
        typed_runtime::copy_legacy(path,slot,unsafe{std::slice::from_raw_parts(vxl,vxl_len)}).err().unwrap_or(0)
    }).unwrap_or(typed_runtime::INTERNAL)
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_active_slot()->i32{
    if !game_gl_thread(){return -1;}
    run(-1,|s|if s.owns_game_generation(){i32::from(s.active_slot())}else{-1})
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_activate_slot(src:*const u8,len:usize,id:i32)->i32{
    if !game_gl_thread(){return typed_runtime::WRONG_THREAD;}
    run(typed_runtime::INTERNAL,|s|{
        if !s.owns_game_generation(){return typed_runtime::WRONG_THREAD;}
        let path=match unsafe{typed_runtime::decode_path(src,len)}{Ok(v)=>v,Err(e)=>return e};
        s.activate_slot(path,id)
    })
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_save_typed_slot(src:*const u8,len:usize,id:i32)->i32{
    if !game_gl_thread(){return typed_runtime::WRONG_THREAD;}
    run(typed_runtime::INTERNAL,|s|{
        if !s.owns_game_generation(){return typed_runtime::WRONG_THREAD;}
        let path=match unsafe{typed_runtime::decode_path(src,len)}{Ok(v)=>v,Err(e)=>return e};
        s.save_typed(path,id)
    })
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_reload_typed_slot(src:*const u8,len:usize,id:i32)->i32{
    if !game_gl_thread(){return typed_runtime::WRONG_THREAD;}
    run(typed_runtime::INTERNAL,|s|{
        if !s.owns_game_generation(){return typed_runtime::WRONG_THREAD;}
        let path=match unsafe{typed_runtime::decode_path(src,len)}{Ok(v)=>v,Err(e)=>return e};
        s.reload_typed(path,id)
    })
}
// One fixed separate finite demo. Worker status/create never claim GL owner.
// Same-path active process status is distinct from durable-ready and lock busy.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_finite_status(src:*const u8,len:usize)->i32{
    catch_unwind(||{
        let path=match unsafe{typed_runtime::decode_path(src,len)}{Ok(v)=>v,Err(_)=>return 4};
        if let Some(state)=STATE.get(){
            let Ok(s)=state.lock()else{return 4;};
            if let Some(active)=s.finite.as_ref(){return if active.same_path(path){6}else{4};}
        }
        finite_runtime::status(path)
    }).unwrap_or(4)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_create_finite_demo(src:*const u8,len:usize,seed:i32)->i32{
    catch_unwind(||{
        let path=match unsafe{typed_runtime::decode_path(src,len)}{Ok(v)=>v,Err(e)=>return e};
        if let Some(state)=STATE.get(){
            let Ok(s)=state.lock()else{return typed_runtime::INTERNAL;};
            if let Some(active)=s.finite.as_ref(){return if active.same_path(path){typed_runtime::OCCUPIED}else{typed_runtime::BUSY};}
        }
        finite_runtime::create(path,seed as u32).err().unwrap_or(0)
    }).unwrap_or(typed_runtime::INTERNAL)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_finite_info(dst:*mut i32,count:usize)->i32{
    if dst.is_null()||count!=6||!game_gl_thread(){return 0;}
    run(0,|s|{
        if !s.owns_game_generation(){return 0;}
        let Some(a)=s.finite.as_ref()else{return 0;};
        let Ok(values)=a.info()else{return 0;};
        unsafe{std::ptr::copy_nonoverlapping(values.as_ptr(),dst,6)};1
    })
}
fn finite_call(f:impl FnOnce(&mut finite_runtime::Active)->Result<(),i32>)->i32{
    if !game_gl_thread(){return typed_runtime::WRONG_THREAD;}
    run(typed_runtime::INTERNAL,|s|{
        if !s.owns_game_generation(){return typed_runtime::WRONG_THREAD;}
        let Some(active)=s.finite.as_mut()else{return typed_runtime::BAD_ARG;};
        f(active).err().unwrap_or(0)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_finite_select(id:i32)->i32{finite_call(|a|a.select(id))}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_finite_craft()->i32{finite_call(|a|a.craft())}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_finite_save()->i32{finite_call(|a|a.save())}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_finite_reload(confirmed:i32)->i32{
    if confirmed!=0&&confirmed!=1{return typed_runtime::BAD_ARG;}
    if !game_gl_thread(){return typed_runtime::WRONG_THREAD;}
    run(typed_runtime::INTERNAL,|s|{
        if !s.owns_game_generation(){return typed_runtime::WRONG_THREAD;}
        let Some(active)=s.finite.as_mut()else{return typed_runtime::BAD_ARG;};
        if let Err(e)=active.reload(confirmed==1){return e;}
        s.invalidate_meshes_for_slot();0
    })
}
#[cfg(test)]
mod chunk_cache_tests {
    use super::*;
    #[test] fn rebuild_only_dirty_and_load_invalidates() {
        let mut s=State::new(); s.rebuild_dirty();
        assert_eq!(s.last_rebuilt,4);
        let initial=s.upload_revisions;
        s.rebuild_dirty();assert_eq!(s.last_rebuilt,0);assert_eq!(s.upload_revisions,initial);
        assert!(s.game.world.set(4,23,4,3));s.rebuild_dirty();assert_eq!(s.last_rebuilt,1);
        let after=s.upload_revisions;
        assert!(s.game.world.set(15,23,15,3));s.rebuild_dirty();assert_eq!(s.last_rebuilt,3);
        assert_ne!(s.upload_revisions[0],after[0]);assert_ne!(s.upload_revisions[1],after[1]);
        assert_ne!(s.upload_revisions[2],after[2]);assert_eq!(s.upload_revisions[3],after[3]);
        let bytes=s.game.world.save();s.game.replace_world(World::load(&bytes).unwrap());
        s.mesh_revisions=[None;4];s.rebuild_dirty();assert_eq!(s.last_rebuilt,4);
    }
}
