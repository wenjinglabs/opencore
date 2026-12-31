# F256 actual control math attribution and unused horizontal work

New independent source-only study on actual original A finite
controller (not any B–E collision candidate, all those rejected
default). No production, cache/pose/format/schema changes,
no approximation of sin/cos, no renderer/durable validation
overlap. Goal: skip horizontal motion arithmetic when its
result cannot be observed; same original jump, action,
physics, input sanitation and pose processing.

Actual compiled A host bench OriginalSession::advance has a
sincosf call at its admitted movement flow before the dt gate;
actual A source step_shared computes normalized magnitude,
yaw sin_cos and velocities even zero sanitized dt (look or
zero-dt jump, then skips axis loop) and s=f=0 finite-yaw
idle (both move_axis calls immediately reject amount==0).
A ARM diagnostic imports sincosf; compile only, no run.
Separate P instrumentation counts original source work and
boundary clocks with instrumentation cost (not uninstrumented
speed or compiled call-count proof). Every exact actual route
end state digest must match.

Z candidate: preserve exact original angle update and dt
sanitization. If dt==0 (including negative zero), preserve
original jump standing check/set and apply_action, skip only
unused horizontal vector/substep math. Positive dt with both
sanitized input axes zero AND finite yaw sets velocities zero,
original move_axis rejects either sign of zero before state
or world access. Public legacy yaw can be externally changed
including NaN; retain entire old path for nonfinite yaw.
No use of mutable cache, no alternative trigonometry,
preserve used calculation order and existing action behavior.

N additionally uses exact squared sum >1 precondition for
sqrt, retains original sqrt>1 test afterwards (sum just
above1 can round sqrt back to1). Sanitized axes are finite,
sum in [0,2]; correctly rounded sqrt≤1 for sum≤1, so old
normalization would not divide. Rust official primary
[f32 sqrt contract](https://doc.rust-lang.org/std/primitive.f32.html#method.sqrt)
defines correctly rounded result; [sin_cos](https://doc.rust-lang.org/std/primitive.f32.html#method.sin_cos)
has unspecified precision; no guarantee of identical bits
across different platforms/toolchains, no substitution/cache
for any **used** trig. Actual same-toolchain state bitwise
test required including nonfinite and signed zero, boundary
rounding, dt-zero jump/actions and public legacy invalid
yaw. Complete verification/measurement below, no default.

## Actual original-source attribution, before candidate timing

Pinned A previously compiled host binary SHA in results;
normalized `A-advance-disassembly.txt` shows accepted
OriginalSession::advance direct sincosf at 0x3305b before
its later sanitized dt flow. No architecture-specific
handwritten code, no claim about physical ARM instruction
latency. Actual original source math work counted by
separate P instrumented on 12 routes×10,000 controls,
logical CPU5 and CPU7. All 24 exact counts/digests match
between affinities, and all seven original replay routes
also match prior original A. Clock/TLS probes themselves
add large overhead, are not a measured speed estimate or
actual physical libm dispatch count. Scope: sanitized
vector math block, excludes angle updates and movement.

|actual route|Z eligible skip both sqrt/trig|N sqrt skip|sum>1 but sqrt rounded exactly1|
|---|---:|---:|---:|
|idle|10,000|10,000|0|
|square|0|10,000|0|
|wall+jump|0|10,000|0|
|mixed|2,046|6,591|0|
|seam|10,000|10,000|0|
|edited|2,046|6,591|0|
|look-only|10,000|10,000|0|
|zero-dt jump|10,000|10,000|0|
|diagonal|0|0|0|
|fractional|178|7,855|178|
|nonfinite|6,064|8,838|12|
|alternating|6,000|8,000|0|

N still honors actual rounded threshold. In fractional
and nonfinite workloads there really are 178/12 inputs
per 10k where sum>1 but sqrt==1.0; a direct squared threshold
division without original mag>1 check is not an exact
substitution. All observed actual yaw finite after original
sanitation, but legacy public mutable yaw can be invalid,
covered separately and Z keeps old nonfinite movement path.
Extra workload ranges and exact control dispatch in
`math_routes.rs`. These are work opportunity counts, not
a percentage performance prediction.

## New exact actual/legacy truth (before timing)

Fresh A, Z and N all independently executed same source
`math_verify.rs`: whole **31,724,729 bytes** exact
byte-for-byte cmp, SHA
1b201e20142812460db8a1f16deca4cd6e3fd6b295df2c2bfe1d586eb25ae7ae.
All three oracle logs identical. Actual 120,000 finite
control states over all12 routes incl nonfinite and zero-dt
jump; each step pose/global position/scene/delta/pair/
inventory revisions exact binary. Full checkpoint committed
raw sections, exact NWP2 snapshot, owner counters and
logical budget. All 36 route digests match source P.
Only process owner identity normalized and checked as live.
Original generator/delta/pair/finite/session_scene code
identical shared-source SHA; no world schema changes or
modified collision path.

**Legacy direct original Game**: 24,000 controlled randomized
steps/actions on four deterministic synthetic seeds, including
raw input float bit patterns, signed zeros, zero/nonfinite dt,
nonfinite axes/look, action masks0..7, boundaries and
fractional/diagonal input. Separate512 instances with public
raw mutable yaw/pitch including qNaN/sNaN/+Inf/-Inf/max finite,
zero and signed zero and dt=0 or positive. Targeted actual
dt0 standing jump sets vertical7.6 exactly, dt=-0 successful
place from fixed clear ray and dt=0 successful remove with
both action bits (old remove precedence), original legacy
world revision, exact VXL bytes and matrix bits at
checkpoints/changed actions. Total284 changed actions.
No malformed-state normalization substituted: exact raw
bits match tested same toolchain/host including NaN outputs.

Independent normalization arithmetic comparator
1,091,761 fixed/boundary/random sanitized pairs, all output
axes bits identical; 1,975 cases sum>1 and sqrt rounded1,
explicitly preserved. Raw bits, signed zeros and subnormals
included. No claim arbitrary different-platform sin_cos
bitwise reproducibility (official precision unspecified);
used trig calls remain same original function/input sequence.
No change to public yaw assignment or f32 arithmetic,
no different SIMD math or fast-math flags. Current strict
host exact gate completed before normal timing.

## Complete normal-path A/Z/N actual controller timing

Fresh normal A/Z/N bench processes, virtual x86_64 Xeon
8573C/Rust1.97 LLVM22.1.6 opt3/codegen-units1, same fixed
tools. Separate pinned logical CPUs5/7. Fresh actual finite
Session setup per sample, matched warmup1000 controls per
case/arm, then30,000 actual controls each timed side. All
six permutations×3 per route/affinity. **432 balanced
triplets /1,296 rows /144 summary metrics**. Exact returned
control count and end-state digest each group. CPU thread
clock and wall monotonic, excluding setup/digest/drop.
P instrumented results not used in normal timing. P95
nearest-rank n18 = maximum sampled batch-per-operation,
not actual per-control latency. Shared virtual/cloud
contention/frequency/code-layout caveat, no physical ARM
performance, thermal/power, renderer/FPS, whole JNI/game
or user-device claim.

**Actual finite CPU median changes relative to A**, affinities
5 /7 (negative lower CPU):

|route|Z|N|
|---|---:|---:|
|idle|−12.12 / +3.78%|−4.94 / −2.76%|
|square|+25.53 / +7.33%|+12.84 / +7.50%|
|wall+jump|+12.33 / −0.70%|+9.17 / −2.56%|
|mixed|−8.62 / −5.34%|+19.86 / +2.04%|
|seam|−5.90 / −1.10%|+3.62 / −5.61%|
|edited|−5.20 / +1.36%|−6.89 / −4.02%|
|look-only|−24.94 / −3.73%|−18.04 / −0.55%|
|zero-dt jump|+5.03 / −26.93%|+1.62 / −15.46%|
|diagonal|+3.35 / −5.80%|−0.71 / −7.30%|
|fractional|+1.02 / +6.81%|−5.35 / +4.59%|
|nonfinite|+0.69 / −0.61%|−0.38 / −4.95%|
|alternating|+2.63 / −4.92%|+1.77 / −7.40%|

Look-only A→Z509→382ns /323→311ns and A→N509→417ns /
323→321ns per actual controller call. Paired medians also
present, CPU7 look-only paired Z+5.26%, N+2.96% (separate
median reductions not robust). Look-only all motion math
source-eligible; actual improvement modest/noisy, cannot
assume source removal = saved wall. A→Z mixed3.999→3.655µs /
1.318→1.248µs, N mixed3.999→4.794µs /1.318→1.345µs
despite source opportunity counts. No claimed root cause
for regression from branch/layout/cache/frequency; no
subtraction or exclusion of any samples.

Z CPU median −26.93..+25.53%, max −75.76..+107.84%;
N CPU median −18.04..+19.86%, max −72.54..+136.42%;
Z→N independent paired median range in raw summary,
separate N vs Z range −10.11..+31.17%, max −54.03..+190.68%.
Z wall median −26.91..+15.91%, max −76.06..+107.97%;
N wall median −17.96..+22.13%, max −72.89..+136.42%.
Adverse Z CPU7 wall+jump max+107.84%, CPU5 mixed
max+25.38%; N CPU5 zero-dt jump max+136.42%,
alternating max+68.88%. Square CPU medians regress both
affinities for both. No broad default.

Current static host A/Z/N benchmark symbols show original
`OriginalSession::advance` size1740/1881/1881 bytes.
Both used sqrtss and sincosf instructions/calls remain
for nonzero cases. Exact compiled executable hashes and
selected static instructions in `host-math-advance-static.txt`,
not actual runtime dispatch/call counts. No architecture-
specific approximation/manual vector intrinsics or
runtime ISA assumption.

Separate actual Rust global allocator probe, all three
×12 routes×10,000 controls: **36/36 zero** alloc/realloc/
free/cumulative requested/net/peak incremental heap, exact
route state digests equal P and full oracles. No new fields/
map/cache or retained state, no stack/RSS/physical memory
claim. Profile/allocator/oracle summary checker PASS.

**Decision: reject universal Z/N optimization as default.**
Correctness and source work opportunity are real; broad
CPU timing and tails fail. Keep evidence as source experiment.
A future separately measured exact explicit camera-only
call route might avoid universal movement branches entirely
but neither this data nor micro instruction count proves
that improvement. No default or production edit.

Actual isolated diagnostic Rust-ABI Android ARM64 API29
DSO cross-links completed Z/N with NDK Clang18.0.3, AArch64
ELFs four PT_LOAD each 0x4000. Pinned actual A diagnostic
4,640,368B; Z4,640,528B (+160B), N4,640,544B (+176B),
unstripped, not APK install size. Actual Z SHA
6e86fbcaa53d9b9b3567160c5d148d6e9ce81ee64d8aa0e56bd3c11250bbb8bc;
N SHA
95845192ad6ac510bd804760b33950be9dc30b87287bb36a7ee3dd9b6b6baf06.
Two diagnostic exports, advance code and sincosf reference
remain. Pinned previous exact A ARM diagnostic reused for
reference; fresh script compiles all3. Cross-link only,
not device execution or production ABI library.

Both candidates inherited49 actual finite/core/world/
controller/storage tests with overflow checks and Mesa
surfaceless software EGL **49/49 Z and49/49 N**; actual
finite signed seam craft/place, exact pair reopen same
pixels, failure/transition checks. No actual Android
graphics test. Exact old caller and game outcomes retained.

Reproduce full source-only study:

```sh
RUSTC=/path/to/locked/rustc NDK_BIN=/path/to/ndk/llvm/bin \
  CPU1=5 CPU2=7 VERIFY_CPU=3 ./run.sh /path/to/fresh-scratch
```

Fresh script compiles pinned original A, separate P and
Z/N (no collision candidate), verifies whole byte equality
before normal timing. All generated executables/full state
captures scratch only; checked source/raw count/timing/
verification log + hashes retained. No user data or
production edits. Earlier WIP and source-attribution
checkpoints retained in Git history, superseded by full
final source/results SHA manifest.
