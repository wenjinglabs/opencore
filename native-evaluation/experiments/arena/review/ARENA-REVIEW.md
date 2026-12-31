# Independent review: grow only if the request can fit

**Verdict:** No immediate-fit correctness blocker in the isolated patch. Keep it an
opt-in renderer experiment, not an unconditional production win. It removes one
unserviceable copy opportunity, not all bad future layout choices. No phone, GPU
execution, memory residency, or frame-time measurement is claimed here.

## Scope and proof

[Upstream arena.rs, fixed Starling historical snapshot](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/gfx/arena.rs);
Git blob 9105b196835ca06478ebbf5a2bf66f4d25f78433,
source SHA-256 347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47;
candidate a4e83f80aedfa959de9973e6770a7b62813288f14eb8cc53f2bf1914d908ade0;
patch e345d23e3eb89a4c393082b63f86feac3c268189888f4bb21f2bf18eca0edd70.
Fixed LICENSE and THIRD_PARTY_NOTICES explicitly attribute the Android arena ceiling,
prewarm and spare work to Vasysik/horizon-android under MIT. Keep those notices;
the finding does not license the rest of the engine, dependencies or assets.

Base line numbers below. check_scope.py verifies the exact two source hashes,
only lines 417–418 and 672 changed, and there is just one private grow caller.

- alloc rounds in vertices to GRAIN (256), clamps to page_limit, and exhausts
  first-fit on every eligible page (407–410, 464–472). Only the final vector
  slot is a growth candidate and the closing page remains excluded (411–416).
  An interior empty slot may be reused by a fresh page, so the most recently
  created page is not necessarily the slot tested by the next allocation.
- At normal valid capacities C and request R, grown is at least C+R unless
  capped by ceiling (650–659); consequently the old “increment suffices or at
  ceiling” test does not reject any such growth. The candidate moves the private
  grow method's rounding/clamp to its sole caller and uses the **same** actual
  capacity G. page_limit and ceiling are grain-aligned and C < ceiling.
  The old and new capacities are in vertices, not bytes.
- Valid free ranges are ordered, nonoverlapping and coalesced (23–83, 614–645).
  After first-fit failed, no already-existing range fits R. The suffix of
  contiguous free vertices F at C is zero unless the last interval ends
  exactly at C. Appending G−C changes just this suffix. If G−C>=R, the
  candidate keeps the old path without even looking up the last interval.
  Otherwise it tests F>=R−(G−C); subtraction is protected by short-circuiting.
  This is necessary and sufficient for this one growth to fit. It is not a
  statement about all future allocations or the availability of video memory.
- A useful grow performs exactly the original allocation/copy/order and first
  fit, including optional host-visible fallback, sidecar attempt and geometry
  copy before further encoder writes (248–285, 665–693). If the geometry grow
  fails, the old page remains; fresh page/exact-size retry/failure order is
  unchanged (425–460). A deliberately skipped grow *removes that attempt*
  entirely, so global device allocations, spill decisions, subsequent offsets,
  draw bindings, and even later success/failure may differ. A failed sidecar
  allocation still is not a failed geometry grow. If the old sidecar existed
  but the new one fails, the original grow cannot copy its source records; a
  skipped grow incidentally avoids this alteration to the old page.
- The 32 MiB normal-page ceiling on Android/64 is a **growth** limit
  (770–785), not an aggregate allocator budget nor the maximum individual
  allocation. Nonregular and oversized requests remain subject to device
  limits. The predicate itself is not Android-specific.

## Counterexample and adoption gate

A minimal grain-aligned append-only trace, stride 8, first page size 16 MiB,
regular 32 MiB ceiling, no spare/sidecar/OOM and no free; the fresh-page
normal floor is 8 MiB. Fill the first page, request 24 MiB, then request
8 MiB. Baseline grows 16→32 unproductively for the first request, opens 24,
but can place the 8 in its old page. Candidate opens 24 right away, then must
grow 24→32 for the 8. Total encoded copy bytes: **16 versus 24 MiB (+50%)**.
Final aggregate capacities: **56 versus 48 MiB (−14%)**. Logical contents
remain equivalent; physical page/offset placement deliberately differs. The
benefit is not monotonic even when immediate fit is predicted exactly.

Guarded-rollout idea, not implemented: start in observation mode with the exact
projected no-fit counter; collect whole-session per-arena requested bytes,
fresh-page successes/failures/spills, wait time, copy/initialization bytes,
unique logical peak and P95/P99 frame time. Run matched baseline/candidate
sessions (including burst, slow exploration, view-distance changes and
teleports), not a per-allocation winner selector. Use the skip only as an
explicit transient-memory-pressure policy until real matched data supports a
default: avoiding the immediate copy is beneficial to current headroom, not
a guarantee of a lower peak later. Use sustained recovery/cooldown and reset
on device loss; OOM or a small leak in total bytes is not a proof of safe
fallback. If future valid allocations/mesh outputs are lost or the tail of
frame latency regresses materially, leave it off.

## Memory-accounting boundaries and next small mechanism

bytes() (290–297) counts live logical page capacities times stride **plus actual
present source-buffer sizes**, not used vertex bytes. Geometry and optional
source records have different lifetimes. There is no way to infer physical
driver residency, pending references, or peak process memory from this method.
Track mutually exclusive **resource identities**, never sum counters that
double-count ownership:

| Bucket | What to track at a transition |
|---|---|
| Live pages | Geometry plus successfully allocated source buffers; record reserved/used vertices separately, and host-fallback classification, not an inferred physical heap. |
| Spare | At most one initial-size, non-host **geometry only** per eligible arena (730–766). Taking or retaining the same buffer is a transfer, not a new allocation. |
| New allocation | The success-to-install gap during growth, including a successful sidecar even when an old sidecar didn't exist. The old live buffers still count. |
| App-retired | Geometry handed to Graveyard, then to the worker until actually dropped. A four-frame delay is not a queue fence or proof of driver release (695–729, 793–843). Neither a replaced geometry buffer nor a trim-dropped sidecar is returned by this module to the Graveyard. |
| Command-only | If references are instrumented, track old/new buffers by ID for open encoders, submitted work until queue completion, plus any other traced bindings. Count **only IDs not already counted** above; multiple encoders, submissions or copies do not multiply size. If incomplete, label coverage explicitly, never 'all GPU allocations'. |

A successful grow copies all the old geometry capacity and additionally the old
sidecar only when **both** old and new sidecars exist. Copy traffic accumulates
per command; it is not an extra physical allocation. Include any older submitted
work still referencing the old sidecar even if this grow records no sidecar copy.
Replacing CPU handles doesn't mean GPU completion; finishing recording isn't
submitting, dropping an unsubmitted encoder isn't a GPU retirement, and
application release doesn't end bind-group/driver references. Avoid forcing a
device wait or retaining extra buffer handles just to measure them.

The next low-risk policy is to expose/measure spare bytes first. On an explicit
sustained pressure signal, suppress both keep_spare and prewarm and retire any
existing spare through the release pipeline; preserve refs/completion semantics,
never free a live page, never call device.poll(wait) or destroy buffers early.
Disabling only prewarm is insufficient: trim/clear can refill the spare. A
critical-memory release can be delayed; report the transfer to retiring, not
an immediate physical saving. Re-enable retention only after a lower pressure
watermark/cooldown; don't eagerly prewarm during active terrain upload.
Compare allocation stalls and spare hit rate before enabling by default.

## Reproduce this independent review

    python3 check_scope.py /path/to/verified/base/arena.rs /path/to/candidate/arena.rs
    python3 review_cases.py

These two checks are source-scope and model checks, **not** a GPU test or a full
renderer build. The ledger demonstration's 60 MiB is a chosen arithmetic fixture,
not an observed process, device or driver high-water mark.
