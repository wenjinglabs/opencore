// Compile/link only. Export references the actual checked Rust methods so
// linker resolves GLES/EGL symbols. It does not create/drive an EGL context,
// submit, poll, abandon or retire any real service when called.
include!("modules-copy.rs");
use presenter::{CopyContext,FenceTicket,FencePoll,MAX_FENCE_WAIT_NS,SwapReceipt};
use service::{FenceScene,FenceSceneError};
fn candidate_submit(s:&mut FenceScene<'_>,ctx:&CopyContext)->Result<FenceTicket,FenceSceneError>{s.submit(ctx)}
fn candidate_poll(s:&mut FenceScene<'_>,ctx:&CopyContext,t:FenceTicket)->Result<FencePoll,FenceSceneError>{s.poll(ctx,t,MAX_FENCE_WAIT_NS)}
fn candidate_present(s:&mut FenceScene<'_>,ctx:&CopyContext)->Result<SwapReceipt,FenceSceneError>{s.present(ctx)}
#[unsafe(no_mangle)]pub extern "C" fn opencore_scene_fence_probe()->usize{
 std::hint::black_box(candidate_submit as usize);
 std::hint::black_box(candidate_poll as usize);
 std::hint::black_box(candidate_present as usize);
 std::mem::size_of::<FenceScene<'static>>()
}
