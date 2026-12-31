# Proposed finite9 integration recipe, not applied to 0.15

The source patch `production-0.16.patch` is generated from frozen 0.15
files and intentionally not applied here. Only after parent confirms 0.15
Core ZIP reproducibility and independently approves 0.16 source changes,
review and apply from repository root:

```
git apply --check native-evaluation/finite-mesh-study/production-0.16.patch
git apply native-evaluation/finite-mesh-study/production-0.16.patch
```

Scope: only finite_runtime.rs adds one private bounded FaceTable<9> to
Active; initialize from actual validated fixed demo world before activation,
fall back only if not supported structurally (>9 or unusual caller Vec
capacity). Constructor errors reject activation before switch, no state
mutation. Per mesh attempt verifies exact policy fingerprint, air, extent;
error clears buffer and propagates, no wrong-policy fallback. Existing
finite reload is hardcoded to the same exact demo pack + material approvals
and validation before swapping, so the immutable table can be retained.
Caller already invalidates revision on successful reload and slot switch,
and failed reload retains old active world. Unknown raw IDs/policy never
map to another color or silently render. No generic policy widening, no
changes to old typed8 or legacy paths, no extra renderer, no new DSO.
No changes to persistence/game/JNI/UI contracts or save bytes.

Bundle whitelist adds only exact candidate source file (existing included
unified faces source dependency already present), no other study artifacts,
and does not modify standalone typed Core dependency roots. Existing
0.15 frozen source files remain untouched until the explicit gate.

Validation upon integration:
- Re-run frozen finite9 verify and independent review, GLES3 90-frame
  exact RGBA/depth oracle, both raw pinned affinity comparisons, no
  quality reduction or new geometry memory.
- Full actual host JDK JNI baseline+typed+finite regression via
  `voxel-opt/finite-qa/run-host.sh`; repeat independent two-process
  lifecycle/negative tests, including explicit reload, stock/depletion,
  exact save bytes, prior-slot unchanged, active generation/EGL guards.
- Build real ARM64 DSO and inspect unchanged public exports/16KiB
  PT_LOAD. Compare size to frozen .so (code specialization may grow
  total binary; report it; runtime table +684 B active only).
- Update source hashes and bundle deterministic rebuild from ZIP; no
  claims about physical ARM, phone P99, GPU, energy, survival/full MC.
- Parent controls commit/version/release; if any parity/lifecycle gate
  fails, retain exact 0.15 reference path rather than claiming a win.
