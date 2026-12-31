# Exact six-neighbor 3D section mesh and diagnostic GLES renderer

**Isolated source study only.** Uses actual checked original
signed 3D PayloadOwner from section-payload-owner-3d and its
pinned planner/registry/MCC1 codec. Existing one-Y-layer 0.17/
0.18 gameplay, renderer, UI and world formats remain unchanged.
No gameplay controller, physics, terrain streaming UI, new game,
Minecraft assets/client/world import or Java mod compatibility claim.
All fixtures authored synthetic original approved cube states.

## Exact committed six-neighbor data and origin

prepare.py verifies actual owner extension/generator, original
world Vertex, exact shared cube face/color constants, original
shader/EGL helper and original material-name source SHA pins.
Calls the existing 3D owner generator (which validates its own
planner, codec/CRC, registry/SHA inputs) into a fresh build tree.
No forked owner or hidden source mutations. Eight exact approved
original material lines and color rules, amber original approval,
same face order/brightness/winding. Other present raw states
(including builtin Minecraft air, not original air) deliberately
unsupported, never mapped to an approved solid/air.

Actual immutable owner frame comprises signed Key{x,y,z},
horizontal r0..3, vertical h1..8, up to392 sections, signed x/z
origins ±30,000,000 and y-section band −64..63 per owner policy.
Build fetches center and six adjacent committed views (X±,Y±,Z±)
with exact full Entry stamps (owner ID, key, generation, payload
and metadata revision etc.), registry fingerprint and exact
checked origin key×16. All views are actual current Owner reads,
no caller-provided payload pointer. A neighbor outside Frame is
missing/unknown, a missing committed interior is invariant error.
Pending staged cells never exposed. No cross-owner/stale/registry
coercion. Caller can ask for exact current signature, then build
using it; full current center+all6 Option<Entry> and policy must
equal expected before any geometry. Wrong/stale signature/owner/
registry/cap failure clears output and refuses. Full metadata-only
change is conservatively stale too, no guessed payload equivalence.

Each approved solid center cell emits a face only against **known
approved original air**. Other approved opaque cube hides face;
unsupported/missing neighbor defers instead of fabricating exposed
space. Center unsupported cells counted but not rendered. Exact
same semantics on vertical and horizontal seams. Six vertices
per face, same local f32 XYZ integer 0..16, same shaded f32 RGB,
no greedy merges, quality reduction, removed known faces or
quantization. Three paths share actual validated views and exact
geometry/reserve logic:

- Scalar A calculates neighbor local signed coords, range and
  Euclidean remainders per face from same immutable views.
- Indexed B uses direct linear index offsets ±1,±16,±256 and
  explicit exact opposite border index when crossing boundary.
- Classes C preclassifies exact center4096 and six256 border
  cells (missing separately encoded) into bounded 5,632 B local
  scratch, uses class index directly. No raw ID assumed to be
  air. This is optional experiment, not production/default.

Independent brute oracle uses actual global integer block_cell
of Owner for every center/neighbor lookup, separate canonical
raw classification and exact local vertex generation. It is
not the timed scalar baseline. Same cap/length/retained Vec
capacity and full ordered vertex bits and stats all paths.
Max section vertex bound147,456, geometric capacity bounded;
no successful partial result after failure.

## Local-coordinate diagnostic renderer

Anchor derived from exact signed Frame keys: X/Z midpoint of
odd horizontal window, Y lowest loaded section. Offset uses
checked integer key difference×16 then f32; local X/Z [-48,+48]
and Y [0,112] offsets, vertices up to +16. No global f32
subtraction; exact even far signed origins. Anchor bound full
Frame identity; stale anchor after shift rejected. Diagnostic
caller supplies finite local matrix; test uses orthographic
top/bottom/side/front and perspective cameras. Same original
float program with local offset uniform, one clear/depth state,
draw order exact lexicographic X/Y/Z. One reusable CPU section
scratch Vec plus one synchronous transient VBO, no whole-world
retained CPU vertices or extra owner payload, **no gameplay**
or persistence, no retained mesh cache. Max sections explicitly
cap ≤392 and scratch bound≤147456 vertices; each rendered known
section uploaded, no culling/drop for budget. Wrong context,
foreign registry, anchor/cap/GL failure error, caller must not
present partial error frame. EGL owner and !Send explicit
destroy; after loss caller must construct a new renderer, not
delete obsolete GL names into recycled context.

Logical backing: current 24 B Vertex, max observed cap131,072
=3,145,728 B; absolute scratch and transient VBO each at most
147,456×24=3,538,944 B, actual diagnostic final VBO720 B,
scratch3,145,728 B retained due checker stress. Classes extra
5,632 B local named arrays, scalar/index no such arrays.
One complete flat geometry Vec used by independent QA oracle
only, not diagnostic renderer. No RSS/PSS, physical driver
allocation/retired buffers or app peak claim. No promise that
large392-section complete draw at every frame is performant;
this is diagnostic correctness proof.

## Actual verification

- Actual 3D checked owner: **770 section builds per path** (2,310
  total), **9,848,580 ordered exact vertices per path** against
  independent brute oracle, exact f32 position/RGB, capacity,
  all stats. Known faces1,641,430, deferred353,438,
  unsupported cells495,712. Cross-Y boundary known-air
  31,058 and deferred67,748 explicitly counted. Empty/solid/
  checker/sparse/dense/unsupported/vertical distributions,
  signed negative and extreme positive/negative X/Z, y-band
  limits, shifted canonical registry IDs. Actual vertical neighbor
  edit changes full signature even with retained center; stale
  center metadata/owner/registry/cap refuses and clears; pending
  stage invisible; vertical commit retains center and changes
  adjacent signature, correct actual view. No truncated geometry.
- Actual GLES3 llvmpipe, **44 frames, 844,800 full RGBA8 and
  quantized D24 pixels** exact against independent flattened
  3D original renderer, alternating draw order. Diverse signed
  far and vertical fixtures, 20 nonempty camera scenes.
  Controlled lower gray cube at top of Y-section, upper loaded
  known air gives exposed top; actual checked placement of
  original amber at upper neighbor hides both internal faces,
  renders 63 visible amber RGB pixels; center signature stale.
  Explicit verified synthetic readback/vertical stage remains
  invisible until commit; after vertical shift missing lower
  neighbor correctly deferred, stale old anchor rejected.
  All camera top/bottom/side/front/perspective, cap, foreign
  policy/current EGL and restore tests exact. No game UI.
- ARM64 API29 actual 3D owner, mesh and diagnostic renderer
  cross-linked compile probe with real GLESv3/EGL, four PT_LOAD
  align0x4000. DSO SHA256
  32fc36b81f49d4cd50d6d87f2e920cc67475890f9ea4ce3931623fdd71f7bc76.
  Exact C string pointer cast portable ARM/host, no physical
  ARM/Android run or install.

## Paired host CPU mesh study

Actual owner, same completed signature revalidation/views,
reused Vec capacity, same ordered vertices and output stats,
all geometry construction included in timed thread CPU, wall
separate. No actual GPU render timing here. Rust1.97 optimized
codegen-units=1; 27 sections (r1/h3), two pinned independent
logical CPU6/CPU7 x86_64 shared VM, 18 balanced ABC permutations
per case each affinity (all six orders×3); **216 triplets/648
arm samples**. Warm setup, independent exact parity outside
timing. C has additional 5,632 B local arrays. Median paired
thread CPU changes versus fair scalar A:

| Shape | B indexed CPU6/CPU7 | C classes CPU6/CPU7 | C vs B CPU6/CPU7 |
|---|---:|---:|---:|
| Empty | +26.7/+10.6% | +80.9/+74.5% | +44.0/+51.1% |
| Solid | -12.2/+2.3% | -1.7/+25.7% | +9.0/+22.3% |
| Sparse | +11.1/+3.6% | +43.4/+40.3% | +37.3/+24.6% |
| Dense | -14.7/-16.0% | -18.1/-18.2% | -6.4/-3.5% |
| Checker | -0.7/+11.2% | -0.2/-3.9% | -3.5/-10.4% |
| Vertical | -8.6/-4.9% | +8.0/+27.7% | +15.0/+29.2% |

Dense absolute median per section CPU6 A369.1→B318.7→C289.2 µs,
CPU7 A372.7→B349.5→C325.7µs. C/A dense 18/18 CPU6 and15/18 CPU7
wins, but sparse/empty regress both strongly. Indexed dense
and vertical median benefit, empty/sparse regress.
Signature/owner/geometry exact all paths; no blanket speed
winner, no default selection and no inferred additive benefit.
Shared VM noisy tail reversals retained; no physical ARM/mobile
FPS/energy/thermal or frame P99 claim. Exact timings, paired
medians/wall/wins/worst in results/summary.csv.

**Decision:** keep exact 3D diagnostic mesher/renderer source for
future owner integration review, scalar reference path retained;
B/C remain measured alternative dense paths only. Do not select
a default optimization or imply gameplay now supports multiple
vertical layers. Existing one-layer production remains unchanged.
Subsequent gameplay/multi-layer cache/physics/I/O and physical
Android quality/performance require separate gates.

## Reproduce

    export RUSTC=/path/to/verified/rustc
    CPU=6 ./run.sh /tmp/mesh3-6
    CPU=7 ./run.sh /tmp/mesh3-7
    export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
    ./run-arm.sh /tmp/mesh3-arm
    python3 summarize.py results/host-cpu*.csv

Fresh generated build directory, exact inputs/source pins in
prepare.py and results/sources.txt. Raw timings/verification
logs only; no binary, protected assets, raw user world or private
data in repo.
