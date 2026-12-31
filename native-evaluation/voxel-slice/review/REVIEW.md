# Independent original voxel slice review

Rust-owned original finite world 32×24×32, own six block colors, exposed-face
mesh, native collision/movement/gravity/DDA editing and projection, GLES3
shader/VBO/VAO. Not Minecraft's implementation/assets, actual mod compatibility,
infinite world, or a production engine. Host GLES pixel test is not real phone
FPS/power/RSS. No network or reporting added to this separate test app.

GL ownership: renderer is thread-local, !Send and no GL in Drop; new
SurfaceCreated abandons stale context handles, constructs and checks on
current context, new renderer upload state starts empty. Shared Rust game
state locked independently. Checks GLES major version, VAO/program/buffer
creation, error and bounded viewport, finite matrix, count/size arithmetic.
World revision changes on edits; load resets mesh revision, separate upload
revision; max theoretical 24,576 cells ×36 vertices=884,736 < renderer cap
1,048,576. This is a finite bound, not measured peak RAM. Host no-context
surface refuses success. No silent alternate renderer.

Collision: bounded horizontal and bottom/sky limits, finite clamped controls,
substep movement prevents unit-block tunneling at bounded per-step speed,
axis sliding, DDA reach 5 and bounded 32 steps, placement checks overlap,
load respawns safely. Tie behavior is this original algorithm, not game parity.
Java input synchronized, finite queued look/one-frame actions, clear on
pause/focus loss/touch cancel. Native owns gameplay; action bit pulses can
coalesce if multiple taps precede one frame.

Save format VXL1 exact 12,304 bytes, packed validated 0..6 IDs, dimensions,
seed and CRC (accidental-corruption detection, not cryptographic auth).
JNI explicitly caps arrays/buffers at64KiB, frees malloc buffers and checks
pending JNI exception, no raw path/FD from Java into Rust. World load
constructs validated replacement before swapping, invalid input preserves
state. Java app-private AtomicFile and readback; save only blocks/seed not
camera. Failed existing snapshot blocks automatic overwrite until manual save.
Initial review found repeat SurfaceCreated disk load could discard in-memory
edits/reset camera; fixed one process-scoped initial load and static auto-save
guard with singleTask Activity. Lifecycle pause save remains best-effort;
abrupt termination or filesystem errors can lose changes since last save.
No claim Android kill/recovery tested in real life.

Independent host actual Rust C ABI checks (ffi_edge.c) passed: valid fixed
size output/load roundtrip; null/zero/truncated/oversize/corrupt arguments
rejected, state exact after failed load; no current context yields unsuccessful
surface/frame including NaN/inf controls; no state changed. Test uses host
GLES library but no context, not Android. Final APK SHA256
62ffcf932561a94f32bd005f83d189a82fa0c23c2a49f2686ecf841e796d4d48:
apksigner v3 verified one test signer; io.opencore.voxelpreview API29+, GLES3
required, zero permissions, no backup/cleartext, one singleTask launcher,
only four license assets and one ARM64 JNI DSO. 16KiB zipalign and four ELF64
AArch64 PT_LOAD align 0x4000; RW nonexec stack, system GLESv3/log/dl/m/c,
exactly five JNI exports. Packaged DSO byte-identical to final built
eaa1b760d9d9c4f8a8849d85e92ee1189811a2318d4a5a099ec181bab6a6418c.
Manifest/Java/native artifact timestamps precede final APK. No blocker for
an original voxel slice test build; actual handset rendering/input/save and
performance must still be tested. Test signing identity not durable promise.
