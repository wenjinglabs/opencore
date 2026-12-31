# Independent source review: bounded streaming work

**Decision:** trial the saturation short-circuit in a complete engine with a real trace.
The bounded top-k selector is a separate exact-output candidate where scratch pressure matters.
Keep both dispatch caps experimental: they change when real jobs run, and the strict variant
can delay a continuously eligible upper section indefinitely. None is a phone performance or
energy result.

## Source and scope

Pinned [streaming.rs](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/streaming.rs)
at historical Starling revision `97dd36553a67cbd7af3038603464f7725b9efaa0`, Git blob
`b94b9394fddea3939e47d2e20ad72496a24339f6`, SHA-256
`313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48`.
The sources used have the pinned repository MIT license, copyright (c) 2026 Ludovic Marie and the
Horizon contributors. The accompanying THIRD_PARTY_NOTICES lists specific paths with different
histories/licenses; no entry explicitly assigns these scheduler loops another license. Retain both
notices with the checked source. This is not clearance for another revision, the complete engine,
dependencies, or game assets.

| Supporting source | Git blob | SHA-256 |
|---|---|---|
| streaming/bounded.rs | 0d7b89a4a8b099d5f06f9d04e9151f0e1d512142 | 779673438578d5f4e21a0e69fa67054dee8af33cf9b2af22986d9cb487663d71 |
| streaming/dynamic_emission.rs | 8574becc67ba93c050816be39089d25aef28906a | cb685071eeb9141d46b32b0e23aaf859ca622f473de28271c467b50a5547d8fd |
| section_mask.rs | 7a0e2e52894383644164a9acacdaf39ac867de08 | 032ac5644e93255089b0a8ad5a78b2d4340b9b78d54a2807a21c5c0a498f9c4c |
| world.rs (DirtySections) | d0d31dfc472e945aad830c08b0a06084faadab06 | 9e1e9f52ba81f71c77605252ea711ca567c06516c26e36361a8d6a968f3da360 |

## Saturation short-circuit

Candidate source SHA-256 `29a14ac3f007d47158489a1f5a7afd9fcf5d6130df7804cb58eba1038d8fee31`.
Recomputed differences against the original: only the lighting/mesh room calculations were
moved, and the no-room guards were added. Baseline lines 2197–2219: gone lighting columns
are removed whether or not there is light room. With zero room, the original ordered selector
returns the empty list, so it could not call the *mutating* light_region or create a LightView.
The skipped light_region_ready helper is a read-only 3×3 walk of dynamic_pending, current
ranges, decoration and proto-presence. Do not replace light_region itself with an unconditional
early return: it is responsible for worker/light-view transitions.

The mesh changes are after missing-column pruning and out-of-view parking in lines 2263–2273.
The prior waiting-area/forced-ring restoration and the nonmeshing server branch still run.
No visible job could be issued by this original branch when room was zero. Positive room uses
the same tuple/priority, same selection and sort, same readiness and updates. The counters moved
up within each loop are fields of the singly mutated streaming state; draining done results and
updates to these fields are not concurrent within these selected loops. Evaluation no longer
builds or sorts doomed positive candidates in a zero-room pass. Still scans the dirty sets,
including collecting the mesh column snapshot, and does not shrink the retained vectors.
A CPU workload win does not imply less resident heap under previous high-water marks.

## Bound section dispatch, not total bytes

Candidate source SHA-256 `29194a9bfb1d8e6cdea62f580bf149a1d7d1b8cd6065d10d308bf5e0e72e9e42`.
The change is isolated to the job-emission loop (base lines 2305–2339). A baseline “slot”
selected a whole column, which can yield many sections. With the change each issued section
consumes one of the initial slots. The region check still precedes removal of the dirty column.
Breaking the draining iterator drops unvisited scratch candidates, **not** their world dirty
entries. The exact SectionMask iterator visits indices in ascending order; from(first_deferred)
retains that bit and every later bit. DirtySections::insert_column_mask uses bitwise union.
The loop that constructs actual jobs, advances the sequence and updates epoch maps is unchanged
for jobs that are submitted. Submission *order across later passes*, corresponding snapshots,
age until visual coverage, and possibly actual mesh outputs during play can change. Do not equate
a finite/quiescent oracle with visual equivalence at every frame.

Independent check_dispatch.py compiles the pinned selector, SectionMask, and original vs patched
dispatch control flow. Job construction is replaced by recording dispatched section keys;
available regions and dirty maps are logical surrogates. It checks against a standalone set
oracle that baseline produces the complete eligible selected-column sequence and the candidate
produces its first R entries. The unsent/issued sets conserve the original requested keys, including
region-not-ready columns, 64-bit word boundaries and empty masks. **13,312 cases** pass. It does
not test real threads, renderer, present timing, or full application integration.

**Liveness counterexample:** one always-ready column, sections 0 and 255, one free slot each pass.
Re-dirty section 0 before each dispatch. Over 64 passes section 255 is never lost, but the candidate
never emits it either. It runs on the first quiet pass. The baseline issues both on the first pass.
Thus a stable cap and equal work after quiescence can hide an unacceptable time-to-first-visible
or time-to-update regression. Also consider a far column with an endlessly changing nearer area;
nearest-only selection already risks starvation across columns. Partial dispatch can produce new
starvation *within* a column. A fair cursor/oldest-ready mechanism needs bounded storage and
unload/edit invalidation. Preserving indivisible columns while stopping between columns is another
tradeoff: the per-pass cap could then overshoot by up to the maximum sections per column minus 1.

The new bound covers the **number of new jobs issued by this section loop**, not every pending job
or payload byte. meshing has one entry per current section key; a re-dispatch replaces the latest
sequence while an older job/its 3×3 shared-view references can still exist. Done::Meshed (1869–1884)
rejects a stale sequence/missing column, enqueues valid uploads, and hands stale meshes to a free
job; being rejected need not free payloads immediately. These paths are unchanged. upload_backlog
is a caller-maintained count; newly collected local uploads and resources already in GPU staging,
running workers, delayed frees and GPU queues cannot be inferred from it. Shared Arc data must not
be charged per reference as independent bytes. Forget/release removes targeted queued column work,
retains positionless save/free jobs, and handles running work separately. A cap alone is not a
physical memory budget, cancellation barrier or guarantee that allocation succeeds.

## Column-atomic soft cap, separate alternative

The alternative (source SHA-256 `61bc73a0067a54b4584a76a9d60e0b5bffe9322862229d35998d68b665195170`)
finishes each admitted column and admits another only while a positive number of slots remains.
It does not split a column, needs no new persistent cursor or reinserted dirty suffix, and
does not perform a partial enqueue on a region lookup failure. It is *not* a strict cap: it can
issue up to R + 255 jobs for positive room R at this pin, because the last accepted mask can have
256 entries. With zero room it issues none. The independent exact-control-flow oracle verified this
third alternative in the same **13,312** cases; one R=1/256-bit input reached the upper bound exactly.
Both initial keys in the repeated-low-section scenario were issued on the first pass. Across-column
starvation and unaccounted payloads remain possible. Compared with the baseline it changes admission
timing for later columns; do not describe it as preserving every scheduling order or fixing
general starvation. Consider a section data size-weighted or time-based pressure policy separately;
headless job counts alone cannot predict GPU uploads/driver residency.

## Bounded top-k candidate scratch

Patched streaming source `1ec816a41bfc229e497633cb4558a54470b72a74af76c3c2dd95630cb69906c8`,
bounded helper `92e4bd9d3588b7abb254a900621375bf725b4e06c668f5cdd4fd506ca1c5b1ed`,
patch `3764eceedcae027aeec810359d70c79de3045b46b9d851f1164de53ea59be457`.
In each of the lighting and mesh stages, room is fixed over the candidate sweep, the scratch
vector starts empty and cutoff is reset. The candidate preserves the original complete ranking key,
including tie-break fields, not just distance. When the temporary length reaches max(32, 2R)
(saturating multiplication), it selects the Rth value and retains R smallest entries. A later
value at least the retained cutoff cannot improve the top R: R entries already compare no
larger. Retaining the old cutoff between partitions is conservative when smaller values arrive.
The final unchanged selector sorts the kept candidates. At R=0 push returns before subtracting
one. With absurdly large R that cannot be reached by an addressable vector no early partition occurs
and ordinary collection semantics remain. Equal **complete** keys can only be exchanged with an
identical tuple for the actual call-site types; not a stable-object-identity guarantee for arbitrary
custom Ord implementations. Dirty keys, readiness, waiting and submission are unchanged.

Independent check_topk.py exercises both actual candidate helpers by full tuple and multiplicity,
against stable full sort/truncate, both favorable and adverse orders, ties and saturated values:
**63,520 cases**, no mismatch. A Vec with capacity 8,192 retains that capacity after a tiny R=1
pass; the O(max(32, R)) element bound does **not** include prior high-water heap retention, geometric
reserve slack, all-column snapshot, upload output, queue payloads or other stage memory.
In this *isolated* candidate the function arguments are evaluated before push_nearest, so at zero
room it still computes readiness/distance; do not add CPU gains from the other candidate. Repeated
late winners in descending order can trigger many partitions; compare their CPU/P99 cost alongside
the memory benefit before selecting a default.

## Practical acceptance gate

Use fixed render distance, graphics, frame cap, world seed and scripted camera movement. For each
comparable device/driver, pair baseline and candidate in alternating order after equal warm-up;
separate spawn, sustained flight, dense edits, teleport, unload/re-entry and prolonged saturation.
Require equal quiescent section contents, no unexpected save/light/logic regression, and bounded
time-to-visible and age of the oldest continuously eligible dirty section. Track per-stage queue
counts and bytes by named ownership, obsolete-result rate, write-freeing backlog and time to
drain, not just submitted jobs per tick. Collect actual presented-frame intervals (including
missed/dropped frames), P95/P99, time above budget and energy per displayed frame at thermal
steady state; if display timestamps, power, GPU residency or Android PSS are unavailable, mark
them unmeasured. Avoid synchronous logging or a lock-heavy all-queue census in the frame loop:
use sampled/bounded counters and asynchronous export; compare observer-enabled and disabled
baselines. No screen-quality or view-distance cut qualifies as an optimization here.

## Reproduction

With Python 3 and rustc (tested 1.97), point the scripts to the exact pinned/prepared inputs:

    python3 check_dispatch.py BASE_STREAMING.rs SECTION_CANDIDATE.rs SECTION_MASK.rs BASE_BOUNDED.rs --soft SOFT_CANDIDATE.rs
    python3 check_topk.py CANDIDATE_BOUNDED.rs

An absolute compiler path may be supplied via --rustc. check_dispatch.out and check_topk.out are the expected outputs.
