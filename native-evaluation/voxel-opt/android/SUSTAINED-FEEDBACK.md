# Sustained foreground measurement (0.14 candidate)

The playable original Rust voxel app now has a separate manual **持续测量** /
**测量报告** pair of controls. It measures callback work, not presentation FPS,
physical device power, continuous or peak memory. The ordinary 128-sample
rolling report, original/typed worlds, rendering options, save/backup tools and
existing diagnostic schemas remain unchanged. No network permission, automated
upload, device account or external backend is added. Measurement doesn't modify
callback pacing, graphics mode, quality, movement or save data.

## User flow

1. Enter any original/typed world and wait for actual native readiness. Tap
   持续测量; select 30/60/120 seconds and optionally check low-frequency PSS and
   thermal readings (default **OFF**). Confirm 开始. Measurement only begins
   when the same Activity regains focus, actual native active slot matches the
   requested slot and actual surface, renderer and callback target still match
   the armed token. No measuring the options dialog itself. A 3s failed
   focus/context handoff cancels the unstarted request. Real pause or stage
   change cancels pending start.
2. Play normally. The same existing sampled callback values are collected in
   fixed histograms; progress text piggybacks on the existing ≤1 Hz UI cadence.
   Tap 停止测量 directly, without opening a focus-stealing dialog. Stop takes
   effect when the GL thread processes the request (actual window recorded).
   A valid run must be at least 30 s; before chosen target but ≥30 s is
   `user_stopped`, not `target_reached`. At the chosen cap the measurement
   finishes at the first observed completion evidence, excludes work beyond
   cap, and reports late completion evidence and leading/trailing gaps.
3. Lose focus, pause, return/leave, resize/context change, switch renderer,
   slot or pacing, save/read, or fail a native frame: session invalid. A race
   between terminal and interruption is arbitrated by one exact process token;
   first committed terminal wins. No automatic resume/restart; if GL does not
   drain pending work on pause/destroy, only invalid terminal evidence remains,
   so no stale foreground claim or stranded process gate. A terminal result
   can be viewed again on resume/recreation in the same process; it is not
   persisted automatically. A newer terminal replaces the previous in-memory
   result; process death may lose any unsaved report.
4. Tap 测量报告 after terminal, valid or invalid, review reason/sample counts/
   approximate percentile ranges, optionally observed thermal/PSS maxima and
   limitations. Only the explicit 保存 JSON action opens an Android document
   chooser. Choose destination; no automatic export or sending. A chosen
   document provider may independently sync. One pending picker string bounded
   to 8 KiB; one in-flight document writer to avoid an unbounded provider queue.
   Existing legacy lifecycle autosave is suppressed while this specific
   read-only chooser is open, so export itself does not write the world.

## Evidence and privacy

The foreground epoch includes focus, surface/context/size, renderer, slot,
callback target and world storage operations. The native callback's existing
clock and stride-4 measured work/GL-thread CPU plus adjacent callback starts
are reused: no additional timer calls or heap allocation in the nonterminal
callback path, no synchronization/worker I/O on each callback. Histogram
collector is allocated only for an accepted explicit Start; 7,104 logical
counter bytes plus headers, terminal snapshots. Scope excludes user slot ID.
Terminal percentile bounds are exact nearest-rank bin brackets (<6.25% width
relative to lower bound), not exact percentile point values; observed min/max,
callback counts, scope, leading and trailing gaps, completion evidence delay
and omitted boundary sample count accompany valid reports. CPU missing isn't
zero. Early/invalid records have no partial timing quantiles or resources.
Existing `FrameTiming` stride samples can miss particular stalls. No
extrapolation to display refresh or presentation FPS.

Optional resource readings run only on the separate, explicitly opted-in
process-wide single worker, with ≥10 seconds between actual requests, at most
12 requests per 120s, one outstanding even across runs. Thermal status and
process PSS KiB are observed samples; maxima are not actual peak memory, GPU
memory, power/energy or continuous thermal state. Independent validity counts,
strict actual capped end filtering, and exact run identity prevent stale worker
results or measurements racing early Stop from mixing into another run. No
absolute monotonic timestamps or run identities are exported. No phone model,
account, user-entered text, save/slot ID, path, world contents or credentials.
Scope dimensions may still be identifying in combination, so export remains
manual.

JSON schema: separate `voxel_sustained_callback_session` report_schema_version1,
package version, exact fixed enums, target and capped actual elapsed, scope,
stride/histogram constants, valid `timing` with lower/upper percentile fields or
null for invalid, optional matched `resource_observations` or null. Exact
field contract and approximation/host-overhead evidence are documented in
`../sustained-feedback-prototype/README.md`; serialization is fixed in
`SustainedReport.java`. Existing ordinary report JSON remains unchanged.
A different report aggregation tool must explicitly understand this schema;
never aggregate these approximated sustained results as ordinary rolling
windows or infer unique users or a crash rate.

## Verification and limits

`tests/sustained_production_contract.py` compiles actual production model,
gate, encoder and verbatim extracted `GameRenderer` start/observe/onDrawFrame/
stop/terminal methods on host JDK against narrow Android/JNI/clock stubs. It
checks real stride/metric reuse, exact typed/original scope, wrong native slot,
focus and native failures, early Stop, paused abandon and stale GL token,
opt-in resource association, valid and invalid JSON. Production pure-model
oracle covers 2,632,943 histogram/lifecycle/resource assertions; production
gate 7,022 assertions including 1,000 terminal-v-interrupt thread races; 27
extracted actual route assertions. Separate reviewer tests gate and arithmetic.
Ordinary typed/world/creative/pacing/frame/input/stats/exit/MCSR/NMOD regressions
remain required. Native GLES Android Activity/SAF behavior, physical ARM/phone
CPU overhead, actual PSS/thermal and screen FPS still need a real-device test.
Isolated x86 JDK measured synthetic median incremental collector CPU ≈4.58
ns/callback, not a phone performance claim. Document provider can stall; writes
are bounded/single-flight, no app upload or automatic retry.
