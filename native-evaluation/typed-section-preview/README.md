# Read-only typed-section geometry preview

Original OpenCore-only diagnostic, no game art/textures/online calls. One exact
4,120-byte MCSR v1 section is loaded through the same safe typed-core rlib already
linked into the finite voxel engine. It reuses the existing `render::Renderer`
GLES3 backend; no second game/world simulation, no VXL save mutation or import.

- Canonical MCSR validation precedes geometry: length/header/CRC/registry,
  aligned bounded origin and every state byte. All unsupported shapes/states
  reject (including grass/leaves/lever/snow); there is no approximate fallback.
- `MeshMode::Unit` exactly matches the inspector's known unit faces. The six
  absent neighboring sections are **unknown**, not air. Occupied unknown
  boundaries are counted as deferred and not visible. Thus a uniform solid
  section has 0 drawn faces / 1536 deferred and legitimately shows sky alone.
- Supported abstract material colors are stone/dirt/sand/emerald and all three
  logs; actual exact log-side/end roles and face directions select distinct
  original colors. Local coordinates avoid precision loss at far world origins.
- One short-lived typed-core import/mesh, one retained bounded `Vec<Vertex>`,
  one scene revision and one VBO/VAO. Unit faces cap at 6×4096; vertex payload cap
  147,456×24 = 3,538,944 bytes (3.375 MiB), not a total RSS/GL-driver bound.
  Transient typed storage and mesh drop after construction. No per-frame remesh,
  upload or allocation in the existing renderer after the initial upload.
- Orbit camera uses finite radians and distance factor [0.75,2.0], clamps pitch
  ±1.35 radians, positive yaw orbits right, positive pitch looks from above.
  Aspect-fit uses the narrower screen dimension. No gameplay camera mutation.

## GL thread and JNI lifecycle

`create(bytes)` is *only* the onSurfaceCreated context-generation entry point.
It drops any previous Rust scene without deleting GL names, because EGL may
have destroyed/recycled the old context or even its opaque handle. Do not call
create repeatedly in one generation. Normal explicit release on the owning
thread with the original EGL display/context current deletes GL resources.
On loss without explicit release, EGL owns GL destruction; Rust drop only frees
CPU state. A mismatched/no context refuses draw and ignores resize. Thread-local
state prevents one viewer from modifying gameplay or another GL thread; no
locking or filesystem operations. UI must disable preserving the EGL context
on pause and request release before pause as best effort. A context-generation
boundary always reinitializes from the immutable local bytes.

Private fixed-buffer C ABI (not public exports):
`voxel_typed_viewer_create(const uint8_t*,size_t)->int32_t`,
`voxel_typed_viewer_resize(int32_t,int32_t)`,
`voxel_typed_viewer_draw(float,float,float)->int32_t`,
`voxel_typed_viewer_release(void)`. 0 success, canonical typed status codes
(especially 9 length, 16 unsupported), 100 GLES init failure, 101 inactive or
wrong context, 102 invalid camera, 103 GL draw failure. All FFI catches unwinds
but process-level failures/OOM cannot be guaranteed recoverable.

## Host gate

```sh
RUSTC=/path/to/verified/rustc ./run-host.sh /tmp/typed-preview-test
```
Independent cell-face generator with explicit outward CCW triangles and palette
checks geometry, orientation, material and known/deferred count exactly, not
just a mesh digest. Mesa EGL software ES3 compares real RGBA8 color and depth
texture samples quantized to 24 bits via a highp readback shader (not raw driver
storage); 70 frames in two unshared context generations, 1,344,000 pixels/
buffer and zero mismatches. 78,672 exact vertices across seven fixtures. Known
single interior block must draw depth; all air and all unknown-boundary solid
must remain clear far depth. Distant valid origins match local geometry.
Reject malformed/header/CRC/unknown/unsupported states/NaN or missing context.
Camera fit checked at 4 aspect ratios, 5 angles ×5 pitches ×3 zoom factors,
8 corners each. See `host-results.txt`.

Results are x86_64 software Mesa correctness evidence, not physical-device
performance, Minecraft renderer visual parity, arbitrary mod compatibility, or
a complete game. Unit mode is intentionally conservative; future packed/greedy
memory optimization needs separate exactness and device tests.

## Integrated JNI gate

Same source is included by `voxel-opt/native/lib.rs` and reached via exactly
four dedicated `TypedSectionViewerActivity` JNI exports, retaining all eight
previous JNI names. The C JNI adapter copies only exact 4120-byte input into a
fixed stack array; oversized/null arrays never copied. Only added system DSO
dependency is EGL. No new APK-native library.

```sh
RUSTC=/path/to/verified/rustc NDK=/path/to/verified/ndk \
  ../voxel-opt/typed-inspector-qa/run-host.sh /tmp/typed-viewer-jni
```

This builds actual engine and safe typed core, runs existing 17 native tests
and all previous JNI inspector tests, and the added Java/JNI test using JDK
`-Xcheck:jni` and a host-only EGL pbuffer helper. Both real EGL contexts, real
color readback (16 non-sky pixels at normal orbit, 31 when zoomed), independent
thread and no-context behavior, invalid CRC/length/unsupported status, stable
camera and context-recreated pixels, uniform deferred-only sky, byte-identical
live VXL save and rejection of MCSR by old live-load API passed. The test helper
and Java stand-ins are not packaged in Android. See `integrated-host-jni.txt`.

ARM64 API29 release cross-link with official Rust 1.97.0 + NDK r27c: 4
`PT_LOAD` segments all 0x4000, 12 JNI exports only; stripped candidate 386,760 B
vs same-toolchain 0.8 library 377,560 B (+9,200 B / +2.44%). No physical ARM64
device performance or device-specific GLES driver claim. See `android-elf.txt`.

Independent source oracle is `independent_oracle.rs`; link the safe core
rlib as in run-host.sh, plus host EGL/GLES and run on surfaceless llvmpipe.
Root repeated 1,782,000 exact expanded UNIT vertices, all supported and
unsupported state cases, 15 lifecycle frames/537,600 pixels across three
contexts and the deferred-only sky case.
