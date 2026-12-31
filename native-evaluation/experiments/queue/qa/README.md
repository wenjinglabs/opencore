# Independent queue lifecycle, lock, and diagnostic probes

These offline tests use the frozen historical Starling renderer module at
[97dd365](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/streaming.rs).
The runners require the exact input SHA-256 for every independent candidate, extract
only the tested declarations/methods, and compile original Rust probes. Obtain the
base with its matching repository MIT license and third-party notices following the
enclosing experiment's preparation steps. No replacement upstream module, game assets
or executable are included. Tested with rustc 1.97.0 on Linux x86-64.

## Reproduction

Each capitalized name below denotes the path to a separately prepared, hash-verified
streaming.rs. BASE is the pinned original; do not apply patches on top of one another.
The output for each test is deterministic. All scripts accept `--rustc /path/to/rustc`.

```sh
python3 check_queue.py BASE STALE_V1 --preflight STALE_V2 --unload UNLOAD > /tmp/queue-qa.txt
cmp queue-expected.txt /tmp/queue-qa.txt
python3 check_abort.py BASE ABORT > /tmp/abort-qa.txt
cmp abort-expected.txt /tmp/abort-qa.txt
python3 check_debt.py STALE_V3 > /tmp/debt-qa.txt
cmp debt-expected.txt /tmp/debt-qa.txt
python3 check_census.py CENSUS > /tmp/census-qa.txt
cmp census-expected.txt /tmp/census-qa.txt
```

## What is tested

- **Queue ordering and epochs:** the runner compiles the original `Queued` comparator,
  `submit`, `Source::next`, worker pop/abort guard, `rank_again`, `forget_columns`,
  `forget_pending_sections`, `release_columns`, `reload_sections`, candidate pruning
  helpers, the local far-section tracking slice, and the actual `Done::Meshed`
  acceptance arm. A deterministic independent vector/ordered-map oracle tracks row
  identity, priority/FIFO over the surviving work, outstanding epochs, accepted and
  stale outputs, and scheduler notifications. Each of the original, V1, V2 and
  **separate unload candidate** runs 32 seeds × 1,536 actions (49,152).
  These include re-dirtying a key before and after pop, out-of-order completion,
  unload/reload with the old job still running, priority changes, selective forget
  and saturation. The tests check the heap contents and newest state at each step;
  comparing only the final count would not detect a different surviving job.
  A local far sweep with no matching epoch doesn't disturb the heap. The V2
  preflight with no stale item doesn't mutate retained storage or heap order.
  A set of 128 same-key admissions before work is popped is reduced to one on V1/V2
  pruning, but a job that won the pop race isn't canceled; the tested completion
  guard prevents that obsolete result overwriting a newer one.
- **Selective unload:** 129 partitions (0 through 128 of 128 entries removed) per
  variant exercise zero/all/small/large/even splits and priority ordering. Exact
  no-match heap backing/array order is preserved in the new unload policy.
  In a second test, a real Rust thread executes the real `forget_columns` with an
  instrumented last-reference drop blocked on a barrier. An active contender gets
  and pops the correct Save while drop is paused **only** in the unload candidate;
  V1/V2 alone don't change unloading's lock scope. No sleeps or latency thresholds.
- **World exit:** in both variants 256 generated queue families include all saves,
  no saves and mixed jobs, some already popped; repeated abort preserves all
  remaining saves in order and drops only still-queued non-saves. Separate probes
  check that previously poisoned-lock behavior is unchanged, and pause one canceled
  payload's destructor on a real Rust thread. The original blocks a queue try-lock;
  the new abort allows an active contender to pop the first Save. In **both** cases
  the final `notify_all` has not happened yet during the stalled drop. Thus this
  does not prove every sleeping worker immediately wakes, real saves are durable,
  total exit time falls, or CPU-side destruction disappears.
- **Amortized V3:** an independent runner compiles the exact debt admission, batch-end
  gate, force/reset, far-sweep and pruning logic. 285 threshold/overflow boundary
  families and 16,384 seeded admissions/pops/completions/sweeps verify the pending
  epochs, exact queued row identities and debt. With just one replacement and no
  later sweep trigger **both** jobs can stay queued. Forced reload clears even
  sub-threshold debt. The debt isn't a count of actual outstanding payloads or an
  absolute cap on stale work/memory.
- **Optional census:** 512 snapshots of independently ID-tagged regions, including
  repeated references, superseded epochs, missing keys, and nonmesh work. The four
  reported values match a set-based oracle; a held lock returns None, heap layout
  and retained Arc counts are unchanged. This checks distinct outer-Arc identities,
  not bytes or distinct underlying chunks; it omits running and done work.

## Boundaries

The tests model the world, payloads, receiver and notification sink. Some directed
cases intentionally pause a last-reference destructor; the extent and frequency of
that pause in real code are unknown. The completion wrapper records returned meshes,
not real GPU uploads. Tests run the pinned selection/epoch/locking code against
sequenced and selected two-thread schedules, not arbitrary interleavings, actual
worker-pool fairness, file I/O, renderer correctness, completion deadlines, frame
P99, power, physical memory, an APK or Android. A scan may increase lock hold time
even when a destruction policy provably permits an already-awake worker to proceed.
