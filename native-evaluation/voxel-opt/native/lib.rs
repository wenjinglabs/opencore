// SPDX-License-Identifier: Apache-2.0
//! Chunk-local compact mesh renderer; same finite original world and save format.
mod world;
mod game;
mod mesh;
mod render_packed;
mod render;
mod typed_inspector;
mod native_mod_inspector;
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
        Self { game: Game::new(SEED), packed_enabled:false, baseline:Vec::new(), baseline_revision:None, baseline_upload:0, width:1,height:1, chunks: std::array::from_fn(|_| Vec::new()),
            mesh_revisions: [None; CHUNK_COUNT], upload_revisions: [0; CHUNK_COUNT],
            aspect: 1.0, rebuild_count: 0, last_rebuilt: 0 }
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
    let result=run(0, |state| RENDERER.with(|cell| {
        // Never delete obsolete GL handles in a replacement context. No GL Drop.
        *cell.borrow_mut() = None;
        match ActiveRenderer::new(state.packed_enabled) {
            Ok(renderer) => { *cell.borrow_mut()=Some(renderer); 1 }
            Err(_) if state.packed_enabled => {
                // Restore the original renderer if the optional path cannot initialize.
                match ActiveRenderer::new(false){
                    Ok(renderer)=>{state.packed_enabled=false;state.chunks=std::array::from_fn(|_|Vec::new());state.mesh_revisions=[None;CHUNK_COUNT];*cell.borrow_mut()=Some(renderer);1}
                    Err(_)=>0
                }
            }
            Err(_) => 0,
        }
    }));
    if result!=0{GAME_EGL_OWNER.with(|owner|owner.set(current_egl_owner()));}
    result
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_resize(w: i32,h: i32) {
    run((),|state| {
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
        if !s.packed_enabled{return 0;}
        let stats=s.stats();
        unsafe{std::ptr::copy_nonoverlapping(stats.as_ptr(),dst,stats.len());}
        1
    })
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_save(dst:*mut u8,cap:usize)->usize {
    if dst.is_null() || cap == 0 || cap > SAVE_LIMIT { return 0 }
    run(0, |s| {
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
pub extern "C" fn voxel_set_packed(enabled:i32)->i32{run(0,|s|if s.set_mode(enabled!=0){1}else{0})}
// Material selection runs only on the initialized game GL thread, not the
// launcher/diagnostic viewer or UI thread. No GL call or world change in setter.
fn game_gl_thread()->bool{
    if !RENDERER.try_with(|r|r.try_borrow().is_ok_and(|r|r.is_some())).unwrap_or(false){return false;}
    let Some(current)=current_egl_owner()else{return false;};
    GAME_EGL_OWNER.try_with(|owner|owner.get()==Some(current)).unwrap_or(false)
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_set_material(id:i32)->i32{
    if !(1..=i32::from(world::MAX_BLOCK)).contains(&id)||!game_gl_thread(){return 0;}
    run(0,|s|i32::from(s.game.select_material(id)))
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_get_material()->i32{
    if !game_gl_thread(){return 0;}
    run(0,|s|i32::from(s.game.material()))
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
