# Original Rust mobile engine: playability and optimization gates

This branch is an original Rust native engine experiment, not an already
compatible Minecraft Java launcher. It does not execute Java mods/JARs
or download the Minecraft client. The Android test preview and local
vanilla dedicated-server correctness oracle are different roles. The
vanilla process is not included in the runtime or the APK.

## Current verified product boundary (0.20)

- Single signed ARM64 JNI library, original local generated finite and
  one-layer streaming domains, explicit creative controls, seven
  original materials, checked limited finite-stock crafting, typed
  inspection, exact original durable storage and one explicit editable
  streaming demo identity. Old slot isolation, dirty-close refusal,
  explicit saved CAS/reopen and unresolved recovery protocol are tested.
- Data-only local scenario import; explicit manual preview/copy feedback
  without network permission. No executable hot update, deployed
  telemetry or automatic upload. Actual native/Android build and host
  JNI/EGL tests do not prove physical Android installation or frame rate.
- See RELEASE-0.20.0.md under voxel-opt/ for exact artifact/source proof.
  Public candidate source branch only; no integration of experimental
  native game behavior based merely on performance measurements.

## Source-only next acceptance gates

1. **Multi-Y scene.** Original signed 3D MCC1 owner, complete committed
   payload authority, bounded old+incoming+live canceled worker
   reservations, exact pose transaction and shared controller, measured
   named budgets, same-size complete offscreen front receipt. Tested
   real vertical stair crossing, explicit shifts and failed/cancelled
   operations. 3D JNI and explicit EGL presentation are separate
   candidates: never treat host pbuffer swap as phone display proof.
   Production requires a reviewed matching Android owner lifecycle,
   one exact context/thread, actual compatible surface dimensions and
   user-visible declared test viewport, no automatic resolution downgrade,
   no implicit double-swap. Physical ARM64 test still needed.
2. **World storage.** Existing exact per-cell state/owner revision;
   original multi-section batch edits, exact canonical state identities,
   budget release after actual staged buffers drop, external worker leases
   surviving cancel, no inferred durability. Multi-Y editing and atomic
   persistent transactions must be tested separately before exposing them.
3. **Native content packs.** Existing declarative NMOD/NRECIPE schemas
   and exact inventory/recipe transactions, flexible pattern compiler and
   compact rule lookup, explicit bounded version migration by complete
   identity, raw-state codec migration preserving exact canonical wire.
   None is arbitrary Java module execution or an automatic migration of
   a user's saves. Missing state/semantic mismatch must be explicit.
   A native content pack's authored gameplay hooks, models, textures,
   dependencies, tools and world behavior need actual implementing and
   testing; a manifest validator is not evidence of playable mod parity.
4. **Specific behavior oracle, not a compatibility score.** The already
   authorized local pinned vanilla1.21.8 dedicated server tests authored
   small isolated fixtures (redstone, repeaters, observer pending save,
   fluid and block light, hoppers/furnaces/pistons/falling blocks,
   persistent leaf distance, sealed lava/water contact, paired door and
   item pressure plate). Only relative aggregate/source retained in
   repo; no game assets/client/JAR/world/logs published. Each proves
   that narrow case, not arbitrary grid, collision, random tick, mods,
   generation, networking or fully recreated game behavior. Convert
   actual state identities and reproduce intended interactions before
   enabling original behavior.

## Performance acceptance

Use the same verified workload, exact state/geometry and quality,
native version, renderer, resolution, callback target, timing boundary,
and controlled thermal/power context. Before accepting a new default,
reproduce paired measurements including worst cases and regressions.
Use actual device ARM64 metrics when available (not cross-compile or
x86 software render). Distinguish requested payload/owner bytes,
CPU scratch/metadata, logical GPU buffers, actual allocator/RSS/PSS,
displayed frames, completed offscreen draw, wall vs CPU time and power.

Several promising candidates were deliberately not selected as global
defaults: generic SoA entity layouts, full caches under rapid shifts,
face instancing despite 36× smaller uploads, greedy merge with exact
geometry but perspective pixel/depth differences, dense vs sparse
frontier and callback batching where interleaved semantics differ. An
idle fast path or a storage win is valuable without claiming full-game
speed. Never lower graphic quality or change user settings silently.
Keep explicit, bounded candidate selection with measured rollback.
