# Mobile tile-render and fence optimization gates (research; no default change)

Goal: lower memory traffic, CPU/GPU stalls and sustained power without
breaking the original multi-height preview's exact frame and lifecycle
authority. ARM64 compilation alone cannot establish GPU power, vendor
behavior, frame presentation, or mobile FPS.

## Actual current source, not a device profile

- `../original-scene-service-3d/presenter.rs` allocates two private
  RGBA8+D24 targets; the checked receipt is committed only after successful
  complete render. The logical attachment budget charges eight bytes per
  pixel per target, or 4 MiB at 512×512 for the pair. This excludes driver
  overhead, tiling/compression and default EGL window allocation.
- The explicit default color transfer in
  `../original-scene-egl-present/default-present.rs` intentionally verifies
  context, route, exact source/target dimensions and successful EGL swap.
  Its nominal color copy traffic is 2 MiB at 512×512 (four bytes read and
  four bytes written per pixel); this is logical arithmetic, **not**
  measured DRAM traffic. Test-only pre-swap readback is not production
  presentation. The copied frame proof keeps the prior complete private
  target authoritative on refusal.
- The private-target completion and explicit default transfer currently
  contain `glFinish` barrier(s). This is a correctness-first prototype
  choice, not a recommended per-frame shipping policy. Merely deleting
  these calls would silently weaken what the receipt means.
- `../original-scene-service-3d/original.rs` advances the scene revision
  for every accepted movement/control step, even an idle step. The current
  front token uses owner/epoch/revision, so a revision change is not an
  automatic valid frame-reuse condition.

## Primary sources and consequences

1. Arm's [tile-renderer and memory model](https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/the-mali-gpu-an-abstract-machine-part-2---tile-based-rendering)
   and [framebuffer best practices](https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/mali-performance-2-how-to-correctly-handle-framebuffers)
   explain that retaining unnecessary intermediate attachments or splitting
   render passes may increase memory transfers. An invalidate may permit
   a driver to discard transient data; it is **not** a guaranteed speedup.
   Here the current private depth/front proof is retained intentionally.
   Do not invalidate depth/color that is still part of the promised
   observable frame. The inactive target's complete clear already provides
   relevant overwrite information; inspect the actual driver before
   adding a redundant hint. Direct default-surface drawing would remove
   one copy but lose the current atomic private-front authority unless an
   independently designed and tested presentation contract replaces it.
2. [Khronos OpenGL ES 3.2, section 4.1 / sync objects](https://registry.khronos.org/OpenGL/specs/es/3.2/es_spec_3.2.pdf)
   specifies fence semantics and bounded client waits, including timeout
   and failure. A future candidate should separate **submitted**, **GPU
   commands completed**, and **EGL swap accepted**. None alone means
   screen presentation. Keep exactly one in-flight back target and one
   known complete front, no pointer/GL-name crossing the owning thread.
   Only a signalled matching fence plus error check can promote the
   exact submitted generation and sequence. Timeout retains old front
   and pending back; never retry/publish/retire an uncertain target.
   Creating a new fence and immediately blocking on it is not an
   optimization by itself. CPU work that is independent of in-flight GPU
   resources can overlap only after the ownership and revision gates prove
   it safe. A new context generation may start only after existing
   explicit retirement proof, not because a wait exceeded a deadline.
3. [Android Frame Pacing](https://developer.android.com/games/sdk/frame-pacing)
   distinguishes display timing from rendering submissions and cautions
   about queued-buffer pressure. Do not force maximum refresh rate or
   remove pacing to inflate benchmark FPS. Before adopting Swappy or EGL
   timestamp/fence equivalents, verify current API level/extensions and
   the app's single actual swap owner. No third-party SDK added by this
   research.

## Next isolated A/B acceptance gate

Keep 0.21 owned-EGL baseline untouched. Build a separate optional fence-state
experiment: equal camera/material/world contents, exact RGBA+D24 front
oracle, valid matching fence completion, explicit stale generation/resize/
pause/GL failure/held-reply controls, one in-flight back and bounded wait
without busy spinning. Compare the complete path (including creation,
poll/delete, CPU work, final colour transfer and swap) against synchronous
baseline, with paired orders and equal scene/resolution. Record raw
submission CPU, owner-thread wall, pending duration, exact committed
front and swap counts; no mixed-scope timing. A permanently idle scene
may also allow reuse only if full render-visible state, context, dimensions,
material palette, geometry epoch and camera matrix are bit-exact, and
the new receipt explicitly distinguishes reused old pixels from a freshly
rendered scene. Do not merely compare a hash or pose while ignoring world
edits, animation, dirty mesh, ownership, and render policy.

Accept a candidate only on exact output/lifecycle parity and repeatable
benefit with adverse-control bounds; leave optional otherwise. On a real
mobile device, measure equal-resolution P95/P99 frame pacing, thermal and
observed energy alongside GPU/driver capability, not a desktop proxy.
This document makes no new implementation or improvement claim.
