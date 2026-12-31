# Streaming ordered-prefix selector (development candidate)

`adaptive.rs` is an independently includable Rust helper for the light and mesh
candidate loops. It consumes their *actual* order and works without querying
future input, sampling then replaying, or bypassing chunk readiness/cleanup.
Use the same complete ordered tuple as its input (distance, coordinates and, for
mesh, sections). With a temporary scratch vector already taken from the engine:

```rust,ignore
let mut select = Adaptive::with_scratch(room, candidates);
for value in ready_candidates {
    select.push(value);
}
candidates = select.finish();
for winner in candidates.drain(..) { /* unchanged submission */ }
// Return candidates to the existing scratch pool as before.
```

An empty prior allocation is supported via `Adaptive::new(room)`. There is no
code to deploy into the game automatically. Both variants preserve sorted
multiset semantics; if two application records compare equal but have different
non-key payloads, identity among tied records is unspecified exactly as for the
baseline's unstable selection. The evaluated keys compare every field.

## Correctness

* While nonincreasing, the last min(k,n) records are a valid multiset of
  prefix winners. The ring is in descending order starting at its oldest
  element, so rotation then reversal produces sorted winners. Equal keys retain
  their correct count even across a wrap.
* At the first strict inversion, every winner of the prefix is still present.
  If the ring is full, its oldest item bounds the k-th winner. Discarding
  later items >= that bound does not change sorted values or multiplicity.
  Periodic partition tightens this upper bound while retaining k winners.
  Finish sorts the final winners. room=0 performs no allocation or indexing;
  MAX requested slots do not preallocate, and the prune threshold saturates.
* `adaptive_reentry.rs` is a separate experiment: at a prune boundary,
  if the last k accepted items are nonincreasing *and* the largest of them
  is no greater than every earlier retained item, that suffix is an exact
  descending set of k winners. Re-entry restores the ring using only those
  proven winners. The suffix may include records accepted before rejected
  inputs; those rejects could not have won. Partially ordered or ambiguous
  candidates otherwise use the same bounded partition as before.
* Both use O(min(n,max(32,2k))) logical vector slots per call plus O(1)
  state; during monotone runs the initial variant retains at most k.
  Reused vector capacity can exceed this after a prior, larger k. The
  emitted `*_scratch_bytes` is Vec allocation capacity (not RSS).
* The order detector costs work. Random sequences usually hit the ordinary
  bounded selector quickly. Initial variant can miss a later descending run;
  the regenerated candidate should be measured rather than inferred faster.

## Host microbenchmark

`host_probe.rs` uses the exact first handset probe's full tuple and shuffle,
8192 keys, k=64 and 24 folds per timed sample. It rotates all six ABC
permutations 3 times after one warmup of each implementation for each case.
A=unbounded + partition; B=pinned bounded selector; C=ordered prefix (or
C with reentry when compiled with `--cfg 'feature="reentry"'`). Oracle
is full tuple sort outside the timed window. Each timed sample creates one
scratch allocation and reuses it through 24 repetitions just as phone v1
did. Thread CPU time only; not scene FPS, frame time, handset energy or RSS.
