# One original native controller: legacy and explicit typed creative slots

This work combines the bounded slot/catalog storage with one shared original
Rust controller and the original GLES3 float renderer. No Minecraft assets,
JVM, foreign code, generic native mod execution/install, inventory consumption,
auto-crafting, mob/survival compatibility or physical Android FPS/power claims.

## Isolated design and exact tests

generate.py mechanically extracts original 0.11 controller/face constants
from immutable commit 5500eef3f7d2c639d5ecf10d1899c0ead33d00a6; no independent
hand-written physics. First isolated Session prototype dispatched once per
step, returned the existing final single edit, and applied it immediately to
selected storage. No per-cell string or registry lookup in collision/raycast.
ActiveMesh has private vertices, unique process-local session identity, slot,
explicit mesh epoch and world revision. Different owner releases prior
allocation, including invalidate/switch and different sessions with equal
revision. No automatic migration.

- Default and rotating six original materials: 200,000 replay steps, 32,888
  edits, 1,584 VXL snapshots, 2,546,832 ordered sampled mesh vertices exactly
  equal; position/yaw/pitch/vertical/view matrix/all cells/revisions equal.
  Wrong policy/air/unapproved/missing/no overwrite/slot isolation/cache gates.
- Real original GLES3 software Mesa EGL Renderer, 28 checked frames,
  537,600 RGBA8 and quantized D24 samples: migrated geometry equal; actual
  amber center RGB [166,102,34]; VXS2 restore pixels/depth equal; removal
  restores original draw. D24 is sampled/quantized, not raw driver storage.
- Dense-array experiment borrowed exact validated typed 24,576 u16 cells and
  cached air ID per step. Safe indexing only, no retained buffer. CPU7
  contact paired median -4.69% versus baseline in that prototype, but Session
  wrapper showed inconsistent legacy idle overhead (+26.28% on CPU7,
  ~34ns/step; CPU6 earlier had no such result). Session wrapper is NOT the
  production default control path.

## Actual production integration

voxel-opt/native/game.rs uses statically monomorphized Game<W=World>. Same
original movement/contact/raycast/action code directly calls storage's solid
and final edit. Legacy Game<World> retains default material1, legacy action
API, VXL1, no virtual dispatch or per-cell slot/material lookup.
Game<PlayableTypedWorld> uses same generic controller and validated catalog.
Lazy boxed optional typed state, legacy world retained unchanged/dormant.
At most one active typed world, same original float GLES3 renderer. Optional
packed legacy path cannot represent typed u16 custom material, so disabled
only for typed; prior packed mode restored on explicit return. Renderer
initialization failure rejects switch before state commitment, no fallback.

One fixed original application-owned approved custom state from immutable
native_demo sample: native_demo:amber_tile + finish=matte, original RGB
[230,141,47]. Engine approval interprets only this exact state as solid opaque
cube; all other package declarations are NOT installed/executed. Original six
opaque cubes remain UI IDs1..6, amber7 typed-only; bound registry ID256
different from UI IDs or pack item IDs. Choices are unlimited creative
materials, not inventory-backed survival.

Slot0 stays original VXL1/legacy save path. Slots1..3 use dedicated
native-world-slots-v1 child of trusted filesDir, fixed VXS2 exact
pack/registry/policy fingerprints, primary, previous, bounded pending
recovery filenames. Create explicit seed or copy validated VXL1 only into vacant
typed slot, no activation or overwrite. Switch loads only Ready valid primary,
old active is retained until validated and renderer prepared. While typed,
old VXL save/load JNI reject. Save uses exact loaded snapshot CAS Ticket, no
automatic fallback/repair/fetch or conflicting overwrite. Dirty/stale active
typed blocks switch; explicitly confirmed same-slot reload discards volatile
edits only after a valid primary is loaded. Same-slot activation on EGL
recreation keeps volatile state, never auto reload. Recovery-required/invalid
slot remains blocked; no automatic destructive recovery.

Only initialized exact game GL owner (renderer TLS and captured EGL display/
context plus globally latest successful generation) may activate/save/reload,
query active slot/material, step, resize or switch renderer. Failed new
surface attempt does not steal another surviving owner's generation; stale
older successful GL thread cannot mutate current global scene. No per-frame
EGL query. Non-game worker list/create/copy never acquire game STATE.
Path trusted framework filesDir, capped4096 UTF8, absolute, no ParentDir/NUL,
fixed child native open nofollow/ownership checks; no document/mod path.

### JNI operations

LauncherActivity.nativeListTypedSlots(String filesDir): int[3], worker:
0 vacant,1 ready,2 recovery required,3 invalid/incompatible,4 unavailable/IO.
nativeCreateTypedSlot(String,int slot,int seed) and
nativeCopyLegacySlot(String,int slot,byte[] exactVXL) worker, no activation.
MainActivity.nativeActiveSlot(): -1 unavailable,0 legacy,1..3 typed;
nativeActivateSlot(String,int), nativeSaveTypedSlot(String,int),
nativeReloadTypedSlot(String,int) exact game GL owner. Operation status
0 success,1 bad slot/arg,2 wrong GL owner/inactive,3 missing,4 occupied,
5 recovery required,6 invalid/incompatible,7 busy,8 dirty/conflict/stale
ticket,9 IO/unavailable/indeterminate (inspect),10 internal/renderer init.
Selection getter confirms actual bound Game token; per-slot process-only
selection, default1 on restart, not VXS2 data. Mesh invalidated on switch/reload.

Bounded resident logical backing: legacy cells24,576 B + at most one current
typed cells49,152 B + exact CAS Ticket49,268 B =122,996 B aggregate; catalog
and one active mesh additional. No per-slot resident world/mesh cache, no typed
catalog allocation in default legacy. Candidate switch and store inspections
temporarily allocate additional bounded validated world/snapshot buffers; not
process PSS or peak memory. File protocol in ../native-world-slots/STORE.md.
No physical Android fsync or GPU claim from host and cross-compile.

**Future inventory boundary:** no finite inventory/NMIN saved here. Before
finite-item placement/crafting persistence, publish VXS2+NMIN as one exact
generation via checked combined envelope or atomic publication pointer over
both staged files; never save separately. Inject interruption at each phase
and require complete old pair or complete new pair without item duplication/
loss. Creative slots do not claim persistent survival or cross-pack inventory.

## Production evidence

run-production-replay.sh compiles actual production generic legacy and typed
Game against pinned 0.11 baseline. Two 100,000-step suites (default/rotating
six), 16,444 edits each, exact pose/private vertical/angles/matrix/all
material cells/revisions, 792 VXL1 + VXS2 snapshot comparisons each. The
pre-palette default 100k creative replay also passes.

Actual generic legacy benchmark run-generic-bench.sh: baseline immutable 0.11,
same 12,000 steps/sample, 16 alternating AB/BA pairs, final digest/revision
exact. Rust opt3, codegen-units1, thread CPU and wall (setup outside loop).
Shared Xeon x86_64 CPU6 and CPU7, noisy short tail samples. Paired median:

| Scenario | CPU6 | CPU7 |
|---|---:|---:|
| Idle | -21.8% | +1.3% |
| Contact | +4.2% | -1.6% |
| Mixed | -7.1% | +2.0% |
| Edits | +9.6% | -18.6% |

No robust sustained default regression in this paired data, no speedup claim.
Typed semantic expansion doubles per-cell bytes; prototype u16 direct
occupancy data mixed/noisy, not physical device speedup. benchmarks.txt
medians/wins/batch P95 (batch samples, not individual frame tails); raw CSVs.

Actual JDK -Xcheck:jni production EGL and durable slot gates: explicit create/
copy, actual amber RGB and ID256 single cell+CRC, old previous bytes, CAS
conflict/no clobber, dirty switch refusal, independent slots, exact legacy
VXL and packed state restored, wrong EGL context, stale generations and
failed init, explicit reload, recovery/corrupt blocked without fallback,
relative/traversal path rejection. Existing inspector/render/NMOD1/creative
and native unit tests rerun. See host-jni.txt. Host proof of actual code
paths, not Android physical-device install/driver stability.

Reproduce from this directory with RUSTC=/path/to/rustc:
- ./run.sh /tmp/slot-proto
- ./run-render.sh /tmp/slot-render
- ./run-production-replay.sh /tmp/slot-production
- CPU=6 ./run-generic-bench.sh /tmp/slot-bench
- NDK=/path/to/ndk JAVAC=/path/to/javac ../voxel-opt/typed-inspector-qa/run-host.sh /tmp/slot-jni

Final official Rust1.97/NDK r27c Android API29 ARM64 link: stripped native
library 621,104 B vs 0.11 521,432 B (+99,672 B/+19.12%). 22 JNI-only exports,
four 16KiB-aligned PT_LOAD segments, no additional app-native DSO. This is
file size, not process RSS. See android-elf.txt. Final host JNI test includes
two simultaneously live game GL contexts on separate threads: newest
successful generation owns global state; old frame/save/load/material/
renderer/slot calls fail closed; a failed later context initialization does
not steal the surviving owner. All 36 Rust tests and existing/new actual
JDK/EGL suites pass.
