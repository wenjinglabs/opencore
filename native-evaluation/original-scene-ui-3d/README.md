# Isolated strict original 3D preview route, offscreen only

Source-only Java authority/ABI prototype for the exact reviewed
`original-scene-jni-3d` eighteen JNI methods and Info112 schema1.
No app/Activity/manifest or package change, no incompatible Info extension,
no production integration. Actual generated original synthetic multi-Y scene,
fixed 3×2×3 section window, no Minecraft Java/modpack, texturing, import, save,
network, edits, default framebuffer copy, Android device or physical display
claim. JNI adapter calls the frozen host fixture directly; no fake gameplay
controller or alternate native engine. Separate future explicit presentation
API and owned Android EGL lifecycle must be reviewed first.

## Strict Info112

Exact length, schema, expected positive lease and active/last generation,
identity/epoch/revision, phase/ticket and exact geometry of incoming section
set. Ready fields/sentinels, pending progress and successful begin serial;
fixed signed window limits ±1,874,999 X/Z, Y layers −64..62, radius1/height2;
anchor is **signed minimum** of each window axis, not centered offset.
Decode pose IEEE raw bits as finite f32/f64, exact double(anchor)+widened f32
global position and bounds; no global float cast. CPU logical budget policy
0/1 319,668 bytes/39 slots/2 jobs or constrained2 163,960/20/1, exact within-
snapshot resident/staged data and single-job accounting, checked peak and
metadata bounds. CPU counters prove revision=1+successful controls+commits+
current teleports, owner epoch=1+commits, exact pending and completion counts.
Renderer checked dimensions 1..512, profile/fault, exact inactive zeros,
named logical attachment, capped scratch/cache/diagnostic bytes and counters;
front/copy receipt identities and history, exact current and eligible flags,
reserved zeros. Info bits copied/immutable; **a historically CPU-current front
is not a new draw, actual EGL validity, swap, physical presentation or
driver memory**. Copy target private and same-size only. Parser checked
against actual both renderer modes, constrained profile, signed far coordinates,
context/fault and pending transitions.

## Typed route and authority

One route object persists per CPU lease, no duplicate native owner or
individual context recreation replacing CPU. Caller is trusted sole
serialized adapter, no other native mutators; actual owner ID/context
authority also checked by native. Explicit typed OpenTicket captures exact
foreground visit/open seed/profile/center/chosen local feet; worker must
reserve exact ticket before native dispatch. Positive lease not treated as
Ready until exact checked initial state. Missing Info: keep positive lease
and explicit read-only refresh; never retry Open on ambiguity. Seed is not
in Info; trusted adapter passes exact immutable chosen seed to JNI.

Attach on **actual current EGL owning thread**, exact one-use ticket for
verified inactive previous state; generation exactly last+1, new renderer
must start with empty front/copy/renderer counters and exact unchanged CPU.
Failed creation with native -13 active uncertainty keeps owner for actual
retirement; missing report after known allocation reconciles read-only
against exact generation and initial state. Context token is not UI display
success; even stale attach completion must keep authoritative owner for
safe teardown. No commands on unknown, fault2, stale lease/gen, or wrong
thread. No attack on native GL assumptions: contextLost requires trusted
actual teardown proof, not inferred from Java token or thread.

Foreground visit token and one command reservation: final exact fresh native
Info read before mutation, then same-current synchronized dispatch check.
Pause/foreground loss before that check cancels authorization; pause after
that linearization can overlap an already-authorized native operation.
Native operation may advance legitimate private CPU state; no stale UI
completion or guessed rollback. Every accepted result must be exact expected
post-command state, same owner/generation and horizon: revision increments
one for control/commit/explicit local teleport, owner epoch increments one
only for successful complete-window commit, ticket/specific target/staged
progress exact, KeepPose global IEEE bits + angles/velocity identical,
teleport matches exact chosen local feet and preserves angles/resets velocity,
negative CPU command refuses without committed change. Pending freezes
normal movement; can explicitly draw old committed scene, one incoming
section stage per command, explicit complete commit or explicit cancel; no
implicit staging/commit/teleport. Native failed draws may leave old CPU-current
historical front, but v108 and fresh route token must confirm actual new
draw in current visit/generation/revision. Copy requires exact fresh source
token, exact target and successful new copy sequence, not merely historical
flags. Copy target serial increments exactly per lease, independent of
generation. Actual private copy pixels compared to real complete offscreen
source, not screen. Reset only explicit recoverable fault, never automatic.
Missing post-command report allows exact read-only known-status reconciliation
without issuing any retry or new fresh UI token; contradiction/unknown native
exception fails closed, may quarantine the lease. Completion tokens are
one-use, current visit+exact state required immediately before UI publication.

Explicit release only actual exact owning current context; exact CPU state
must not change. Negative ContextLost and ordinary release preflight refuse
without state mutation. Actual -13 uncertain cleanup can retire some tracked
GL state but never publish a new verified receipt. Known context loss signal
must come **only after actual EGL teardown/loss** by trusted adapter (not mere
unbind, queue timeout, numeric handle reuse or failed lifecycle callback).
Successful retirement clears renderer/copy metadata, preserves CPU/pending
intent; missing observed report after known return is reconciled by exact
fresh read-only Info (never a new release/lost call). No hidden pending cancel
or close. After retirement, explicit CpuTicket for cancel exact pending token
or Ready close; stale queued operation no side effect, explicit scoped
CpuReceipt required for any current UI result. Authoritative lease may
remain quarantined if exact readback unavailable/conflicting; no forced close,
implicit reset, another open or fallback. This is a pure state model, not
proof of Android EGL destruction/timing or actual Activity callback ordering.

## Tests

`HOST_JNI_DIR=/path/to/frozen/actual-host-output ./run.sh` (JDK, actual compiled
host JNI fixture classes, Mesa surfaceless GLES3). Optional FULL=1 injects
strict parser into a **temporary copy** of original native full host test
without altering pinned source. Actual route checks both renderer profiles
+ constrained profile budget refusal, signed overlap/far teleport, explicit
blocked body commit, pending stages/cancel/retirement, exact old/new historic
front and actual RGBA+D24 independent reference pixels, copy colors+depth,
recoverable/uncertain native GL fault, wrong owner thread, stale scope,
lost Info after Open/Create/Draw/Release/ContextLost, exact read-only
reconciliation, and impossible-but-structural attach/refused-retire reports
quarantined. Synthetic contradictory native-report test uses separate exact
raw fixture cleanup after true EGL teardown, *not* a production recovery path.
Actual host no physical Android frame/power/performance claim.
No binaries, user assets or data committed.

See FUTURE-EGL-OWNER.md for design constraints only; default-surface native
presentation extension/owned Android EGL thread are separate subsequent tasks.
