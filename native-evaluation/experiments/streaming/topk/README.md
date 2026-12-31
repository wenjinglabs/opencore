# Bounded light/mesh candidate scratch: independent performance experiment

This is a patch against two exact MIT historical source files at
[Starling 97dd365](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0).
It is **not** the saturated-readiness or per-section admission patch, and the
positive/negative effects of separate candidates must not be added together.

When many columns are ready but few can be processed, storing every sortable
candidate before selection creates a potentially large retained vector. After
each batch of at most `max(32,2×room)` items, keep the nearest `room` by an
in-place nth partition. Cache that partition's last winner as a cutoff.
Later items that rank equal to or after the cutoff cannot improve the ordered
result, so discard them without growing the vector. Otherwise start another
batch until the next partition. At the end the original nearest-first sort
still defines the result, including the original tuple tie breakers. There is
no hash, extra heap, comparator approximation or dependency.

**Why correct:** top-k of A∪B equals top-k of top-k(A)∪B under the same total
order. A previously observed kth is an upper bound on the kth of any superset.
An equivalent incoming item can be discarded, since at least k values no
greater than it are already represented; the actual complete light/mesh
tuples have total lexicographic ordering. Cutoffs are separate locals for
light and mesh, reset each stage each update. Initial lengths are zero as in
the base stage. For k=0 there are no pushes; k near usize::MAX uses saturating
multiplication. Overflow of distance arithmetic and all capacity/worker input
validation are as in the original; this is not a fix for those.

No changes to visibility, missing-column cleanup, readiness checks, world
state, final scheduling order or number of jobs dispatched. The original
choose-k-columns policy remains (this patch does **not** bound actual
section job count). Room counts are hoisted to before the respective scan;
the source does not mutate the counts during that scan. The ready checks and
distance evaluate as before; the saturation optimization is intentionally
separate.

**What is bounded:** for fresh empty candidate vectors, the logically live
candidate count does not exceed max(32,2k) even briefly (k=0: zero).
The allocator can reserve more than that due to growth policy, and a vector
can retain capacity acquired under a larger previous budget. Nothing here
shrinks existing high-water allocations. The separate dirty-column snapshot,
ready checks, chunk data, GPU buffers, upload and worker payloads are excluded.
For randomly ordered data, the cutoff cheaply rejects many candidates;
descending/adversarial inputs repeatedly partition and can do more work
than the original one-shot selection. Small or unsaturated workloads may
not justify the extra branches.

## Reproduction and provenance

Provide the two pinned code files and root LICENSE and THIRD_PARTY_NOTICES.md
in one directory by basename; the actual source modules are not redistributed
in this package. The original path names are
`crates/horizon-client-render/src/streaming.rs` and
`crates/horizon-client-render/src/streaming/bounded.rs`.
MIT LICENSE is included; retain full applicable notices if redistributing the
covered source. No engine-wide, dependency or asset rights conclusion. This
runner downloads and executes no third-party scripts or assets.

```sh
python3 run.py /path/to/pinned-inputs --output /tmp/topk-results --pairs 13
# optional: --cpu <available CPU> --rustc /path/to/rustc --android-object
```

SHA256 hashes in run.py check original files, license, notices, patch, and
**both** patched modules before the isolated build. Bench uses the actual
unmodified or patched bounded.rs with Rust's upstream bounded-selection test,
and passes light tuples (16 B) or mesh-size tuples (48 B, equivalent [u64;4]
ordering/size to SectionMask). A full-sort oracle compares each accepted
ordered list across seed, arrivals, edge sizes, ties and duplicates. The same
synthetic inputs are fed to both policies. Parent QA separately checks actual
light/mesh stage slices and the integration call sites. No full wgpu, worker
or engine integration build is represented.

For the timing probe the vectors are warmed, reused and sorted as in the
source; 13 alternating pairs of local processes, release opt-level 3,
CLOCK_THREAD_CPUTIME_ID. The input generation is outside timed intervals.
The numbers are selected-path host CPU, *not* frame-time, GPU memory, power,
thermal or device measurements. Report retained Vec capacity bytes, not
peak allocator RSS/PSS. Per-pair raw values, environment and the exact
ordered digests are retained under results/. No automatic/default rollout
before fixed-quality and matched real-device testing.

## Observed results and decision

| Synthetic input | Base → candidate retained scratch | Paired median thread CPU |
|---|---:|---:|
| 16,384 randomly ordered mesh candidates, room 32 | 786,432 → 3,072 B | −75.78% (13/13 faster) |
| Same items, nearest first | 786,432 → 3,072 B | −84.45% (13/13) |
| Same items, farthest first | 786,432 → 3,072 B | **+101.17% (0/13)** |
| 16,384 random light candidates, room 8 | 262,144 → 512 B | −65.96% (13/13) |
| 16,384 random mesh, room 512 | 786,432 → 49,152 B | −46.35% (12/13) |
| 256 random mesh, room 32 | 12,288 → 3,072 B | +28.24% (6/13) |
| Pre-existing 32,768-element mesh reservation, room 32 | 1,572,864 → 1,572,864 B | −76.22% (13/13) |

Each version passes 10,800 full-sort oracle cases (light and mesh-size tuple
workloads) and the original bounded-selection unit test. Both variants
compile to verified AArch64 Android relocatable objects; neither runs on
Android here. Separate integration QA found exact scheduled-state parity
in 1,152 deterministic transitions; additional independent helper tests use
2,304 lists/2,091,392 pushes with no layout/order mismatch. These are separate
test suites, not simple additive performance evidence.

**Verdict: memory-pressure trial only, not default.** Forward-looking work
must count frequencies of ready/room ratios and input order in production,
include the entire candidate-building stage, and measure Android frame P99,
energy, scratch/total PSS and rollback. A shrinking-on-pressure mechanism for
old retained capacity would be a separate change, not already implemented.
