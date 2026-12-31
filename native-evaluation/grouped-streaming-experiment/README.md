# Fixed global draw groups: rejected host candidate

**Do not enable. Isolated source-only experiment; existing section-local
renderer and production Android APK are unchanged.**

An original grouping experiment motivated by the general driver submission
and geometry granularity tradeoff described in Arm's Mali rendering guidance.
This uses the same original signed `Session` and exact cube mesher as
`../streaming-playable-host`; no new gameplay engine or game assets. It
tests globally aligned runs of 2 or 4 consecutive Z sections within each X row
using Euclidean division (including negative coordinates), one VBO per
nonempty run and a shared GLES3 shader. The two widths are alternatives,
not combined. Active partial groups are allowed; group keys and iteration
are checked for radius0..3 and valid signed resident bounds. Draw order is
exact X then Z, and exact original vertices/culling/face color are unchanged.
The group-local integer offset (0..48) is exactly representable as f32
and added to section-local float vertices; the signed frame-relative
group origin is computed as checked integer subtraction before conversion
and applied in the shader.
No distant global f32 arithmetic.

Every group signature includes the complete ordered optional member section
signatures, including exact center/neighbor stamps and registry policy. When
a member's geometry or neighbor state changes, rebuild the whole group.
When window membership within an aligned group changes, the group is
invalidated even if some members remain unchanged. Groups are derived only;
the renderer cannot mutate the resident owner. Unknown/unsupported faces
are deferred as before. Low/zero-cache streams all required groups, and
limits/GL errors return failure rather than report successful partial frames.

Same EGL resource ownership restrictions as section renderer: object is
!Send and bound to current display/context. Caller must abandon it and
construct a new object when the EGL generation is lost or destroyed, even
if handles recycle; no Drop GL. Logical GPU bytes are not physical driver
allocations, PSS, or VRAM. No new synchronization assumption or async reuse.
The candidate retains one bounded section scratch and one additional bounded
group scratch; width4 can have up to 4×147456×24 bytes in group scratch or
transient resource, a worse peak bound than the section renderer. For the
25-section benchmark, reserve at most15/10 group entries (width2/4) and
4MiB cached logical vertex payload. No full-world mesh is retained in the
candidate; QA-only independent flat mesh provides the reference.

## Host correctness
- 19 camera/edit/seam/rebase/far teleport poses, each checked against the
  independent flat renderer across all three paths (section, group2, group4):
  1,094,400 exact RGBA8 and sampled quantized D24 pixel comparisons.
  1,553,964 ordered vertex comparisons from grouped local geometry with
  exact transforms. Also zero-cache both widths, invalid tiny group capacity,
  invalid extreme signed center/radius, wrong EGL context and restoration.
- Original 25 draws/frame become 15/10 width2/width4 on synthetic terrain.
  In amber placement, section rebuild 5→8/11 and upload190224→305712/419040B.
  Stable all 25 section hits and zero uploads for all widths.
- Retained GPU vertex payload unchanged, 1,152,000B at far pose. At that
  pose section scratch49152B and cache metadata8400B, width2 scratch196608B
  and metadata18960B, width4 scratch348672B and metadata12640B. These
  allocated capacity/backing bytes exclude driver resources or process PSS.
  The smaller width2/4 metadata reservations are bounded upper counts for
  the tested 5×5 active window, including partially aligned groups.

## Measured host experiment
```sh
export RUSTC=/path/to/rustc
./run.sh /tmp/group-verify
CPU=6 ./run-bench.sh /tmp/group-bench6 >/tmp/bench6.csv
CPU=7 ./run-bench.sh /tmp/group-bench7 >/tmp/bench7.csv
python3 summarize.py /tmp/bench6.csv /tmp/bench7.csv
```
Rust1.97, x86_64 surfaceless Mesa llvmpipe RGBA8/D24 160×120, two software
raster workers, shader cache disabled. Warm paths with 12 balanced alternating
AB/BA pairs for each width ×5 workloads ×2 affinities =240 pairs.
Each sample includes actual same controller route, draw and `glFinish`
per frame (eight stable/edit/seam frames or four window shifts), excludes
setup and final readback. A = existing section renderer and B = group2 or
group4. Final exact digest includes pixels, raw world and pose. Thread CPU
is caller thread only; wall and batch tails include software rendering and
cloud contention. Batch p90 is nearest rank of per-sample means, **not**
actual per-frame P90/P99. Raw data, work/digest invariant check, exact
source hashes and reproducible summary are stored in `results/`.

| Group width | Workload | CPU6 paired thread CPU | CPU7 paired thread CPU | CPU6 wall | CPU7 wall |
|---|---|---:|---:|---:|---:|
| group2 | stable | +21.5% | +17.9% | +17.4% | +19.6% |
| group2 | edit | +32.2% | +18.7% | +17.5% | +16.1% |
| group2 | seam | +22.8% | +21.8% | +3.9% | +3.0% |
| group2 | shift_x | +18.0% | +12.5% | +16.5% | +1.5% |
| group2 | shift_z | +47.7% | +60.8% | +36.5% | +33.9% |
| group4 | stable | +14.1% | +28.6% | +7.4% | +11.8% |
| group4 | edit | +34.2% | +15.0% | +30.5% | +12.6% |
| group4 | seam | +14.5% | +8.2% | +18.1% | +0.8% |
| group4 | shift_x | +32.8% | +46.7% | +39.6% | +45.7% |
| group4 | shift_z | +53.5% | +80.1% | +40.0% | +32.5% |

Grouping cuts draw calls by 40%/60%, but adds retained scratch, amplifies
dirty edits and Z-axis shift rebuilds (60→100 over four shifts), and did
not show a robust host CPU/wall advantage. Keep section-local renderer as
the default experimental path. No claim about real Android GPU batching
performance: driver CPU, GPU pipeline, power, sustained frame times and
thermal behavior need measurements on actual devices. The larger group
peak storage bound also opposes our low-memory goal. No Android package,
ARM benchmark, or production patch was made for this rejected candidate.
