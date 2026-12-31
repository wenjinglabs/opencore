# Bounded shared tiles with copy-on-write: storage-only study

**Isolated optional algorithm experiment**, not a new residency owner,
engine or APK. Existing dense Owner, uniform-section-owner and active
streaming controller are unchanged. The original contiguous typed u16
dense representation remains the fallback; no automatic conversion or
default selection. Source inputs are actual immutable validated MCC1
snapshots of synthetic original states. No game code/assets, disk,
network, rendering or implied Minecraft gameplay.

## Candidate

A fixed batch of lexicographically unique source origins, one immutable
registry instance, local section ordinal indexing. The same 4096 u16
state IDs/revision/dirty data as contiguous dense and whole-uniform
baselines. Divide each section into P=256/1024/4096 cells and 16/4/1 stable
u32 page indices per section. Every page is a checked owned
`Box<[u16;P]>`. Use a bounded sorted raw-ID intern table to share equal
**uniform** pages during activation; no raw hash collision or
cross-registry reinterpretation. A width0 already validated
ColdSection supplies its exact known raw code, not untrusted bytes.
For nonuniform source decode once into fixed 8192-byte stack scratch and
check each tile's uniformity. Canonical dense fallback uses one
contiguous `Box<[u16;4096]>` per section; whole-uniform baseline uses
one inline raw value or whole dense array.

Scalar tile lookup: checked section and local index, page ordinal,
actual page array index and offset. Same read path for all present
cells (no uniform/dense enum branch). Additional page pointer/index
access may be slower; no unsafe pointers. Missing section/invalid
index returns unavailable None, distinct from known raw0. No
gameplay/air/shape interpretation.

- Edit code validated against the exact immutable registry instance.
  Bounds and current local revision checked; no-op does not allocate
  or advance revision. No foreign raw code or unchecked mutable array.
- Shared page (`refs>1`) first differing edit reserves new page count
  and P*2 bytes, allocates/copies only that page, then infallibly
  publishes new page index and decrement original reference and sets
  revision/dirty. Unique page edits in place; if it was interned,
  remove its exact table entry first. All fallible checks precede
  publish; cap or overflow refusal leaves cells/refcounts/index/
  revision/dirty unchanged. No actual stamp-based Owner authorization,
  persistence, eviction or async activity in this fixed-batch model.
- No implicit compaction, re-interning, reclamation, or page merging
  after edit. Since a shared split leaves at least one old ref, no
  orphaned page: total page count monotonically increases to at most
  sections*tiles. Unique edited pages retain their slot. On new
  distinct uniform key after table limit, allocate unique page only
  if total page/byte cap permits. No unbounded metadata growth.
- Constructor prechecks exact registry fingerprints, source order,
  fixed shapes, source count <=4096, and requested page/vector/metadata
  caps. Failed load yields no externally accessible partial store.
  Preallocate bounded page-info, section-index and intern Vec capacities,
  but actual page arrays allocated only as used. Explicit
  max_payload_bytes/max_pages/max_metadata_bytes/max_intern_entries.
  Copy-out gives all 4096 exact raw values; no hidden material conversion.

The cap tracks page array backing and exact fixed vector metadata
capacities, with separate 8192-byte maximum input decode stack scratch.
No per-page refcount atomic overhead; ownership within one mutable store.
Excludes caller's source snapshots, registry, stack/codec scratch
(other than reported maximum), allocator overhead and physical RSS/GPU.
For a long-lived streaming owner, section unload, pool/page reuse,
signed key/neighbor/stamp generation and staged old+incoming cap rules
still need separate integration. This fixed batch is intentionally not
the implementation of that policy.

## Correctness and reproduction

```sh
rustc --edition=2024 -O --test store.rs -o /tmp/tiled-hot-tests
/tmp/tiled-hot-tests --test-threads=1
rustc --edition=2024 -O probe.rs -o /tmp/tiled-hot-probe
taskset -c 6 /tmp/tiled-hot-probe > results/host6.csv
taskset -c 5 /tmp/tiled-hot-probe > results/host5.csv
python3 summarize.py
rustc --edition=2024 -O --target aarch64-linux-android --emit=obj probe.rs -o /tmp/tiled-hot-arm.o
```

9 Rust tests PASS (5 reused codec/registry tests and 4 new). New directed
tests for exact refs/intern uniqueness, shared-page copy isolation,
no-op, last-reference unique edit, no compaction, explicit page/byte/
metadata cap, foreign registry, invalid address, max-revision overflow,
intern-table-full unique fallback and duplicate origins. 180,000 random
edits over three tile sizes against independently decoded raw-array
and revision oracle, whole-uniform and canonical dense, with all
resident cells copied/checked every 1000 edits, exact final codec
encode and independent page refcount reconstruction. ARM64 Android
object compiled only; not linked or executed on a device.

## Workloads

Shared [workload shape](../workload-shape/profile.rs) independently
generated restart cardinality/dominant-count marginals (216 sections,
135 uniform, 81 mixed), same per-section value multisets in two
synthetic spatial variants: shuffled (less tile locality), run-grouped
(illustrative strong locality, **not** actual correlation). Original
synthetic extension IDs 256..290, not Minecraft raw state mapping.
Source as already validated immutable MCC1, source file parse/load
outside timed region, activation timing includes load/decode and
identical prevalidated code setup. Same full admitted dense byte cap,
metadata max 2 MiB and 64 interning entries subject to page count.
Tight cap tests separate; in the timed experiment all paths can complete.

Six matched workloads: activation; 1,048,576 arbitrary global scalar
reads (5% unavailable); first differing edit to each of 135 uniform
sections; those sparse edits interleaved with 512 random reads each;
192 local mixed sites, 24 writes each with both nearby and global
reads; 16,384 broad edits plus eight random reads per edit. All data,
revision/dirty, operations, read/miss/change/no-op and rolling digests
checked against independent array oracle; exact final all 884,736
state values per run. Equal warm-up on read/edit workloads. Final
memory, payload copies and exact logical copy bytes measured; no actual
frames, render/IO/battery stats.

Ten balanced five-path orders per layout/case on each of CPU6 and CPU5,
**1,200 timed runs**. CPU thread time and wall. Percentages are paired
medians; p95 nearest rank of 10 is the worst observed ratio, very noisy
in this concurrent cloud environment. Full raw outcomes retained,
including adverse tails; no inference of device performance.

## Results: promotion penalty reduced, read path promising, broad edits reject default

For the independently shuffled synthetic profile, the initial 216-section
array backing and post-first-edit backing are:

| Representation | Initial payload | Fixed metadata | After 135 first edits | Bytes physically initialized/copied on those edits |
|---|---:|---:|---:|---:|
| Dense | 1769472 B | 6912 B | 1769472 B | 0 |
| Whole uniform | 663552 B | 8640 B | 1769472 B | 1105920 B |
| Tile256 | 663552 B | 74816 B | 732672 B | **69120 B** |
| Tile1024 | 665600 B | 22976 B | 942080 B | 276480 B |
| Tile4096 | 671744 B | 10880 B | 1769472 B | 1097728 B |

Tile256 copies **93.75% fewer bytes** than whole-section uniform on
the same first differing edits, preserving most memory savings even
after each initially uniform section changes once. It is still not
as cheap as a preexisting dense store edit. Shuffled first edit
complete-loop median CPU per operation (dense / whole-uniform /
tile256): CPU6 11.58 / 451.65 / 52.82 ns, CPU5 14.74 / 544.30 /
60.60 ns. Paired tile256 vs whole-uniform **−88.65% / −88.18%**,
all 10/10 per affinity, worst observed ratios still −86.79% / −83.08%.
Run-grouped tile256 first edits similarly −89.61% / −90.77%, all
10/10. The 512-byte tile split specifically removes the costly full
8 KiB first edit allocation/fill, not the need for some copy or
allocation. Metadata estimates above include full reserved page-record
capacity; the larger count of small pages has real overhead.

Shuffled arbitrary global reads show the original whole-uniform branch
penalty (paired CPU6/CPU5 +30.28%/+4.98% vs dense, noisy). Median
paired deltas against dense:

| Case | Tile256 CPU6/5 | Tile1024 CPU6/5 | Tile4096 CPU6/5 |
|---|---:|---:|---:|
| Shuffled global random | −6.2% / +0.8% | −10.5% / −17.0% | −16.8% / −27.1% |
| Shuffled first edit | +358.7% / +319.7% | +808.9% / +939.4% | +2727.2% / +2680.6% |
| Shuffled sparse mix | +47.4% / −35.7% | +3.0% / −7.3% | +14.3% / +12.4% |
| Shuffled local mixed | −28.0% / +19.5% | −29.8% / −32.0% | −23.6% / +2.7% |
| Shuffled broad mixed | +17.3% / +93.4% | −4.1% / +185.6% | +12.5% / +98.6% |
| Grouped global random | −22.0% / −44.0% | −25.8% / −36.7% | −26.4% / −20.2% |
| Grouped local mixed | −17.3% / −73.1% | −27.7% / −53.6% | −32.4% / −51.3% |
| Grouped broad mixed | +57.2% / +104.7% | +33.4% / +87.5% | +37.7% / +26.3% |

Compared with whole-uniform, shuffled random tile1024 improves paired
CPU −25.89% / −25.5% (8/10 each) and tile4096 −33.58% / −39.0%
(9/10 each); tails are not robust. Grouped tile1024 random −46.34% /
−49.9% all 10/10 each and worst still −28.7% / −38.1% relative to
whole-uniform, but the grouped artificial spatial layout contains
substantially more shareable pages and is only a locality control.
It is not evidence of actual Minecraft tile distribution. On grouped
initial source, tile256 backing 213504 B vs whole663552; after first
edits 282624 B vs whole1769472. Shuffled local mixed tile256 still
retains 747008 B vs whole1433600, tile1024 958464 B. For broad random
editing almost all pages split (shuffled tile256 1758208 B plus
metadata; tile1024 and tile4096 fully dense 1769472 B), and timing
regressions can be severe. Allocation/activation, local/mixed and
most random cases have outlier losing pairs and very large worst
ratios; no stable advantage inferred solely from a median.

**Decision:** preserve canonical dense fallback and do not set a
universal default. Tile256 is a promising optional memory-pressure
candidate for sparse edits (robustly shrinks the whole-uniform
promotion penalty while leaving most homogeneous data shared).
Tile1024/4096 are possible read-heavy options for branchless
access; 1024 has a more moderate metadata/copy tradeoff. These
tradeoffs warrant further residency integration and real device
measurement before selection, not a production policy. Broad
edits or already-dense active sections should keep dense storage.
No performance extrapolation to frame rates, phone thermal or
Minecraft mod compatibility.

Full reproducible raw and summary: [results](results). Record
all losses and noisy tails, do not sum unrelated deltas or
select only favorable layout. This package contains no compiled
objects or private/game-world data.
