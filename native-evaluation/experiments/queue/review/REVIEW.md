# Independent source review: queued mesh epochs and payload retirement

**Decision.** The stale-mesh predicate is sound for *queue entries* at the sweep instant
in the reviewed historical code; it is not worker-side cancellation or a total memory cap.
Treat V1/V2 as isolated experiments: the useful ratio of superseded work actually
still queued versus already running is unknown. The abort variant is a narrower trial
for reducing queue-lock blocking on world exit, not a faster normal frame. The unload
variant trades extra under-lock scans/temporary slots for moving destructor work outside
that lock. Do not enable all variants based on microbenchmarks or add their effects.

## Provenance and invariants

[Starling historical pin and source](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/streaming.rs)
Git blob b94b9394fddea3939e47d2e20ad72496a24339f6, SHA-256
313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48. Rechecked
pinned [MIT LICENSE](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/LICENSE)
(blob e959a076e9fa4b8c1fcf990b2253a935da5bb5f4) and
[THIRD_PARTY_NOTICES](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/THIRD_PARTY_NOTICES.md)
(blob 41447943ece1582ebb10722ef9e9c85cb4f6fe7d); no separate notice naming these
scheduler segments. Keep both notices with source. This path check does not clear
the whole game, assets, dependencies, other upstream versions, or user modpacks.

- Base 330–362, 910–951, 1422–1449: a heap under one mutex. Lower numerical
  priority wins; lower unique insertion order breaks ties. Absolute priority and
  bias/position metadata remain unchanged for survivors; the physical layout of
  a rebuilt Rust BinaryHeap need not be identical. On reprioritization the
  existing rank_again path still uses the current geometry, stored at and bias.
  Positionless saves *and* frees ordinarily rank ahead of positional jobs.
  An aborted source polls for Save and its run call can discard any popped non-save.
  Rank polling is not job ownership: pop is the point at which an entry departs.
- Base 1036–1139, 1869–1891, 2304–2339: the coordinator increments a shared
  sequence and overwrites the latest mesh epoch for the full (x, sy, z) key.
  Only a matching latest epoch plus resident column can be accepted for upload.
  The accepted or missing-column latest result removes that key; a mismatched
  result does **not** delete the newer entry. A stale worker result travels to
  the normal free path. Work can also be finished but still owned by the
  mailbox, deferred vector, caller, or upload queue. Queued Mesh holds an
  Arc to a region and mesh settings, not an already-built output SectionMesh.
- Base 1283–1305, 1387–1417, 1942–1963, 2501–2524, 3314–3328: reload clears
  mesh epochs/timestamps and marks lit resident sections dirty; remote forget
  deletes relevant incoming keys, waiting/history and queued column work;
  the local range sweep is a distinct invalidation path. Abort only keeps Save,
  including when a Free is positionless. Stream drop still waits for relevant
  saves; registration teardown still waits for jobs in progress. These paths
  do not promise synchronous recovery of actual process memory.

## Stale-prune V1 and V2

V1 SHA-256 44a4148e65d863ec5e471b226877f9f10dd6069b929c90ce124e756a4caa1275,
V2 SHA-256 58d0d84b8782fb93ac90ad96450920d7c4d2090617fee1f467df50ec50d0b978.

At explicit reload or after a submission batch actually replaced a tracked epoch,
both retire only queued Mesh entries not matching the full key/epoch in the
coordinator's latest map. No latest entry is a stale result under the existing gate
too. A reload invalidates **all** old epochs before checking. V2 also checks after
the local unload sweep removes one or more tracked keys; no removed key means
no sweep from this hook. A sweep may remove stale meshes for *other* keys already
invalidated, which is still justified by the completion check. A pending dirty
bit with no replacement epoch yet is *not* sufficient by itself to cancel a
matching queued job. No change to actual geometry generation, save accounting,
worker pool registration or successful completion gate.

Pop and sweep serialize under the same lock. If a worker wins the pop first,
its region, scratch, mesh build, Done payload and eventual stale rejection are
not reclaimed by this patch. A worker can pop between submits and the end-of-batch
sweep (normal notify remains active). If the sweep wins, the removed queued
job cannot have run. The retained snapshots may share regions/chunks, settings
or external owners. A removed entry can mean *no* underlying snapshot freed;
last-release costs now fall on the coordinator, **after** unlocking. The retired
container itself, old queue high water and other owners matter; logical counts
are not allocator bytes, PSS or driver residency.

**Adverse case:** an edit replaces a mesh whose prior version is already running
while a large queue of unrelated jobs is present. V1 scans and rebuilds the heap
under the worker mutex, allocates/moves retired records when matches exist, and
may remove zero. V2 preflights the heap and leaves it untouched on a miss, but
still scans it under lock. A hit near the end may pay almost two scans plus reheap;
the local sweep may trigger for a running-only mesh. A heap full of obsolete jobs
can grow the temporary retired-entry Vec toward another queue's worth of slots.
Frequent edits may repeatedly replace a valid queued key before a worker can
claim it. Only the earlier results were provably unacceptable; removing them
does not create a fairness guarantee, and different interleavings can yield
different availability/time-to-display of otherwise valid meshes.

Independent checker executes both exact helpers, wrapper, base ordering, ranking
and column-release helpers with original test payloads. For each candidate:
16,384 varied heap snapshots, including rank change, partial/all invalidation,
pre-sweep pops and mixed positional/positionless jobs. The full-pop sequence
of survivors and sequence of retired identities after sorting match a separate
ordered filter: 177,272 survivor rows, 65,269 stale entries, 4,341 no-retirement
scans. Of 30,618 pre-sweep pops, 3,880 stale Mesh jobs remain beyond the pruning
point. These figures describe deliberately generated cases, not production rates.
A destructor probe independently confirms last releases happen after the mutex,
and a separate Arc can keep a removed region alive.

## Abort retirement

SHA-256 8b3921c88f3e2c774c46fbdf70a6a4e20cfbf97de85ce4f78bc1c8c4c245a318.
Only abort_generation changes. It still publishes aborted before locking, retains
only Save, and ignores a pre-poisoned lock as the old code did. It detaches cancelled
entries, installs the retained save heap under the lock, and releases the guard
before dropping detached payloads. The coordinator still performs those drops
synchronously **before** clearing the tracking fields and before notify_all.
A worker that is already polling can reach the retained saves sooner; a sleeping
worker is not guaranteed any earlier wake. Jobs already running can still finish.
No change to what must be saved or ordering of retained saves.

Both implementations can transiently have old-entry storage and separate save slots;
the candidate keeps the detached payloads through heap publication rather than
dropping each on the locked scan. All-saves does no useful destructor offloading;
no-saves does not incorrectly keep Free. Scan, allocation, moves and building the
save heap remain under lock. A panicking destructor is outside the normal-path
claim: moving a panic outside the mutex changes poisoning/partially updated state;
neither path provides a panic-recovery contract. A lock already poisoned before
abort is not repaired. An artificial blocking destructor check, not a GPU/clock
benchmark, found an already-awake poll can obtain both saves after publication
with the candidate and cannot acquire the baseline mutex at the same point.
notify_all has not yet fired in either case. Source-isolated abort passes empty,
pre-poisoned, and all 512 save masks/position mixes per variant.

## Remote unload retirement

SHA-256 c2b22ef4b6c72007536f3aadaf3344dc69dc70ebcfdfef45afa0e3b2cfb1d9cd.
The only production caller is forget_columns. Entries removed by release_columns
still exactly match at=Some(gone column); at=None remains, even for Free. The result
is now ownership of retired entries rather than just their count. The caller
drops them after unlocking; coordinator cleanup/drop is not made asynchronous.
Other private-helper tests are adjusted to compare the returned vector's length.
Without matches the original heap is untouched, and with all matched it is
detached whole. Mixed occupancy counts first, partitions second, transfers only
the smaller number of entries into a new Vec, and rebuilds the kept heap under
the mutex. Minimum number of *extra slots requested by this code* is not a
bound on actual allocator footprint or payloads; obsolete allocations can stay
reachable until after partition, and the original Vec may have more reserved
capacity than entries. The second scan, membership probes and new allocation
can cost more with cheap drops or moderate removal rates. No change to the
separate local range-sweep behavior in this candidate. Source-isolated release
and lock slice pass 2,048 combinations each, 35,232 survivor rows with matched
pops. At a deliberately suspended cancelled destructor, only the patched queue
permits a concurrent observer to pop the surviving positionless save.

## Reproduction and adoption gate

Use the four separate prepared candidate source files and upstream original.
These probes use rustc with standard-library stand-ins, **not** a full linked
engine, actual worker scheduler, arbitrary concurrent schedule exploration,
Android hardware, gameplay, PSS, energy, FPS or frame-time measurements.

    python3 check_prune.py BASE V1
    python3 check_prune.py BASE V2
    python3 check_abort.py BASE ABORT
    python3 check_unload.py BASE UNLOAD

Set RUSTC to the rustc executable if needed. Expected outputs in the adjoining
.out files. Do not combine these independent patches without testing them as a
new version. Before changing a default, measure real comparable capture/replay
sessions (stale percentage, lock hold and wait P95/P99, useful/obsolete build
CPU, still-running and completed payloads, visible section age P95/P99, exit/save
latency and correctness, preserved world updates, power and steady frame time).
Keep a fall-back baseline. CPU time spent waiting/spinning, copies of handles
and a logical queue byte estimate are not actual energy or physical memory.

## Supplement: amortized scan and optional queue snapshot

**V3** source 312ccb159b0b1c417d03cbdd29de3a3e5670b56754f9c2a42972d54ea23a42fc.
One coordinator-owned usize accumulates *replacement events*, with saturating addition.
Below eight, regular calls return before accessing the mutex. At eight or above they can
still acquire the queue mutex each replacing batch to compare the debt to ceil(Q/8).
Only at or above both thresholds is the counter reset and V2's preflight/filter run.
At reload and a local sweep that removed tracked keys the threshold is bypassed and debt
reset even when no stale job is found. This is a numerical heuristic, not proof of a
best threshold. Scan work for regular triggered passes is amortized against replacements,
but lock acquisition and serialized bursts remain, and forced invalidations are not
subject to that bound. Near-threshold or already-running replacements may trigger
a scan with no work removed. Conversely, seven superseded queued snapshots need not
trigger any scan. If eight replacements accrued against Q=1,000 and the queue later
shrinks, the reduction in Q alone does not call the helper: with no new replacements/
lifecycle hooks the remaining stale entries can still run. There is no bound on stale
age/bytes, work completion time or total outstanding payloads. The single extra counter's
sizeof is not the total memory footprint. The helper has the same classification and
locking boundaries as V2; add churn, calm recovery and forced bursts to real traces.

**Optional census** source cf333b2551d7903ba0591ee43a221d4fb38633d43477d72014c89a178fa5dda6.
Strict source diff confines the change to a new public result type and method; no call
sites, counter updates, telemetry submission or per-job dynamic cost in this patch.
try_lock WouldBlock gives None (unknown), not an empty sample. Poison panics, like the
original nonblocking Mailbox path, rather than reporting stale or empty. A successful
call scans the whole heap under the mutex, append-copies one scalar tuple per queued mesh
(key, epoch, region Arc pointer as an integer), unlocks, checks latest epochs and sorts
the rows twice. try_lock avoids waiting for an already-held mutex; it **does not** prevent
workers from waiting for this method's full scan, Vec growth and allocator work. Time is
O(Q + M log M) for Q heap entries and M queued meshes, with temporary Vec storage
proportional to M. Distinct region pointers are a sound category of identity for this
single sample: every captured pointer is from a live outer Arc allocation in the same
locked heap; all these owning entries remain alive throughout capture. Later releases or
address reuse cannot change the already-copied integer rows, and no pointer is subsequently
dereferenced, exported or used across samples. A different outer region can reference the
same inner chunks/assets. Unique section keys and distinct outer regions are both counts,
not heap bytes or even a lower bound on the number of *new* allocations from this work.
The coordinator borrows its epoch map throughout the method and workers do not mutate
that map. A sample therefore describes that queue cut, not the queue at return or any
popped/working/completed/uploaded resources. Busy-skipped samples can bias reported
distributions; report attempts, misses, elapsed time and contention, sample sparingly,
and guard release builds against unintended polling.

Independent check: 450 V3 threshold/force states including Q=0 and usize::MAX debt;
4,096 optional snapshot samples matched an independent outer-Arc registry and full-key/
epoch oracle (60,517 mesh rows in total); corresponding locked-queue attempts returned
None. No extra Arc remained after a successful sample. These two probes use shared test
fixtures only; they do not combine policies or claim full-engine validation.

    python3 check_variants.py BASE V3 CENSUS
