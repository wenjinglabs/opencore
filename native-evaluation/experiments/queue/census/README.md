# Optional point-in-time queue census

Adds an independent diagnostic method, `Streaming::try_mesh_queue_snapshot()`, to the
[pinned historical renderer](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/streaming.rs).
It is not wired into a frame loop or UI. Existing `queue_census()` returns exactly what it did before.
The mesh method and its separate result type are additive, with no fields in hot jobs or streaming storage.

A successful sample reports (1) number of queued mesh **instances**, (2) number of distinct
`(x, sy, z)` keys, (3) instances whose latest epoch is missing or different in the coordinator,
and (4) distinct *outer* `Arc<Region>` allocations referenced by those instances. A matching
epoch might still be rejected later, e.g. if its column no longer exists. Counts exclude work
already popped, running/completed meshes, uploads and driver allocations. They do not measure bytes,
nor does each unique region represent nine unique or fully owned underlying chunks. Equal contents
in two allocations still count as two; multiple references to one allocation count only once.
Compare this with the legacy census: its generation entry count includes all queue kinds plus
the generating keys. It is not the number of mesh instances, and should not be added to these counts.

`try_lock` returns `None` if held by a worker. A poisoned lock panics consistently with the legacy
diagnostic's poisoned-lock behavior. When the lock is acquired, the method scans **every** queued entry
and records scalar key/epoch/address triples for meshes. It does not clone or expose addresses:
every queued Arc is alive throughout collection, so address identity is valid at that one instant.
After unlocking it only compares the captured integers; later pointer reuse cannot affect this snapshot.
The coordinator's `meshing` map is immutably borrowed until the method completes. Aggregation, two
unstable in-place sorts and the temporary vector's destruction occur outside the queue mutex.
Enqueue/dequeue may resume meanwhile; this is not a continuously synchronized backlog gauge.

No sampling, allocations, synchronization or counters are added to job submission/execution when
this method isn't called. **Sampling itself is not free**: O(N) queue scan under the mutex, including
possible vector growth/allocator pauses, O(M) extra scalar storage, expected O(M) epoch lookups and
O(M log M) sorting outside the mutex, where N is all queued entries and M only queued meshes.
`try_lock` does not prevent a successful long scan from delaying subsequent workers or a slow caller
from delaying a frame. Use it on demand for profiling, not once per frame or as admission control.
No throughput benefit, peak-memory ceiling or real-device timing is claimed.

## Verification and scope

Supply the three standard pinned input files (`streaming.rs`, `LICENSE`, `THIRD_PARTY_NOTICES.md`)
plus [`queue_census.rs`](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/streaming/queue_census.rs)
in the same input directory by basename. Its Git blob is
`1663477d13305bb9d7bca8342a5cf1482a7b7bde`, SHA-256
`e749731ca3a17695fd16526beb9be26b1779f5549d8796d65335e161cc57a879`.
All four inputs, the patch and its result are SHA-256 verified. The historical root MIT
license and accompanying third-party notices were checked; the observations cover only these
queue diagnostic source locations, not the full engine or later revisions.

```sh
python3 probe.py /path/to/four-inputs --rustc rustc --android-object
```

Requires Python 3, GNU patch, Rust (tested 1.97.0), matching aarch64-linux-android std for the
optional static object. The probe extracts the exact new API, original heap-entry type and ordering,
compiles the original legacy census module unchanged, and asserts that removing the addition
recovers the exact source text. Mesh and other job payloads, world state and worker completion are
substitutes, not the full renderer. A real second thread holds the queue mutex while a sample
returns unavailable; no sleep/deadline or timing guarantee is used. 2,048 fixed-seed worlds
cover 120,380 queued mesh instances and 61,486 stale epochs, including repeated identities,
distinct allocations with identical values, missing and replaced epochs, no meshes and other jobs.
Output is verified against key/ID sets, with unchanged queue order, original census and Arc-owner counts.
The 128-epoch test reads 128 job instances / one key / 127 obsolete epochs / one distinct outer
region. Android relocatable test object verified; no real device, real modpack, driver or FPS test.
