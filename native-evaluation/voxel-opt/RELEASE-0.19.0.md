# 0.19.0 explicit original editable signed streaming scene

Source: [51de4346](https://github.com/wenjinglabs/opencore/commit/51de4346085cde30301479402444ba53cb8b7fb6), tree f5119271eb414405093060d7fc32ea9201a630f5. Candidate branch only.

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| OpenCoreVoxelPreview-0.19.0-arm64.apk | 1184359 | 9b87a1b5b3a2413799ba677cdba3683f82778c691fb46d0a43e99f057907e17e |
| OpenCoreNativeCore-0.19.0-arm64.zip | 1208205 | 47505f7699727a10b480c3ad4b33a0b8fa5232563c893ec50c677c6c25cb0562 |
| Shipped single JNI preview .so | 976784 | fdf8e4ea24e53686f26aa1eccbb7289096c1f0f36a3e1e0806c58ba60c98d81a |

Version code 19, name 0.19.0, ARM64 API29+, target35, same test signer
SHA-256 d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6.
4×16 KiB native LOAD and aligned ZIP, zero permissions. Six activities,
only LauncherActivity exported. Single Rust JNI library with prior 37
plus 15 editable interfaces (52 total); native file size +179,728 B
vs 0.18, APK +212,992 B; file size is not process
memory. Core has 198 exact native source files (206 regular ZIP entries), same reusable typed C ABI. Two separate canonical extracted-source native rebuilds byte-for-byte equal the shipped preview JNI, independently audited. Not full APK signing or physical install reproducibility.

## New original editable world

Separate explicit generated radius1 3×3 signed horizontal sections,
one Y layer, fixed seed2027 and original world identity. The user
selects a bounded signed center and explicit Create or Open; a blocked
initial pose is refused, not silently replaced. Choose another center
only explicitly. Seven original opaque materials, movement, looking,
jumping, ray placement/removal, explicit save, and signed window
changes after a clean state. No imported user world, arbitrary
Minecraft block/mod state, Java/JAR execution, network, hidden spawn,
automatic create or save. Existing creative/typed/finite/read-only
and offline benchmark routes remain independent.

Storage uses framework app-private filesDir and dedicated directory,
exact lease, bounded SWD1 changes, exact old bytes and checked new
revision with CAS, fsync and readback before acknowledgment. Dirty
state prevents window change or strict close. Explicit confirmed
discard reopens the chosen valid pose without rewriting saved bytes;
explicit unresolved recovery abandonment only after actual GL
retirement releases volatile CPU authority and leaves residue intact.
No file deletion, automatic fallback/recovery or false clean status.
GL generation belongs to actual current EGL display/context/thread;
no stale edits or context retirement inferred from queue timeout.
A known real pause/context teardown and fresh successful draw horizon
are required before edit eligibility. User may explicitly resume parked
same lease. No device/session/path/coordinates sent anywhere.

## Verification

- Exact prior 36 + 31 Rust, old 14,696 streaming JNI and all typed,
  creative, finite two-process/save/readback tests. New 1,830 JNI/EGL
  checks plus 281 in separate process, 88 independent native, same-JVM
  legacy/read-only pixels/pose and old VXL bytes unchanged.
- Production UI shared gate 14 + actual JNI/EGL 66, independent final
  135 transport/lifecycle and 74 native report parser, additional
  independent cross-thread attach/pause/retirement tests. Existing
  143 + 103 roam, 79 + 37 benchmark, typed and finite route regressions.
- Local offline parser 33 self-contained groups, exact version0.19
  separate from prior reports; previous read-only replay schema unchanged.
  Worker remains separately configured source-only, no automatic upload
  or deployed endpoint. No report data collected from real phones.
- Native host report max synthetic 16,384 edited cells and initial
  dense upload 12,787,776 logical bytes; cache and scratch are bounded
  component counters, not total RSS nor physical GPU allocations.

This is a signed installable test APK of an original Rust voxel engine,
not working Minecraft Java or arbitrary modpacks. Three-dimensional
owner/scene/cache experiments remain source-only and unintegrated.
The packaged APK has not been installed/run on a physical ARM64 phone.
