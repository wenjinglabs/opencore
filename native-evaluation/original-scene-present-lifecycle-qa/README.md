# Independent original 3D JNI explicit EGL lifecycle stress (host only)

This is an isolated independent test of the exact approved **18+4 original scene JNI**
candidate, not a production change or Android screen. It loads the actual combined x86_64
host DSO from the native candidate's separately verified build. No additional ChatGPT/Codex
tasks, device, accounts, file import, Minecraft client or assets. All scene content is the
existing authored original multi-Y seed41. No new native engine/bridge source is modified.

## Reproduce

Build the actual candidate host fixture per
`../original-scene-present-jni-3d/README.md` (and its pinned source chain).
The source-only test compiles exactly two Java source files against that candidate's
actual fixture classes; it does not mirror JNI declarations or replace the renderer.
The test-only C DSO independently reads **current actual** EGL display/context/draw/read
surface configuration, dimensions and color/depth/stencil/sample/render-buffer attributes.
It issues no swaps, does not allocate EGL resources, never exports raw handles, and is not a
shipping artifact. Actual EGL owning helper is the separately reviewed candidate's host-only
`Scene3DPresentHostEgl`, which creates two exact-config real pbuffers and explicitly
destroys both and their context. Shared host display initialization remains intentionally
outside individual generation lifetimes.

```sh
bash launcher-core/native-evaluation/original-scene-present-lifecycle-qa/run-host.sh \
  "$VERIFIED_CANDIDATE_HOST_OUT" "$EXPECTED_HOST_DSO_SHA256" "$NEW_OUTPUT"
python3 -B launcher-core/native-evaluation/original-scene-present-lifecycle-qa/analyze.py \
  "$NEW_OUTPUT/report.jsonl"
```

The launcher requires a caller-supplied exact host DSO digest and fresh scratch path, records
the actual JNI fixture classes/header/test helper hashes, runs Java21 `-Xcheck:jni` with
surfaceless llvmpipe GLES and a 240s outer timeout. SHA256 of the actual loaded final combined
host DSO: `236f010daebccbefce3eefd34cc00559043fa4d45954e3228708eb443a388f8a`.
See `results/inputs.sha256` for other exact actual inputs. Candidate native source/build
proof remains with its separately reviewed 74-export ARM64 packaging study (no independent
physical Android execution here). All reports are only sanitized aggregate synthetic
counts: no raw pixels, addresses, host directory names, credentials, user or device data.

An early harness compilation failed because local JDK header was not installed; the verified
candidate host header was used. Two early runs stopped correctly because the independent
test mis-indexed named memory slots 78/79 (actually logical renderer GPU peak/cache CPU);
actual raw 73..82 values confirmed expected caps and the independent test was corrected to
use cache CPU79/GPU80. Native code unchanged. Two complete subsequent real runs passed;
only final expanded per-generation-source result is included. No failed run treated as proof.

## Actual sustained lifetime route

Both profiles retain exactly one CPU lease at a time: profile0 existing 2 MiB logical cache
cap and profile1 explicit diagnostic-only; same owner/controller/sections/quality and authored
world. 3600 nominal f32 1/60 fixed movement steps per profile, six actually walked/jumped
stairs crossing Y section boundaries, 42 look calls, 66 actual jump requests, 48 committed
XYZ shift/return operations and five explicitly chosen far signed teleport targets.
All 3600 committed global/local pose, signed center/anchor, epoch/revision traces compare
bit-for-bit across the two configurations. Separate generation/lease IDs are not assumed equal.

Thirty independent **actual owned EGL generations** per route, 29 retire/destroy/create
cycles across repeated exact 160×120,127×95,64×64,256×128 sizes. This is explicit recreation,
not in-place native resize or physical phone callbacks. Before retirement, exact native
default route must retire (renderer release with live route refused), then actual renderer
release, then actual caller-owned context and two surfaces destroyed. Independent current-query
must report no current context/surfaces. New generation must be greater, creates explicit
private offscreen targets at exact new dimensions, same-size route acquired only after
actual EGL/config validation. New gen cannot take over an active prior one, and wrong
native requested size is rejected instead of scaling.

Five transitions each deliberately stage a real section before retiring the current
generation. CPU committed pose/epoch/revision, pending target/ticket/staged count and
reservation ledger exactly unchanged through route retirement, renderer release,
actual destruction, new EGL creation and new native generation. New generation stages
remaining exact sections and explicitly commits against actual owner gate. No implicit cancel,
no staged geometry or unverified takeover. Old generation draw/swap/control/stage/retire and
stale prior-gen context-lost callback refused; old route serial cannot present or retire
new generation even with current generation supplied. Every refused stale callback leaves
full 132-slot report unchanged.

Per profile, 204 complete actual offscreen draws and 204 accepted explicit
`eglSwapBuffers` calls. Every accepted call checks exact current source+CPU+owner epoch,
valid actual equal-size route, expected previous accepted count CAS, increment exactly
one request, blit-attempt, swap-attempt and completed, no refusal, exact receipt/source
sequence and logical color traffic. Actual same-context wrong read/draw and both foreign
same-size surface pair refused 18 times with zero actual swap acceptance, then restore exact
leased surface. Stale CAS, wrong scene/front/ticket/route and invalid controls cannot mutate
old verified source/CPU. At every 160×120 draw, exact actual complete RGBA8+D24 source bytes
match the existing separately approved independently flattened reference renderer,
and test-only pre-swap default color bytes match the exact complete private source.
102 such frames per profile =1,958,400 exact pixel positions each. Other dimensions
validate actual independently queried dimensions/config and accepted receipt/counter
semantics **only**: no byte-oracle claim for those dimensions. Across all dimensions each
profile accepts exactly 3,621,986 surface pixel positions (28,975,888 logical RGBA read+write
bytes). A pbuffer swap means the actual EGL call succeeded; it does not physically display.

### Actual error and timeout contracts

Separate dedicated contexts exercise actual injected GL failure after color blit and
actual EGL_BAD_SURFACE swap-call failure, each with an actual pending staged transition.
GL failure increments attempted blit but no swap attempt; actual EGL failure increments
blit and failed swap attempt; neither increments accepted count. Accepted receipt cleared,
retirement uncertainty latched, prior complete private front RGBA+D24 bytes untouched,
committed and pending owner receipts preserved. Same-context false retire/release/new-gen
takeover refused. Trusted ContextLost signal **not issued** until actual owner thread
successfully destroys/unbinds context and surfaces and read-only query confirms no current.
Fresh generation thereafter resumes actual explicit commit (GL case) or cancel (EGL case).
No claim that failed default-surface color bytes rolled back.

Actual separate GL owner thread delivers a physical pbuffer swap-call result to native,
but deliberately holds Java reply behind a latch. Waiting caller actually times out with
40ms bounded Future wait; authoritative shared native report shows acceptance.
Caller has independent unrelated live EGL context, but new generation creation,
wrong-thread route retire/renderer release and CPU close all fail, no report change.
No inferred ContextLost on timeout (that trusted protocol is not a proof of remote loss).
Only actual old thread explicitly retires route/renderer and destroys EGL before new
generation can attach. Old expected count CAS retry refused; held result delivered later.
Old worker remains alive, creates unrelated context and late callback draw/swap using old
generation refuse while new actual owner remains exact. Bounded 15s latches/join and
240s outer process timeout test; no forced ownership takeover.

## Named budgets, source-only aggregate

Every observed ready owner has exact18 committed sections (147,456 B), 18 slots, no staged
payload/job; pending reservation checks stay within declared fixed caps. Maximum across
all 60 actual gen records: 311,416 owner reserved, 2,232 metadata; separate proof scratch
393,216 plus inline proof metadata8,104; separate two RGBA8+D24 private attachment logical
bytes524,288 at max256×128. No optional private-copy target was allocated.
Existing profile0 cache CPU peak402,112 and old+incoming logical GPU peak1,192,320
(within original cap2,097,152); profile1 both cache zero. Both diagnostic scratch peak196,608
and old+incoming logical GPU peak267,264. Native default transfer adds no attachment
allocation and reports logical color traffic only. Real driver allocation, stack,
JNI/JVM/Java heaps, RSS/PSS, physical GPU memory, compositor, energy and phone thermal
are not counted by these native named budgets.

| exact count | profile0 | profile1 |
|---|---:|---:|
| fixed logical steps | 3600 | 3600 |
| actual EGL generations / retire-recreate | 30 / 29 | 30 / 29 |
| pending retire-recreate | 5 | 5 |
| complete draws / accepted swaps | 204 / 204 | 204 / 204 |
| actual 160×120 source+transfer exact frames | 102 | 102 |
| stale prior-gen/route callbacks refused | 208 | 208 |
| designated invalid/actual foreign surface refusals | 89 / 18 | 89 / 18 |
| cache / diagnostic draws | 196 / 8 | 0 / 204 |

Actual wall windows around JNI draw calls, native swap calls and explicit resize operation
include host JVM/JNI/assertion/test capture work and are not controlled comparative timings.
Observed final aggregate profile0 draw3.460s / swap1.753s / resize1.192s,
profile1 draw5.156s / swap3.676s / resize2.105s. Machine nonexclusive and varying EGL
dimensions/actual context reinitializations; no FPS, display/presentation latency,
causal hardware speed or default policy recommendation. The route is nominal logical60Hz
with no real-time pacing.

Raw bounded 64-line report contains direct native per-generation counter/memory
aggregates for all 60 generations. Independent offline analyzer reconstructs exact
draw/resize/checkpoint/foreign-refusal and pending-retirement schedule, totals and
logical pixel traffic, every integer/type/cap/schema, confirms route summaries,
requires exact actual failure+timeout end marker. It is a structural checker, not
runtime attestation. Five analyzer tests include23 hostile field/scope/type/cap/schedule
mutations, escaped duplicate JSON keys, partial/duplicate rows and max-file cap.
Final Java `-Xcheck:jni` reports 1,542,804 checked predicates and no errors.
No Android activity/UI lifecycle or real screen proof; future separately owned explicit
EGL thread needs actual device surface checks. Do not integrate or claim ship readiness
solely from this test.
