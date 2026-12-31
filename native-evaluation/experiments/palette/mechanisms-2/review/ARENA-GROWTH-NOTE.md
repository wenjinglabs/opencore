# Terrain arena growth feasibility: independent research, not an engine patch

Scope: historical source text from
[arena.rs at starling-client/starling@97dd36553a67cbd7af3038603464f7725b9efaa0](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/gfx/arena.rs)
(SHA256 `347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47`);
no later implementation and no game assets.

## Source observation at this pin

- Lines 23–40, 40–53: the page free-range list is ordered, first-fit, and
  coalesces adjacent ranges on release.
- Lines 407–410: existing pages are tried first for the rounded, capped
  contiguous request.
- Lines 412–424: if the newest page can grow and is not closing, growth is
  attempted when its increment alone suffices **or when the grown capacity
  equals the ceiling**. Only after the growth does the new free list try
  to satisfy the allocation.
- Lines 425–460: an unsatisfied request opens another page.
- Lines 650–659: the proposed grown capacity is capped by a ceiling.
- Lines 672–693: successful growth takes a new buffer, can allocate a
  sidecar, records copy of the whole old buffer plus available sidecar,
  and releases the appended range into the enlarged free list.
- Lines 770–785: for regular terrain pages, 64-bit Android's ceiling is
  32 MiB. It is a normal-page growth threshold, not an overall hard budget;
  the new-page path can still take a larger individual request where
  hardware limits permit it.

If an existing page has **no** sufficiently long free range for this
request, growing can make only its free tail plus the new extension into
a longer free range. Let the current capacity be C, target capacity G,
length of the contiguous free suffix F, and request length R, all in
the same units. The exact single-growth-fit predicate is

    (G - C) + F >= R

A ceiling check alone is insufficient. This is a policy candidate for
avoiding a grow-and-copy that cannot serve the current request. This is not
a claim that eagerly growing has no future value, nor that skipping it
preserves future layout, compaction behavior, or allocator success.
Only apply after existing allocation fails and account for actual rounded
target capacity and the page's non-closing status.

## Constructed example

Assume a hypothetical 24 MiB page can grow to its 32 MiB ceiling. Its
largest existing hole is 3 MiB, contiguous free suffix 0.5 MiB, and the
rounded request is 10 MiB. Appending 8 MiB makes at most 8.5 MiB contiguous
free space. Despite reaching the ceiling the growth cannot satisfy this
request. In the inspected allocation procedure, assuming successful growth,
it therefore may copy 24 MiB of old geometry (plus any copied sidecar)
before opening another page anyway. An alternative would skip the growth
and immediately try the new page. If the free suffix were 2 MiB instead,
it would exactly satisfy the 10 MiB request and should not skip that growth.

The example is hypothetical, including its byte-valued capacities and
successful allocation. It demonstrates no actual driver throughput or
frequency, memory use, FPS, or Android result.

## Reproduction

Run from this directory with Python 3, no dependencies or network:

    python3 arena_growth_model.py

The independent simple boolean occupancy model enumerates every 1–12
unit old-page bitmask, all larger capacities up to 16 and requests 1–20
not already fitting. It compares the predicate to a fresh linear scan of
the grown occupancy, with both no-fit and exact-fit targeted examples.
Expected stdout: `arena_growth_model.out`. No upstream code is embedded.

The finite model verifies immediate fit only, not future allocation behavior.
Before an engine change, replay deterministic and real allocation traces
with matched rendering output. Include exact-fit, zero-tail, alignment,
page/device-limit truncation, failed grow, spare and sidecar allocation or
failure, compaction, and retirement. Record actual grow-copy frequency,
logical live/spare/copy-overlap/retired resource sizes, alloc/copy latency
and frame P95/P99 on comparable Android ARM64 GPUs. Check driver residency
separately where available; logical bytes are not a physical residency
measurement.
