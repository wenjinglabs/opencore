## Exact C2: ordered suffix with proved re-entry

SHA-256 of the complete standalone selector:
`6dcd0ba5a63afe8f07c5a0328de58742b5359b7fcd0a253bf6b7f53d2c17a59d`.
One pass over the eligible stream; same full ordering and multiplicity.
On a nonincreasing prefix it retains a circular buffer of the latest k.
A strict inversion changes to bounded partitioning. At an existing prune boundary
it may return to ring mode *only* when all k items of the suffix are nonincreasing
and its largest is no larger than every retained prior item. This suffices to
prove that the suffix is the exact top k. A few reversed comparisons or a sample
are not used as proof. One Vec, no eager allocation from room, saturating threshold.

## Evidence and limits

* 1,018,595 independent ternary-sequence/room tests + 3,900 long-run/late-inversion/
  tie/room-transition cases passed against full sort, including zero / usize::MAX.
* `integrated-reentry/adaptive-vs-v1.patch` (SHA-256
  `6917b0023bcf9bf9a65b1c90d67d4363cb3273c34c8b5bd76e985ea2c2b93054`)
  applies to **the prior bounded Top‑K V1 evaluation patch**, not pristine
  upstream. Before patching, `integration.py` checks both V1 source hashes.
  The historical MIT scheduler light/mesh production loops with this candidate
  and unchanged full 256-bit SectionMask pass 1,152 seeded scheduler-state
  updates; 746 mesh + 354 light submissions. A directed wide first pass
  submits all 8,192 expected sections. This is a source-slice replay with
  modelled world and worker state, not an integrated engine running gameplay.
* AArch64 Android object compilation succeeded for the benchmark tuple and
  the full 48-byte historical mesh record. Neither is device execution.
* On one pinned x86_64 CPU (Rust 1.97.0, 8,192 24-byte keys, k=64,
  24 folds per sample, six rotating A/B/C orders, 18 samples/order-balanced
  groups, timer=thread CPU), C2 capacity was 1,536 B descending and 3,072 B
  shuffled; baseline A was 196,608 B. In 18 samples, descending C2 was faster
  than B in 18, but faster than A in only 10. In shuffled input C2 was faster
  than B in only 6 and A in 15. A descending input with one early inversion
  produced 12 wins over A; repeated inversions every 128 items produced only
  3 wins. Individual sample times varied substantially; see raw data. These
  are synthetic helper results, not evidence of real-frame gains.
* Ship **only as phone benchmark candidate C**, not a default engine change.
  On the same handset, evaluate the old A and B alongside C on identical
  fixtures, using group order rotations and full sort parity. Expose both
  unchanged V1 wins and remaining regressions; do not combine or extrapolate
  fixture speedups to whole-engine power, FPS, heat, allocations or stability.
