# Uniform-or-dense hot u16 payload study

**Optional whole-section storage candidate only.** Not integrated into
actual Owner, game or APK. Original verified registry and checked MCC1
codec unchanged. For canonical width-zero immutable input, verify exact
registry fingerprint and the one validated u16 identity, retain uniform
state instead of allocating 4,096 copies. For mixed input decode directly
to owned dense u16. No hot bitpacking, air/material inference or narrowing.
A registry-pointer-bound edit code prevents numeric reinterpretation under
another registry; exact bounds/noop/current revision, explicit promotion
budget before allocation. Dense hot edits use direct stores. Explicit
cold-boundary compaction checks every cell and does not change logical
revision. No implicit repeated promotion/compaction or unacknowledged
dirty eviction. This isolated object has no disk/async/durability API.

Actual normal-world aggregate shape supplies **only** 135 uniform and 81
mixed sections. Synthetic unrelated IDs, positions and bounded palettes
are generated; this is not reconstruction of actual world, geometry or
the full measured palette histogram. Every mixed section is actual
validated immutable MCC1 decoded into ordinary u16. Compare equal width
dense u16 arrays (216×8192).

Logical retained cell backing 1,769,472→663,552 B (**−62.50%**),
metadata 5,184→6,912 B on this host (Vec capacity × object size).
Combined selected backing 1,774,656→670,464 B, −62.22%. Uniform has
zero **array** backing, not zero total memory. Registry, stack, OS,
allocator rounding/fragmentation, staging codec, GPU and external
copies not included. First different edit promotes one uniform to
dense8192B, budget precheck, old uniform ID remains inline until publish.
After all sections promoted no array saving, metadata slightly higher.

## Host correctness and timings

60,000 random edited cells (58,234 changes/1,766 no-op), 884,736 exact
final cells vs dense, equal revision. Foreign same-fingerprint but different
registry object, bounds, insufficient promotion budget and no-op refuse
or preserve exact state. Explicit compact after uniform restoration
preserves logical revision. Independent all4,211 valid max-registry
uniform load/promotion/recompact states,16,848 rejections,100k randomized
edits and4,411,392 exact copied cells. ARM64 Android object compiled,
not executed on device.

Two x86_64 host affinities Rust1.97, 12 alternating AB/BA pairs, thread
CPU paired medians relative to ordinary dense u16 A. For whole-section
view work the enum is inspected once outside the inner loop; copy benchmark
black-boxes full output buffer, not just one cell (earlier copy microprobe
allowed compiler to collapse baseline copy, rejected). No raw game-world
data, no renderer or physical frame timings.

| Work | CPU8 | CPU5 |
|---|---:|---:|
| Global random get 262,144 | +134.6% | +152.1% |
| Whole section read all values | -17.5% | -20.6% |
| Synthetic raw!=0 count with uniform shortcut | -70.8% | -77.3% |
| Whole section materialize copy/fill | -50.0% | -39.0% |
| Batched 64 local reads per section | -34.4% | -26.9% |
| Activate validated cold | -57.6% | -64.0% |
| Checked parse+activate | -19.2% | -18.5% |
| First differing edit on uniform | +35,589.7% | +26,038.2% |

Last promotion is ~1.85–1.88 us per section vs tiny dense edit7.5–8.8ns
(single existing array store with revision). Huge relative cost, absolute
small but can affect edit burst tail. Other pair tails vary, materialize
worst ratios >100% on both CPUs despite median improved. Raw!=0 count is
only an arithmetic locality proxy, **not** generalized solidity or air
(IDs1/2 also exact air states). No claims of lighting, physics, FPS or
real device memory. Global random access regresses substantially;
do not default to this representation inside active arbitrary per-cell
collision/raycast loops. Keep optional for known homogeneous sections with
whole-section borrow/cache and explicit budgeted activation before hot
edits. Need integrated mixed movement/edit measurements before selecting
any adaptive residency policy.

Raw [CPU8](results/host-final8.csv), [CPU5](results/host-final5.csv),
[activation CPU8](results/activation8.csv), [CPU5](results/activation5.csv).
Run RUSTC=... CPU=... OUT=... bash run.sh with local pinned Rust and Android
target. No network, no production engine change.
