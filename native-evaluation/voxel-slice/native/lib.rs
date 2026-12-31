// SPDX-License-Identifier: Apache-2.0
//! Rust-owned finite voxel test world. Android surface and input in thin Java/C shell.
mod world;
mod game;
mod render;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};
use world::{Vertex, World};
use game::Game;
use render::Renderer;
const SAVE_LIMIT: usize = 64 * 1024;
const SEED: u32 = 0x45a9_77c1;

struct State {
    game: Game,
    vertices: Vec<Vertex>,
    mesh_revision: Option<u64>,
    upload_revision: u64,
    aspect: f32,
}
impl State {
    fn new() -> Self {
        Self { game: Game::new(SEED), vertices: Vec::new(),
            mesh_revision: None, upload_revision: 0, aspect: 1.0 }
    }
    fn frame(&mut self, dt: f32, strafe: f32, forward: f32, look_x: f32, look_y: f32, actions: u32) -> i32 {
        // The GLES object belongs to the current GL thread, not shared game state.
        RENDERER.with(|cell| {
        let mut renderer = cell.borrow_mut();
        let Some(renderer) = renderer.as_mut() else { return 1 };
        let clean = |v: f32| if v.is_finite() { v } else { 0.0 };
        self.game.step(clean(dt).clamp(0.0, 0.1), clean(strafe).clamp(-1.0, 1.0),
            clean(forward).clamp(-1.0, 1.0), clean(look_x).clamp(-3.142,3.142),
            clean(look_y).clamp(-3.142,3.142), actions & 7);
        let revision = self.game.world.revision();
        if self.mesh_revision != Some(revision) {
            self.vertices.clear();
            self.game.world.mesh(&mut self.vertices);
            self.mesh_revision = Some(revision);
            self.upload_revision = self.upload_revision.wrapping_add(1);
        }
        let matrix = self.game.view_projection(self.aspect);
        if !matrix.iter().all(|n| n.is_finite()) { return 2; }
        match renderer.draw(&self.vertices, self.upload_revision, &matrix) {
            Ok(()) => 0,
            Err(_) => 3,
        }
        })
    }
}
static STATE: OnceLock<Mutex<State>> = OnceLock::new();
thread_local! { static RENDERER: RefCell<Option<Renderer>> = const { RefCell::new(None) }; }

fn run<T: Copy>(fallback: T, f: impl FnOnce(&mut State) -> T) -> T {
    catch_unwind(AssertUnwindSafe(|| {
        let state = STATE.get_or_init(|| Mutex::new(State::new()));
        let Ok(mut state) = state.lock() else { return fallback };
        f(&mut state)
    })).unwrap_or(fallback)
}

#[unsafe(no_mangle)]
pub extern "C" fn voxel_surface_created() -> i32 {
    run(0, |_state| RENDERER.with(|cell| {
        // The old context may be gone; abandon its handles rather than delete
        // them in a different context. Renderer has no GL Drop.
        *cell.borrow_mut() = None;
        match Renderer::new() {
            Ok(renderer) => { *cell.borrow_mut()=Some(renderer); 1 }
            Err(_) => 0,
        }
    }))
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_resize(w: i32,h: i32) {
    run((),|state| {
        if w > 0 && h > 0 {
            state.aspect = (w as f32/h as f32).clamp(0.1,10.0);
            RENDERER.with(|cell| { if let Some(renderer)=cell.borrow_mut().as_mut() { renderer.resize(w,h); } });
        }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn voxel_frame(dt:f32,strafe:f32,forward:f32,lx:f32,ly:f32,actions:u32) -> i32 {
    run(9, |s|s.frame(dt,strafe,forward,lx,ly,actions))
}
/// Caller provides writable region of cap bytes, never aliases the engine state.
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
/// Caller provides readable immutable region of len bytes for this synchronous call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_load(src:*const u8,len:usize)->i32 {
    if src.is_null() || len==0 || len>SAVE_LIMIT { return 0 }
    run(0, |s| {
        let bytes=unsafe{std::slice::from_raw_parts(src,len)};
        match World::load(bytes) {
            Ok(world) => { s.game.replace_world(world); s.mesh_revision=None; 1 }
            Err(_) => 0,
        }
    })
}
