# Resident typed-u16 mesh cache and exact seam adapter

Original isolated source integration of the
[bounded section payload owner](../section-payload-owner/README.md)
and existing [typed-section mesh](../typed-section-mesh/README.md) /
[section view](../section-view/README.md) geometry. Not another engine,
GPU draw path, terrain generator, shader/texture pack, mod implementation,
gameplay or APK integration. No real world/raw game assets included.
Single y layer only.

## Exact typed-state geometry

Owner's immutable hot view is actual registry-bound u16 cells. The
existing v1 opaque-cube geometry is intentionally limited, so **explicit**
supported code whitelist is raw0..2 (three exact air states, no surfaces),
3..6 (stone/dirt/sand/emerald full opaque cube), 9..11 (oak log axis
variants, abstract side vs end face role). Other v1, v2 and extension raw
values reject as unsupported where consulted, retaining raw u16 exact
local coordinates, never narrowed/clamped to v1 or treated as air.
No actual material rendering, transparency, lighting, shapes, block
behavior or Minecraft compatibility inference.

Adapter prevalidates all center cells and needed horizontal face halo
cells opposite an occupied center face. Only consulted supported values
converted exactly to v1 StateId; fixed center and four horizontal
scratch arrays. Halo values unrelated to any center occupied face are
not sampled, including unsupported neighbor interior. Padding of unused
halo array locations is strictly internal and never sampled by the
existing builder. A uniform relevant halo can be represented as a
face-local uniform view; no assertion about neighbor interior.
Uniform empty center returns no geometry without touching neighbors.
Absent/outside-domain horizontal and vertical (+Y/-Y, unmodeled in
one layer) neighbors remain unknown; existing builder sets deferred
owned face bits and emits no geometry across unknown boundary. Known
air exposes, known supported opaque occludes, unsupported relevant
halo rejects. Existing unit or deterministic greedy builder is used
unchanged, mode fixed per Pipeline, no default greedy switch.

Pre-count exact visible oriented unit faces: positive-axis internal
solid/air interfaces counted once and known horizontal halo air faces
counted on own occupied side. This bounds actual unit output and greedy
output cannot exceed it. If unit bound exceeds configured scratch cap
(including conservative greedy rejection even if merged might fit),
fail before builder. Fixed preallocated reusable scratch mesh capacity
max 24,576 quads, five 4096×u8 adapter arrays, deferred192 bytes.
No per-build scratch growth for this pinned geometry contract.

## Cache invariants and limits

Per-section cache signature includes exact center owner instance/key/
generation/revision and all six neighbor optional stamps (vertical
missing). Presence changes itself part of signature, so loaded air is
not mistaken for absent. Conservative: even irrelevant neighbor
interior revision invalidates adjacent mesh; no boundary-specific
revision optimization claimed. Ring indexed by Euclidean modulo at
fixed radius0..31, owner resident count/shape validated. Before any
public request, if owner instance or metadata epoch changed, scan
cached signatures and drop invalid derived geometry. Dirty edge edit,
load/unload neighbor, leaving/reentry fresh generation invalidate
correctly; same-instance pin/save-only epoch can keep mesh if signatures
unchanged. Different owner same center/generation invalidates because
instance unique. Stale invalid entries may remain until next request
but cannot be returned. Returned MeshRef has lifetime tied to both
immutable owner and mutable pipeline borrow, preventing owner edit
while that borrow remains live; external copied geometry/GPU caches
must independently invalidate and are not implemented here.

Cache-only get builds on miss, retains exact Box<[Quad]> length and
deferred mask; stale derived entry dropped before rebuild. A legitimate
valid retained entry is not automatically evicted: if budget cannot
fit new mesh CacheBudget reject, direct exact rebuild API available
to caller (direct uses same scratch, doesn't retain output). Unsupported
or scratch-budget failure never returns old geometry. No owner payload
mutation, dirty flag acknowledgement, save or disk action by mesh.

Cache cap includes fixed slot backing (signature/deferred/pointer/etc.)
plus retained boxed quad bytes, independently configured ≤32 MiB;
no growing maps, no accumulating stale generations. Scratch cap
separate max quads ≤24,576 and fixed adapter arrays. Logical reported
capacity excludes allocator rounding, owner payload storage (reported
separately), registry, stack/inline metadata beyond selected backing,
GPU/player memory, OS/RSS and any copies caller retains externally.
No process OOM or physical memory guarantee. Budget checks before
bounded allocations only; source-pinned builder face proof, not
allocator failure recovery. No new game engine.

## Correctness

22 Rust tests (4 resident-mesh tests +18 imported registry/residency/
payload/codec tests). Independent raw owner u16 oracle enumerates
per-cell six directions without v1 adapter, expands each actual unit/
greedy quad to exact oriented unit faces, checks exact state and
material role, duplicate absence and deferred masks. Tests across 7
moving windows, exact direct cached geometry bytes, loaded-air vs
missing transitions, different owner same center generation, seam
edit both sides, supported opaque/logs, relevant extension code256
and water72 reject, irrelevant unsupported neighbor interior accepted
only when not consulted, scratch/cache cap reject with owner unchanged
and stale entry absent. Further independent review:396 cache/shift/edit
geometries,1,180,853 unit faces and exact winding/deferred mask,
unsupported high halo and owner identity/capacity. No silent dirty
acknowledgement. ARM64 Android object compiled, including
monomorphized probe path; **not executed on ARM hardware**.

## Matched host experiment (no rendering)

Pinned x86_64 Linux Rust1.97, 12 alternating AB/BA pairs each. A direct
existing unit builder via same adapter/scratch vs B cached same exact
unit geometry. Actual checked MCC1 resident hot owner movement
included; seam edit workload updates two actual face-adjacent cells
alternating air/stone with checked stamp, does not save/evict dirty.
Request every resident mesh each cycle (no frustum/culling); prewarm
initial window both paths outside measurement. Same synthetic shapes,
aggregate natural air/other mixture proportions inspired fixtures
only; use original supported cube IDs and unrelated synthesized positions.
No raw natural data, not representative of a complete Minecraft world.
Input encoded synthetic blobs prepared outside timing. Mesh requests,
loads, total quads/deferred and read digest equal across all pairs,
full final output digest equal; independent oracle checks complete
geometry across every tested transition separately.

[Raw paired](results/host-paired.csv) and [summary](results/summary.json).

| Workload | Timed requests | B hits | Paired wall B/A | Wins/12 |
| --- | ---: | ---: | ---: | ---: |
| Stationary r2 | 2000 | 2000 | -99.91% | 12 |
| Small shift r1 | 720 | 0 | -1.21% | 7 |
| High-overlap shift r3 | 1960 | 1120 | -60.80% | 12 |
| Seam edit r3 | 2940 | 2460 | -84.43% | 12 |
| Teleport r2 | 750 | 0 | +1.66% | 6 |

Stationary baseline intentionally rebuilds unchanged meshes; cache hit
improvement is not a whole-game/frame-rate percentage. Small window
shift changes all retained signatures (no effective reuse), teleport
no reuse, both allocate retained geometry for no reliable benefit.
High reuse only as optional candidate; **reject universal cache
default**. Direct fallback when no reuse or budget cap desired.

Selected logical owner hot bytes r1 73,728; r2 204,800; r3 401,408
same both paths. Both have fixed scratch217,280 bytes in this probe.
Cache final backing A/B r1 small shift 4,320/104,696 B; r2 stationary
12,000/314,720 B; r3 overlap and seam 23,520/751,128 B; r2 teleport
12,000/310,992 B. Peak reported separately in raw. Cache increases
memory to avoid CPU rebuilds; no memory savings or physical GPU/RSS
claim. Coarse 100 Hz thread CPU may quantize short stationary cache
time to zero; wall primary. Real renderer must evaluate matched device,
quality/world and thermal/P99 under full engine, not sum percentages.

## Reproduce offline

    rustc --edition=2021 -O -Dwarnings --test pipeline.rs -o /tmp/resident-mesh-tests
    /tmp/resident-mesh-tests
    rustc --edition=2021 -O -Dwarnings host_probe.rs -o /tmp/resident-mesh-probe
    taskset -c <allowed-cpu> /tmp/resident-mesh-probe >/tmp/resident-mesh-pairs.csv
    rustc --edition=2021 -O -Dwarnings --target aarch64-linux-android --emit=obj host_probe.rs -o /tmp/resident-mesh-probe-aarch64.o

[Source input hashes](results/source-inputs.sha256) pin this
integrated builder. No game files, compiled objects or actual mesh
outputs included.

See [ADAPTIVE.md](ADAPTIVE.md) for the optional exact two-touch, byte-capped LRU experiment (separate policy and evidence; no default change).
