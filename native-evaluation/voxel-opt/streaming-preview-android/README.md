# Isolated production-shaped Android streaming preview candidate

**Not part of the released 0.16 APK; no physical-device result.** This directory preserves the isolated Android source candidate and host tests. After independent review, the root-authorized narrow recipe integrated the same candidate into the production Android source tree (next release pending packaging); the already released 0.16 APK and all existing save data remain unchanged. It uses the same original Rust signed-section controller and GLES renderer via the actual isolated native streaming JNI wrapper, not another Java/game implementation. No external/generated MC assets or code, user import, existing VXL/VXS/NWP save/slot operations, gameplay block edits, jump, network or telemetry.

## Explicit route and boundaries

- Launcher candidate tile: **原创区块漫游（只读）**. In future integration under release owner review, invoke `StreamingPreviewLaunch.open(this)` only on the user's explicit tap. It offers an exact process-local single-use entry; a nonexported `StreamingPreviewActivity` claims it. Caller can cancel an unclaimed offer when returning; don't cancel a claimed entry. If no handoff (stale OS relaunch/process death, foreign launch), show return, do not create a session.
- One fixed original generated seed 2027, initial signed center (-1,-1), radius 1, layer 0, exactly nine 16³ sections. The explicit cardinal window buttons attempt a KeepPose transaction (same global position/angles); incompatible/unsafe new window rejects rather than silently teleporting. The separate center teleport button explicitly requests native spawn in the current window. Nonfinite/overflow/out-of-range coordinates reject. No implicit window shift, save, import, editing or automatic fallback.
- The movement buttons and drag camera are read-only controller inputs. Missing/unsupported states are barriers, **not air**, and deferred unknown boundary faces are omitted. The original simplified material palette is not Minecraft textures, world behavior or compatibility. Visible counts are actual last sampled successful native draw, not a predicted frame or displayed FPS.
- The app only reads the existing user-selected callback request preference (continuous / 30 / 60). It never changes it, lowers quality or infers presentation FPS. Choreographer/WHEN_DIRTY for capped requests; suspend render requests when nonforeground, modal focus lost or a native context is known failed, without changing the persisted setting. Frames clamp delta to 0.05 s; no catch-up backlog. Logical controls zero on first verified drawing, focus loss, moves and pause. There is no action parameter in the native frame ABI.
- One immutable positive per-CPU session token, per-session strictly increasing positive context generation reserved on actual `onSurfaceCreated`, exact native current context/TLS verification, no context-handle reuse trust. Native CPU session and actual pose persist across Activity pause/resume/context recreation, not process death. Each valid window mutation increments revision exactly once. The route freezes further dispatch before authorizing a move and reconciles the actual result even if UI loses foreground; stale completion cannot publish into another context. Failed GLES draw may already advance read-only CPU pose; old position and frame facts are hidden instead of promising rollback.
- `GLSurfaceView` requests GLES3 / D16, preserve-context-on-pause=false. Queue exact old-generation release, then pause; only a successful pause or actual new EGL surface marks the old context retired. If release could not run, explicit abandon is permitted only for an exact known-retired generation; this invokes no GL delete on a lost context. Worker close requires native generation zero; active/unknown ownership is not abandoned silently. If cleanup cannot be proven, another open is blocked (restart the application process if necessary). The scene has no permanent user data to recover. This is source/lifecycle logic plus host EGL gate, not an OEM lifecycle certification.
- Native bounds per validated status vector: 9 resident sections / 73,728 logical payload B, at most 155,708 reserved owner payload B during shift, 147,456 peak retained owner payload B, 74,268 peak encoded input B, 155,708 preflight peak B, conservative metadata bound 1 MiB. Cache at most 9 entries / 2 MiB logical cached GPU bytes; transient and reusable scratch each ≤294,912 B. These are native internal component bounds, not PSS or physical GPU/process totals. Stable unchanged frame uses no Java allocation or additional status query in route; first frame mandatory, subsequent status reads ≤1/s in Activity plus explicit moves/diagnostics. 
- On error, status text identifies native refusal/unknown context and offers explicit scene recreation/back. No stale successful draw figures are reported as fresh.

## Explicit local diagnostic snapshot

The **本地诊断快照** button queues one fresh `nativeStreamingInfo` read on the owning GL thread only after valid native drawing, then displays a local JSON dialog. The user can explicitly **复制 JSON** to the Android clipboard; no online submission, background report, personal identifiers, paths, position, window center, native handle/generation, feedback text, or file persistence. External apps/OS clipboard behavior is outside this source. Losing foreground/canceling/stale context before delivery suppresses the result. A captured report describes the last completed native draw **at capture**, not a sustained measurement or a claim about subsequent draws. Native failure/unverified state never yields a valid snapshot.

Strict independent schema 1, separate from game rolling/sustained reports, no shared server or triage consumer here:
```
schema_version: 1
kind: streaming_preview_snapshot
app_version: actual installed package numeric dotted version, or unknown
scope: original_generated_read_only
renderer: streaming_section_cache_gles3
metric_scope: last_completed_native_draw_at_user_request
frame_valid: true
callback_target_hz: 0 (continuous), 30, or 60; requested, not measured FPS
radius: 1
layer: 0
resident_sections: 9
window_revision: native window transaction serial >=1
session_completed_native_draws: cumulative completed native draws >=1 (counter, not a rate)
last_draw:
  known_faces, deferred_faces, unsupported_cells, draw_calls,
  rebuilt_sections, cache_hits, upload_bytes, cache_entries
logical_bytes:
  resident_section_payload, peak_reserved_owner_payload,
  peak_retained_owner_payload, peak_encoded_input, preflight_peak,
  owner_metadata_backing, cached_gpu_payload, transient_gpu_payload,
  scratch_vertex_backing, cache_metadata_backing
```
All counters and bytes are nonnegative bounded native numbers. Peaks refer to native owner/session accounting, not device RSS or physical GPU peak, and payload/backing metrics do not imply allocator or driver overhead. No durations, presentation FPS, battery, or thermal claims.

## Integration review checklist (not performed here)

1. Root confirms production JNI DLL/SO integration: exact eight static methods on `io.opencore.voxelpreview.StreamingPreviewActivity`, load existing `voxelpreview`; native isolated host lib is `libstreamingpreview.so`, not another bundled Android engine. No production JNI/manifest edits in this directory.
2. Copy these seven Java source classes into the existing Android source package only after review. They reuse existing `CallbackPacer` and `PacingSettings` with no changes to those classes.
3. Add explicit tile/button to LauncherActivity and internal nonexported dedicated Activity, e.g. `android:exported="false"`, `android:launchMode="singleTop"`, `android:screenOrientation="sensorLandscape"`, configuration-change handling consistent with existing GL Activity. Keep app permissions unchanged; no URI intent filter. Never accept Intent data/extra world path. Keep launcher return and single native entry exact.
4. Root performs shared native integration/regression, package version/signature and release checks; independent Android launch/touch/modal focus/context loss/OS process recreation on physical ARM64 still needed before broad availability.

## Tests/evidence

From this directory:
```sh
./tests/run-contract.sh
HOST_JNI_DIR=/path/to/actual/streaming-jni-local ./tests/run-jni-route.sh
```

- **143 Java deterministic assertions** against a fault-injected fake native boundary: strict status vector bounds/raw finite bits, no idle reads, exact fresh diagnostic and focus rejection, input normalization/clearing, one-use entry and stale launch, native failure with potentially changed pose hiding old facts, next actual context reconciliation, wrong KeepPose rejection, exact retirement/close, and in-flight open cancellation. Independent Python JSON parse checks every snapshot field and value.
- **103 actual production-shaped route + JDK `-Xcheck:jni` + Mesa software EGL pbuffer** assertions against the same native signed controller/renderer wrapper, using the native owner agent's compiled library and exact Activity native-method stub. 42 native frames and 4 explicit native moves, 42 sampled/status reads (including fresh diagnostics). Native pixel digests 7267711485458944797 and 4039137182813567022 prove stable/recreated exact image for those same host scenes; actual signed shift/refusal/edge teleport, exact pose preservation without stale samples, stale queued move cancellation, authorized late move settlement, actual EGL release/loss/abandon/recreation, live close refusal and foreign-context failure verified. No physical GPU/presentation claim.
- Actual Android Java classes compiled with SDK35/JDK21 Java 8 target and D8 min API29, 50,432-byte **isolated test DEX** (not APK size or incremental package cost). Build uses existing pacing source only. No manifest/AAPT package/touch screen test here.
- Native isolated wrapper independent tests/evidence: `../../streaming-android-preview/` (relative sibling under native-evaluation) and shared host renderer/controller prototypes. Prior `../streaming-preview-ui-prototype/` is pure design/transition model, not this actual Activity route.

The original isolated stage did not modify production source/manifest/signature/package or save data. The later approved narrow production-source integration is recorded below; app signing/release remains the responsibility of the release owner.

## Narrow production-integration recipe and independent stage gate

`prepare-integration.py <explicit-android-tree>` verifies the 0.16 manifest version/no permissions and unique source anchors before writing only the launcher/manifest/gate modifications and seven new Java classes. Root/release owner must explicitly approve production application; a staged copy may be built/reviewed independently. The recipe adds no slot, save activity, persistence, native file, or version change.

The read-only tile reserves `WorldSlotGate.Action.OPEN_PREVIEW` (non-slot sentinel -1), shares the existing exact same-visit pre-launch authorization, and rolls back the exact token if `StreamingPreviewLaunch.open` fails. While a fixed-slot refresh, mutation, or fixed-slot world launch is pending, this launch cannot start; while it is accepted, existing slot actions remain gated. The existing separate read-only typed viewer retains its independent handoff (not a global activity-launch mutex). Existing slot snapshot and mutation rules are unchanged. Its separate one-use StreamingEntryGate still guards process ownership and close. The added Activity is nonexported, singleTop, sensorLandscape and handles orientation/screenSize/keyboardHidden; no intent filter/data or extra app permission.

Stage validation against the integrated full Android tree (version 0.16 retained for gating, no signed APK):
- 25 new cross-scene launch/rollback/identity assertions plus manifest/explicit-entry source gate.
- Existing fixed-slot contract 34,201 (additional enum therefore more rejected test proposals), 7,137 existing typed production UI, 14,207 finite inventory plus 39 finite route assertions, all pass.
- Full Java8 target SDK35 compilation + D8 min29 pass; staged test full DEX 275,588 B. AAPT2 manifest-only link and badging preserve the package/version, sole LauncherActivity launcher intent, and no permissions.
- Exact route tests rerun on staged Java source with canonical combined `libvoxelpreview.so` plus **test-only** host EGL helper (37 production JNI exports; no second engine). 103 actual JDK JNI/EGL assertions pass with the same 42 frames/4 moves/42 sampled reads/pixel digests as isolated native host test. Set `SOURCE_DIR=<android>/src/io/opencore/voxelpreview` and `HOST_JNI_DIR=<combined host library + classes directory>` for the same test on production source.

Root-authorized production-source application after staged independent review: exactly those seven new Java files and the three existing launcher/gate/manifest edits, no version bump in the integration step. Actual production-source reruns of all route/JSON/launcher/old relevant slot/finite/typed gates and SDK35 Javac+D8+AAPT2 pass, matching the stage counts/DEX size above. Release owner controls subsequent version bump, signing, packaging and publication.
