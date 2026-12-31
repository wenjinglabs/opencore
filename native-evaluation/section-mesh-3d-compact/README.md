# Experimental exact 3D section vertex records: packed vertex vs one face instance

**Source-only, no production selection or APK change.** This is the same original
3D Owner3D section traversal and diagnostic renderer, not additional gameplay or
an actual Minecraft renderer. The original scalar/indexed 24-byte-vertex path
remains the comparison/reference. Do not enable the per-face instanced variant
as a default: on this host, its small buffers do not compensate for its actual
completed GLES frame cost. Four-byte per-vertex output remains a measurement
candidate, not a physical Android result.

## Representation and invariant

`prepare.py` checks exact frozen `section-mesh-3d` source, fixture and oracle
hashes; that generator checks the actual 3D payload owner's recursively pinned
source/registry/codec. `compact.rs` is included in the fresh generated copy of
`mesh3.rs`, not in the original module. This shares its private live `Views`,
`Signature`, palette, and direct indexed neighbor checks. `build_packed` emits
exactly the original six CCW vertices per visible face, in the same
section / y / z / x / face order. Each output record is four bytes:

- B (packed vertex): `x,y,z,color_id`; xyz are exact local integer 0..16;
  six records per face, 24 bytes per face.
- C (face instance): `x,y,z,color_id`; xyz are the cell origin 0..15;
  one record per face, four bytes per face.
- `color_id = original_material_id*6 + original_face_index`, range 6..47.
  Known air emits nothing. Approved opaque suppresses the face. Unsupported
  present states or missing adjacent sections defer it; none are flattened to
  air or a generic material. Six signed neighboring sections are considered.
  All live exact owner/key/registry/origin/generation/revision/neighbor stamps
  must match; expected signature is re-derived under one immutable borrow.
  Errors clear output; no partial returned mesh is considered success.

Six compile-time 18-bit words encode the exact original per-face corner bits
in order `[0,1,2,0,2,3]`. CPU uses them for B; C's original GLES3 vertex shader
extracts the exact same corner with `gl_VertexID` 0..5 per instance and uses
an integer attribute divisor 1 (B divisor 0). Both use `glVertexAttribIPointer`
with `UNSIGNED_BYTE`, highp `uvec4` input, no normalization or quantization.
C uses `glDrawArraysInstanced(TRIANGLES,0,6,face_count)`, B uses ordinary
`glDrawArrays`. Both convert exact small integer positions to f32, then use the
same 3D integer-relative anchor offset, view matrix, culling, RGBA and depth
shader behavior as the float original. Colors are the same CPU-derived
`[[[f32;3];6];8]` table loaded once into the renderer's own uniform array.
No f32 color quantization, fewer faces, reduced resolution, greedy topology,
new cache, altered owner admission/dirty behavior, or per-frame world copy.
The packed diagnostic is bound to that exact registry fingerprint and creating
EGL display/context/thread. Only its own checked builder supplies GPU bytes;
`expand` on arbitrary caller records is an independent checked CPU oracle,
not a way to send unvalidated indices to a shader. `draw` returns an error for
any invalid cap/view/policy/context/mesh/GL failure, possibly after partial
rendering; caller must not publish such a failed frame. Explicit `destroy`
requires creating EGL owner as in the original diagnostic.

Primary references: [Khronos GLSL ES 3.00 specification](https://registry.khronos.org/OpenGL/specs/es/3.0/GLSL_ES_Specification_3.00.pdf),
vertex shader inputs and `gl_VertexID` / `gl_InstanceID`; [OpenGL ES 3.0 specification](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.withchanges.pdf),
integer vertex attribute fetch and instanced drawing. [Android vertex data guidance](https://developer.android.com/games/optimize/vertex-data-management)
illustrates why packed data can save payload, not why every GPU/driver will
run an instanced shader faster. Our original code and exact tests, not copied
implementation or any protected game assets.

## Exact gates

- `verify-packed.rs`: 582 actual checked MCC1 Owner3D sections (including all
  392 sections of one maximal radius3,height8 frame, signed/far ±30M X/Z and
  Y-layer extremes). Independent global `block_cell` classification and float
  oracle: **3,897,774 ordered f32 vertices** each original/B/C, exact all six
  position/color float bit patterns, 649,629 known faces, 73,235 deferred faces,
  41,520 unsupported cells. All 1,865 malformed records rejected; stale and
  foreign owner/registry, exact vertex cap, real vertical neighbor mutation,
  pending transition invisibility then stale rejection verified.
- `verify-compact-gles.rs`: actual surfaceless Mesa llvmpipe LLVM 19.1.7 (256-bit)
  160×120 RGBA8 + helper's quantized D24 readback, **54 frames / 1,036,800 pixels
  per path**. 44 compare independent flattened oracle too; ten large radius3
  frames compare original streaming full-float diagnostic without allocating
  a full flattened renderer mesh. 30 nonempty views, all five camera types,
  checker/dense/empty/unsupported, signed extremes, full 392 sections, real
  vertical seam edit produced 63 exact visible amber pixels, pending stage and
  committed rebase. Reject wrong EGL, stale anchor, foreign registry, invalid
  matrix and too-small section/vertex caps. Real primitive ordering and depth
  equality at this renderer/format/scene set; not a proof on every GLES driver.
- Android arm64-v8a native link with Rust 1.97, NDK r27c API29, original checked
  owner/packed builder plus both actual GLES programs: private compile-probe
  exports one symbol and imports `glVertexAttribIPointer`, `glVertexAttribDivisor`,
  `glDrawArraysInstanced`, `glUniform3fv` etc; four PT_LOAD aligned 0x4000.
  SHA256 `2198bf63a7a66a667349fd2579be399dcdb96cb7943f5de5b36648011310c7c0`.
  This is a cross-link artifact, not execution or shipped library.

## Bounded memory and work (bytes, not driver RSS)

Same explicit maximum 147,456 expanded vertices per section; for C it is at
most floor(limit/6) face records. Each renderer holds only one section output
Vec and one current logical VBO (no retained full-window geometry, no second
engine). The maximum allowed raw backing of each is:

| output | bytes/face | CPU Vec bound | logical active VBO bound | total logical old + next upload bound |
|---|---:|---:|---:|---:|
| A float24 | 144 | 3,538,944 | 3,538,944 | 7,077,888 |
| B vertex4 | 24 | 589,824 | 589,824 | 1,179,648 |
| C face4 | 4 | 98,304 | 98,304 | 196,608 |

Growth uses bounded reserve with checked capacity; a Vec reallocation could
transiently coexist with its former buffer (conservative ≤2× its respective
bound), not a physical process limit. Existing CPU Palette contains exact
576 numeric color bytes for all paths; B/C additionally send 576 uniform-source
bytes once to GL, retain 32 identity bytes, and embed six 32-bit corner-word
constants in source for C. No extra expanded CPU staging. Shader program/code,
VAO and object/allocator overhead, uniform component padding, unknown GPU
allocations and multiple deferred driver buffer stores are excluded. Actual
GPU memory and physical bandwidth cannot be inferred from logical GL calls.
Old+next logical upload quantity is exact previous nonempty store payload plus
next (baseline derived from the exact sequence of per-section face counts;
B/C tracked directly); it is not measured GPU peak or guarantee that old
stores release promptly. Independent QA's owner budget counts section payloads,
not this scratch/GPU scope. An integrated policy would reserve both explicitly
before rendering; no combined process-RSS guarantee.

At radius3,height1 checker (49 real sections, 585,984 visible faces and
3,515,904 expanded vertices, same 49 draws, same exact geometry):

| metric | A | B | C |
|---|---:|---:|---:|
| warm CPU scratch capacity | 3,145,728 | 524,288 | 65,536 |
| payload uploaded per frame | 84,381,696 | 14,063,616 | 2,343,936 |
| final logical VBO | 1,695,744 | 282,624 | 47,104 |
| observed old+incoming logical upload | 3,465,216 | 577,536 | 96,256 |

The uniform source adds 576 bytes once in B/C. Payload reduction B exactly
83.33%, C exactly 97.22% (6×/36×), not a claim about actual DRAM transactions,
power, thermal behavior, frame time or total process memory. At full radius3,
height8 sparse (392 sections), exact upload 32,656,176→5,442,696→907,116 bytes,
CPU scratch capacity 196,608→32,768→4,096. B/C use compact actual vertex or face
records, not a fake compression estimate. Empty all paths upload zero and issue
zero geometry draws. All preflight and comparison scratch arrays/renderer
instances in verification/bench coexist only to compare variants; report per
arm backing rather than their sum as a production allocation.

## Host benchmark results: no default

Dot cloud Linux x86_64; Rust `-Copt-level=3 -Ccodegen-units=1`; logical CPU6 then
7 affinity (Mesa software worker threads inherit affinity, topology/physical
core independence not assumed). No physical ARM/GPU run. Synthetic same actual
Owner3D section shapes, full radius3; h8 for empty/sparse, h2 vertical, h1 dense
and checker. Fixed live signatures, no reuse cache in any path. The pure mesh
bench uses 12 balanced triplets per case/affinity (all six permutations twice).
GLES uses six balanced triplets per case/affinity, same 160×120 perspective
route, clears/draws/uploads every frame, `glFinish` inside timed region, actual
RGBA8/D24 recheck after every arm outside timing. Each beam runs the same number
of frames/sections and output faces; warm capacities and palette uniform.
Results: 180 total balanced triplets, 540 raw arm samples. `cpu_ns` is current
thread CPU (not total Mesa multi-thread CPU), `wall_ns` completed time including
software rendering in GLES, or entire traversal in pure mesh. Percentage is
median per paired `(candidate/A−1)` not ratio of independent medians. Negative
is faster. Raw points retain absolute times, 6/12 counts and min/max pair range.

| case | mesh B CPU6/7 | mesh C CPU6/7 | completed GLES B CPU6/7 (wall) | completed GLES C CPU6/7 (wall) |
|---|---:|---:|---:|---:|
| empty | -2.6% / +14.9% | +20.3% / +30.3% | +1.5% / -30.7% | +48.4% / -8.6% |
| sparse | -10.6% / +0.7% | -14.9% / -24.3% | -6.1% / -8.1% | +52.1% / +42.3% |
| vertical | +9.9% / +8.5% | +1.8% / +13.4% | -14.3% / -5.3% | +35.7% / +59.6% |
| dense | +2.5% / +5.2% | +5.9% / +10.4% | -2.9% / -1.4% | +48.0% / +31.8% |
| checker | -6.6% / -11.3% | -43.6% / -50.4% | -3.6% / -15.4% | +55.6% / +40.1% |

C makes checker geometry generation 43–50% faster (24/24 paired wins) but
completed same-output Mesa frames **40–56% slower**, main thread CPU +52–69%,
and sparse +42–52% completed. Extra vertex shader reconstruction and instanced
path/driver cost can outweigh reduced payload; individual contributions were
not isolated. Reject C as a general render path. B saves 6× exact upload and
all nonempty completed medians favor B but mixed individual pair tails (checker
CPU7 wall max pair +149.11%, dense only 3/6 wins each affinity), and pure mesh
regressions on dense/vertical. The host is shared; no P99, no physical bandwidth
or per-watt/temperature claim. Retain B as an optional follow-up candidate with
same-device ARM64 tests; do not auto-select B from these results or adopt C.

Reproduce in fresh directories (tools pinned/available separately):

```sh
RUSTC=/path/to/rustc CPU=6 ./run.sh /tmp/new-compact6
RUSTC=/path/to/rustc CPU=7 ./run.sh /tmp/new-compact7
# Copy each mesh.csv/gles.csv to matching results/<kind>-cpu<id>.csv.
python3 summarize.py results > results/summary.csv
RUSTC=/path/to/rustc NDK_LLVM=/path/to/ndk/llvm/bin ./run-arm.sh /tmp/new-arm
```

No source in frozen streaming or 0.18 is modified. The actual 3D controller's
anchor is min X/Z while this mesh study anchors at midpoint; any future joint
controller/mesh proof needs explicit integer displacement, not guessed floats.
