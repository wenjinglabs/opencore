# World-exit queue: drop cancelled payloads after unlocking

This is a source-isolated experiment for **world exit**, not a per-frame mesh scheduler or an implementation of memory limits. In the pinned streamer, `abort_generation` sets `aborted`, locks the priority queue, keeps only save work, clears the coordinator state and notifies the job pool. Before the patch, the iterator drops every non-save payload while the shared queue mutex is held. Such a payload may contain real owned geometry/protos, multiple shared references, or an urgent `Free` batch. An already active save worker cannot inspect the queue during those destructors.

The candidate moves the original heap backing into a vector, extracts just the save jobs, rebuilds the save-only heap under the same mutex and returns the remaining vector from the lock scope. The caller drops that vector **synchronously, immediately after unlocking**. No extra freeing thread, sleeps, changes to priority, expensive clone, new scheduler flag or early GPU destruction. A running job is not cancelled. Disposal still costs CPU. The original queue's storage and cancelled objects can remain owned until this synchronous drop finishes. The change does not impose a byte budget or guarantee a smaller physical/high-water footprint. The existing `notify_all` still occurs after that work, so a sleeping worker is not promised an earlier wake-up. The relevant win is the ability of an *already awake/polling* worker to take a save.

## Pinned scope and reproduction

[streaming.rs](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/streaming.rs#L2502) at [Starling 97dd365](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0) SHA-256 `313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48`; candidate source `8b3921c88f3e2c774c46fbdf70a6a4e20cfbf97de85ce4f78bc1c8c4c245a318`, patch `c1fbc52448c7825262743e008fbf7863be246799ad3da3c74d84626c00ada798`. The pin’s root MIT LICENSE is reproduced. The complete THIRD_PARTY_NOTICES.md at this same pin is required and verified by the runner. No separate notice entry was found assigning these private queue methods a different license; this is not an assessment of the entire engine, assets or another release. No upstream source module is distributed here. Rust 1.97 with GNU patch, Python 3 and native Linux was used:

```sh
python3 run.py /path/to/pinned-files --output /tmp/abort-probe --pairs 9
# Optional: --cpu N on an available CPU, --rustc /path/to/rustc.
# --android-object requires matching aarch64-linux-android rust-std.
```

Keep the three inputs (streaming.rs, LICENSE, THIRD_PARTY_NOTICES.md) together by basename. The runner verifies the three SHA-256 values and patch/result SHA-256, injects the **actual complete abort_generation method, Queued type and its comparison impls** into an original standalone harness, builds optimized host tests, optionally compiles static Android AArch64 relocatable test objects. Queue/aborted flags use real Rust mutexes and atomics. Synthetic jobs, generator state, allocation patterns and the pool notifier substitute for real engine types. We do not run the game, full driver, real generator, mesh destructor workloads or save I/O.

## Verification and adverse cases

- 384 save/cancel queue distributions per variant, each abort performed twice: empty, all-save, no-save, mixed, urgent free, and mixed priorities. Each revision drops exactly 60,305 cancelled instances once and preserves exactly 23,455 save instances in the expected FIFO priority order. The same coordinator fields are cleared, flag set, notifications counted. Poisoned queue is intentionally left unchanged in both, not silently recovered. Results compare sets and pop order of saves, not a guaranteed public destructor order for arbitrary payloads.
- Each cancelled payload's Drop handler calls `try_lock`, with no other contender in that fixture. All observe a held mutex in baseline and an available mutex in candidate. In a separate deterministic two-thread test an owned destructor signals entry and waits; another simulated active worker can pop the save before releasing that gate only in the patched case. The save is handed to the mock consumer exactly once in both. This is a demonstrated interleaving, not a scheduler latency distribution or durability proof.
- The patch intentionally allows a save to start while unrelated non-save payloads are being destroyed. That may increase simultaneous resident work; memory-tight recovery and custom resources with external destructor side effects require integrated tests. A panicking destructor can still unwind the caller; outside the mutex it does not poison this lock the way it would in the baseline. No general panic recovery or physical saving is claimed.

## Synthetic timing (diagnostic only)

Nine paired alternating x86-64 processes on CPU 7, optimized Rust 1.97. Use raw `results/pairs.csv`; times are wall-clock observations around the *isolated* abort entry point and queue lock-guard scope. The timed guard adds overhead and is held only in this probe. This is not a benchmark for shutdown-to-title time, I/O, concurrent worker throughput, frame P99, battery or RSS.

| Entry fixture | Median paired lock-held time change | Median paired total abort elapsed change |
|---|---:|---:|
| Empty queue | +0.91% | +4.77% |
| 1,024 save-only jobs, no owned buffers | −55.55% | −55.38% |
| 4,096 lightweight jobs, one save every 7 | −26.44% | **+37.47%** |
| 1,024 jobs, 8 owned small byte buffers apiece, one save every 13 | **−97.99%** | **+26.53%** |

For the owned-buffer fixture, separate medians were 391.86→7.29 µs held and 392.12→480.12 µs total per call. Ratios of unpaired medians are not the paired median changes above. Short tests are noisy (the light-mix group's absolute lock medians do not imply the paired difference). In particular, this is not a blanket improvement in total exit latency. Require actual pressure-triggered logout/swap/exit traces with pending and already running saves, full shutdown correctness and resource lifetimes, worst-case exit duration and peak allocation before choosing a default.
