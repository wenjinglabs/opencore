# Independent review: a conservative bound on the longest free range

Base: same arena.rs, same historical pin as ARENA-REVIEW.md. This candidate is
**isolated**, not applied on top of the growth experiment. Source SHA-256
559e51e8ffbe442a4a645126eeac3094e99c78fb843afcd2936e165a0fd36b98;
patch 22ade37a58e98d6a22f975405a70b25b2625397b80cced838e0ef8da921839bc.

**Verdict:** the fast negative answer cannot suppress a valid first fit under
the existing allocator invariants. First-fit ordering, returned ranges,
coalescing, placement and contents remain unchanged. No blocking defect found in
this patch. It is a stronger candidate for future integration than the growth
policy: it changes the cost of answering a question, not the placement policy.

- Invariant: for every free range with length H, H <= upper. The initial
  bound equals capacity. If request R exceeds upper, no cell can fit it.
  If a full scan fails with R>0, every H<R; caching R−1 remains conservative.
  On success an interval is shortened or removed, never enlarged. No full
  scan is performed to maintain the bound through good allocations.
- For an empty map, R=0 takes the same scan-and-fail route; saturation guards
  zero and leaves a valid bound. An actual (0,0) entry from new(0), or a
  nonempty free interval, preserves the old first-fit result for take(0).
  Public allocations use span (at least one grain under ordinary limits).
- On individual release, only the inserted free interval can have become
  longer; updating upper to max(old bound, merged length) covers both
  predecessor and successor merges. Small bulk releases reuse that path;
  after a large bulk merge resetting upper to u64::MAX is valid but may
  discard useful information. Whole-page free replaces the list via new.
  In this source, no other code writes free-map entries bypassing these paths.
- A stale high bound only loses performance, not a valid allocation. E.g.
  after freeing fragmented ranges a first expensive miss may be needed; a
  descending sequence of request lengths can repeatedly relearn a looser-than-
  exact bound. The code adds one comparison to previously cheap fit queries.
  Do not assume a speedup when most requests already succeed on the first hole.
- Favorable memory claim limited to **one inline u64 per free list**, with no
  per-range nodes or extra heap structure. On this host rustc the free list's
  type size is 24→32 bytes; the full Page/Option vector stride, allocator
  padding and total process/GPU footprint were not measured here.
- The private equality implementation ignores the cache field so that equality
  still means equal free ranges. That equality does **not** test bound safety.
  Our checker explicitly verifies the bound against every free entry after
  operations and compares the maps to an independent bitmap. The internal
  oversized test's stand-in tuple now initializes the bound to the actual
  single hole length. The separately included pinned [arena/source_tests.rs](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/gfx/arena/source_tests.rs)
  has no FreeList constructor/access. The external GPU tests were inspected,
  not executed here.

Reproduce using Python 3, same Rust toolchain as other experiments, plus the
hash-verified source texts; the script extracts just the actual two impls at
runtime. No embedded copy of the upstream module is needed:

    RUSTC=/path/to/rustc python3 check_freelist.py /path/to/base/arena.rs /path/to/candidate/arena.rs

Independent checks: the host run reported **82,746** counted steps across
exhaustive small occupancies, zero/empty corner cases, forced 63/64/65 batches
(60 of each) and randomized traces (18,037 randomized batch releases). Verified
exact map/range indices and upper bound, including huge failed requests. Not a
GPU test, CPU benchmark, or independently established gain for any real game.
