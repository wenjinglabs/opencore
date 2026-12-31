# Independent review: spare-pressure API

Isolated patch 023244b716e44a0a6134d1105d1c40eb5aae3db472ec034d8577d3688fa00f45 to the same pin as ARENA-REVIEW.md; candidate source 391c8805e4f42a1148a3f208c217d144fac64e0dd562023a83c225f9b9502897. This is separate from both the growth and free-list patches.

**Verdict:** suitable as an opt-in API for integration trials. No behavior rollout
or physical-memory savings demonstrated. The pressure flag starts false in
with_usage, the constructor path used by each arena. It is per-arena, not a
global device policy. Calling the setter with true transfers at most one spare
geometry handle; repeated true returns None unless some unrelated code has
violated the private state invariant. Both possible stores, prewarm and
keep_spare (used by trim and clear), are gated. Current pages, their sidecars,
offsets, pending encoder work, sizes and geometry contents are untouched.
Clearing the flag returns None and does not allocate. A non-eligible arena
remains non-eligible after recovery.

The getter returns logical wgpu Buffer::size for the optional spare (0 when
absent). It is **not** counted by Arena::bytes; adding the two yields current
arena-owned live+spare bytes, *not* pending-release or driver residency. The
setter is marked must_use, but the language only warns on ignoring it: callers
must actually pass the returned geometry to their normal deferred-release path.
Retiring a handle is not immediate destruction, and four frames are not a
submission-completion signal. There is no caller wiring a real OS/driver
pressure event, no global byte-budget, and no cooldown implemented by this
patch. A future caller must coordinate multiple eligible arenas, use recovery
hysteresis, avoid rewarming during active uploads and measure cache miss stalls.

The independent check extracts the six actual candidate helpers, using fake
geometry IDs and mocked successful device allocation. It checks **1,195,740**
state transitions against a distinct slot/ownership oracle across eligible and
non-eligible arenas. Coverage includes repeated pressure and recovery, eligible
and wrong-capacity/spilled releases, exact and wrong-size takes, live-sentinel
pages blocking prewarm, and returning only the previously cached resource.
This is not a real GPU, OOM, queue lifetime, application integration, or driver
pressure test. No handles were eagerly destroyed for the experiment.

    RUSTC=/path/to/rustc python3 check_spare.py /path/to/prepared/candidate/arena.rs
