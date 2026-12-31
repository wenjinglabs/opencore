# Bounded, read-only streaming preview UI lifecycle (isolated design/gate)

**Not production or shipped.** No 0.15 Android source, manifest, save, JNI,
package or network changes. This gate models the future independent streaming
preview using the actual signed-section controller and GLES3 renderer in
`../../signed-section-game` and `../../streaming-playable-host`. It neither
implements a second engine nor binds hypothetical JNI exports. Current native
controller accepts the original synthetic registry/policy and local original
opaque cubes only; exact Anvil/ATIS inspection does **not** yet make arbitrary
Minecraft sections playable through this renderer. Never silently replace
unsupported block identities with air or generic cubes.

## User-visible first milestone

Separate launcher entry **有界区块漫游（原创只读演示）**. Explicitly start the original
native-generated synthetic sample; not an existing VXL/VXS/NWP world, no disk
write, no game/account/network, no importing Java mods, no full MC survival.
Default radius1 (3×3, nine signed sections, one Y layer); conservative UI max
radius3 (7×7, 49), fixed within a session. Show radius, current center in signed
section coordinates, layer and coverage, not falsely an infinite streamed world.
Move/look/jump with actual original controller; no place/remove/material/craft/
save/restore actions in this read-only first milestone. The future JNI boundary
must reject or mask every edit bit (not just hide Java buttons), never accept
user-imported world edits or write an imported source. Click **向邻区移动窗口（保持位置）**
only on explicit user request; show preparing/loading, freeze movement during
pending change, may continue showing the last confirmed geometry while worker
prepares. Actual native KeepPose preflight must succeed, otherwise retain exact
old state. A separate explicit teleport requires native validated new known-air
pose; never implicitly teleport, clamp, load around the player or reset to
origin. If a target section is missing, incomplete, corrupt, wrong policy or
out of budget, do not commit or fabricate data. The user can retry a known
bounded source. Native controller blocks collision/ray at missing, unsupported
and outside cells (including top/bottom one-layer boundaries).

Unknown boundary/unsupported shape faces are deferred, not drawn as solid or
air. Display **已确认区块** / **已知可绘制面** / **未知或不支持邻面暂缓** /
**不支持状态单元（仍为阻挡）** from checked actual native counters. Zero known
faces may produce a blank/sky view; it is not proof the world is empty. A visual
hole at unsupported storage is not traversable air. Do not approximate protected
assets or claim Minecraft texture/physics parity. No actual import button until
independent authorized read-only import→playable exact-policy bridge exists.
No auto background loader, no server, no telemetry or mode-setting changes.

## Exact ownership, context and request generations

One process-wide preview session distinct from gameplay MainActivity or typed
single-section viewer, internal nonexported Activity. `SessionToken` is a
nonreused process UI session generation; future native wrapper must also mint
a separate stable **native CPU session generation** when the actual Session is
created (not pointer/EGL handle/Java-only ID). Every `GLSurfaceView.onSurfaceCreated`
gets a new context generation even if EGL display/context handles recycle.
On context change, reinitialize renderer resources only, keep the same CPU
Session/position/orientation/committed payloads in memory. No automatic reload,
recenter/reset/teleport. Confirm new context by matching native session + CPU
identity + exact committed window transaction revision/spec/count. A new CPU
instance or state mismatch is not a resumed preview; hide stale committed state,
fail closed. Native tests must check actual complete Session pose/velocity/world
unchanged through EGL recreation, not rely on Java-proposed identity alone.
When renderer creation or actual frame fails, don't resurrect that generation
by setting ready again; explicit new generation required. Size must be confirmed
and positive ≤8192×8192; resize clears first-frame readiness and cancels any
not-yet-dispatched window work. Enable movement only after a successful frame
with matching native window transaction revision and valid metrics. Unknown or
failed data is never treated as ready, even if pixels from a prior frame remain.

`foreground(false)` stops draw/input/dispatch immediately and cancels pending
pre-commit preparation; ordinary focus restore on a preserved context uses
same confirmed generation. On actual pause use `pause` (prefer
`GLSurfaceView.setPreserveEGLContextOnPause(false)` in this first preview), retire
current generation, clear input, queue best-effort release on old owning GL
thread before pause. `authorizeRelease` only accepts exact retired ticket and
actual native generation, once; native **must** also verify matching actual
current EGL display/context/thread/generation. No delete into replacement
context even if EGL handles reused. If old owner unavailable, abandon obsolete
GL resources; EGL destroys their names; preserve CPU Session. New context must
not initialize or draw while prior explicit native commit in flight. Close
requests owner/CPU teardown; no overlapping active session; finish close only
after actual native release/teardown confirmation, no writes to source.
Process death loses this transient preview; explicit user reopen required, not
claim continuity.

## Bounded window staging and completion

`WindowPlan` is a pure UI framing helper. Signed centers bounded to ±1,875,000
section indices minus radius; same native coordinate domain, aligned origin
±30,000,000. Layer fixed per session; radius0..3. The exact incoming section key
list is target rectangle minus committed old rectangle, x-major/z-inner order;
initial window requires every key inside its requested square; outside keys
are not requested and remain unknown, never imaginary sections. Native actual Session requires complete incoming
validated keys and known-air body preflight before atomic commit. A missing
inside key is an explicit failed request, not synthetic air. MCS2 exact 8,248 B;
MCC1 60…8,252 B structural length; max 49 sections, total payload ≤404,348 B
(default9 ≤74,268 B). `Batch` optionally deep-copies bounded worker data with
exact keys and format; synchronous native dispatch copy can coexist (two Java
payload copies ≤808,696 B max or 148,536 B at default; caller source buffers,
JNI/native decode scratch, registry, allocator and resident contents additional).
Prefer native-generated original source and native immutable bounded inputs in
future integration, avoiding Java payload copying when possible. UI bounds do
not validate CRC, origin, palette/state registry, body, current budget or
exact payload content. Rust must revalidate every payload and expected
transaction before committing. Neither raw file path nor arbitrary user source
is accepted by this prototype. Native `SectionRenderer` also bounds max49,
cache payload≤8 MiB, per-section scratch≤147,456 vertices ×24 B, transient VBO
≤3,538,944 B. Low/zero cache streams actual supported geometry rather than
silently skipping. Logical counters not GPU allocation/PSS/hard process RSS.

- One window token binds exact session, context, current committed window stamp,
  target/mode/format and worker payload. Only explicit user action reserves
  preparation (initial open implied by explicit start), no backlog. Precommit
  cancellation/disruption drops payload. `authorizeCommit` consumes exact
  current READY token **before** synchronous native side effect on owning GL
  thread; duplicate/stale/wrong context/surface/focus/scene rejected. Do not
  call native after false. Native adapter must independently reject stale or
  duplicate generations/transactions; no Java-only authorization bypass.
- After actual native dispatch, interruption cannot prove cancellation. A
  successful delayed result updates the authoritative CPU committed window
  *even when UI/context stale*, never presents it in old generation. Native
  returns exact state echo (same native CPU generation, target, exactly next
  checked logical **window transaction revision** (initial1, otherwise old+1; refuse exhaustion); do not equate this with raw
  Owner epoch, because same-center explicit teleport can move pose without
  rebuilding resident window). Failure is treated as retained only if native
  explicitly confirms the exact old CPU/window/revision (or initial explicit
  absence). An indeterminate/malformed/wrong window result blocks rendering and
  movement until native reconciliation of actual old or new authorized window
  state. No blind retry, guess old, or activate another scene. If old GL thread
  was actually torn down without callback, explicitly mark dispatched unknown
  and reconcile under new owner before drawing. New renderer context creation
  waits for old in-flight commit to settle or definitively abandon. No actual
  save acknowledgment/persistence claim; read-only CPU session can be safely
  discarded when the native owner is confirmed stopped.
- Successful shift resets first-frame readiness and publishes new metrics only
  after actual complete render. Current native frame Work counts must fit exact
  full resident set, supported/deferred faces bounded per cell, unsupported
  count, cache/stream/upload payload caps. No visible success on native partial
  draw/error, zero-size viewport or stale context callback. No extrapolation to
  phone FPS/battery/GPU utilization. Runtime frame controls permit only action
  bits 0/4; future JNI read-only wrapper independently rejects editing bits.

## Host evidence and remaining acceptance

`./run-tests.sh` compiles the actual isolated Java gate and bounds/dispatch
model. **446,322** assertions/observations, including 20,000 randomized signed
window differences (boundary/extreme coordinates), exact incoming ordering and
immutable bounded handoff, malformed count/frame rejection, initial/context
readiness and release generation, same-center explicit exact-next transaction revision,
CPU identity preservation, generation exhaustion, stale/unknown commit
reconciliation, 200 two-thread authorize-vs-pause races. Tests are UI contract
only; they use dummy structural payloads, not native codec validity. Native
source has separately verified actual controller and renderer: signed controller
100k original replay, and streaming host17 actual EGL frames/326,400 exact
RGBA8 and quantized-depth pixels, 205,188 ordered local vertices; independent
252 mesh rebuilds/3,439,494 ordered vertices. These are isolated host evidence,
not proof an Android Activity/JNI streaming preview is already playable.

Next production gate: agree explicit native wrapper methods and exact ABI with
owner, generation/CPU ownership and separate read-only native action mask,
validate actual window stage/commit and old/new authoritative reconcile,
recreate context with same actual CPU Session pose/payload, actual EGL/JNI
release on correct context and no delete into reused handles, wrong-owner and
lifecycle cancellation, complete validated bounded demo window, no imported
world writes, no automatic save/loader/network. Then implement a new isolated
nonexported Activity/entry and Android device test, without changing existing
world routes or diagnostics schemas. No production files changed here.
