# Release unloaded columns without destroying their queued payloads under the queue mutex

Independent candidate for the existing `Streaming::forget_columns` path, not world exit or
stale-epoch pruning; not combined with those patches. Baseline removes jobs whose optional
column is in the unloaded set, compacts surviving items and reconstructs the heap **while the
queue lock is held**. Its filter drops removed jobs and any last payload references during
that interval. The patch first counts matching entries; a disjoint set leaves the original
heap untouched, a full match transfers the heap vector, and a mixed set moves the smaller
of the retired and retained entry sets to a new vector. Only survivors are reinstalled.
The caller leaves the critical section before dropping the returned vector. Classification is
unchanged: work already popped by a worker cannot be recalled; all positionless saves and free
jobs stay. Surviving priority, bias and insertion order are untouched. The same surrounding
dirty/waiting/lighting/bookkeeping updates still run. No persistent worker, queue, pressure
policy, cache or metrics counter is added.

**This can help a worker acquire its next job sooner, not necessarily shorten the frame.**
Classification and heap rebuilding are still inside the mutex. Mixed matches perform a
second membership pass. Removed payloads still drop on the coordinator thread; if that is
the last reference they can still cost a render-frame budget. An allocation can now fail
wherever the extra vector is needed. With N queued rows and D matches, an additional
capacity of min(D,N-D) rows is explicitly requested in the mixed path. This is newly requested
entry capacity, not bytes of GPU resources, new heap allocations inside jobs or an absolute RSS
bound. Existing source-heap overcapacity, allocator rounding, platform layouts, and
transient overlap matter. When removed rows outnumber survivors the old vector goes to
retirement, so the live queue can shrink and a later surge can allocate again. With few
removed rows the old queue capacity stays. Payloads are **moved**, not cloned, and more
removed payloads remain simultaneously owned until the mutex releases. Baseline in-place
collect/reuse is Rust-implementation-dependent; no blanket memory saving is claimed.

## Inputs and reproduction

Source: [Starling 97dd365 streaming.rs](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/streaming.rs).
The pinned root MIT LICENSE and THIRD_PARTY_NOTICES.md are verified together with this file.
No listed exception for this queue block was identified; this is not clearance for the complete
upstream application or another version. No full upstream module, game assets, or binary
is redistributed here; supplied are a small patch, the MIT notice, an original probe and
synthetic outputs. Rebuild locally with Rust 1.97.0, Python 3 and GNU patch. Provide those
three pinned inputs by basename in a directory. No network needed once available.

```sh
python3 run.py /path/to/pinned-inputs --output /tmp/unload-retire-results --pairs 7
# Optionally add --cpu N (available Linux CPU) and --android-object with matching target std.
```

- Source SHA-256: `313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48`.
- Patch SHA-256: `8cf29918e2ac34f2a814871675cffcf7d60879175993ebe013402b34686a7379`.
- Candidate SHA-256: `c2b22ef4b6c72007536f3aadaf3344dc69dc70ebcfdfef45afa0e3b2cfb1d9cd`.

The runner extracts the actual `release_columns`, its call/lock/drop block inside
`forget_columns`, the whole `Queued` type+ordering methods, and the original upstream queue
release unit test (its four historical count assertions now call `.len()`). It compiles these
against stand-in jobs/payloads and std HashSet. Functional checks replay 2,048 generated
states and compare every surviving priority/order/column against a separately sorted
oracle, tally exact destructor count and use `try_lock` to test lock containment during
each removed tracked-payload destructor. `Generate`, `Save`, `Free` and tracked payload
surrogates do not perform real generation or I/O. Another two-thread test pauses a removed
destructor at barriers, letting a worker try to acquire the queue and claim a retained
save in that exact window. This demonstrates **possibility and lock ownership, not a measured
millisecond saving or benchmark of device scheduling**. No game/disk/actual worker pool,
held driver memory, heat, drawing, or full upstream test suite is exercised. The optional
Android output is a verified ELF relocatable mock, not a device execution.

For timings, the shape-specific runner builds a fresh queue before each measurement, then
measures acquisition/helper/unlock and whole operation through detached vector destruction
using host Linux thread CPU (no actual contention, no wakeups). Setup, retained payload
destruction and device work are outside the clock. Seven process pairs alternate order;
fixtures explicitly use cheap jobs and synthetic vector payloads, not production
`Region`/proto lengths. Therefore prioritize the lock containment/order proof and determine
real-device frame impact separately. `none` times a direct empty-set helper call; the real
caller would skip acquiring the queue entirely. See `results/paired.csv` and
`results/summary.json`, keeping both lock interval and total cost, not only one.

Recorded tests: both versions passed the upstream case, all 2,048 independent states
(**57,108 retired** and **89,980 retained**, identical ordered digest) and built an
AArch64 Android relocatable probe. Instrumented sole-coordinator destructor checks changed
from all 57,108 retired payloads unable to acquire the mutex to all 57,108 able to acquire it.
In the controlled two-thread case, a surviving save became claimable during the paused
destructor (baseline false, candidate true). No lock-free allocator or original full renderer
is implied.

In 7 alternated process pairs on host CPU 8, the synthetic heavy case (512 entries,
32 KiB vector payloads, most removed) saw helper lock-interval CPU −86.77% (7/7 lower),
whole retirement −13.12% (only 4/7 lower). The cheap half-match 4,096-entry case instead
had lock interval +39.68%, total +55.12% (only 2/7 pairs lower on either metric). Cheap
sparse matches were +17.11%/+17.28%. Therefore **do not enable unconditionally on the
basis of a lock-lifetime improvement**. Replay realistic queue cardinality, freed
payload cost, shared/last Arc fractions and CPU/GPU frame tails in a complete engine.
