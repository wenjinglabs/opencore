# F256 explicit camera-only look route Q, no movement branch

Separate final control-math follow-up on exact frozen original A
of `finite-control-math-study` (A/Z/N source/results SHA06595184…).
Z/N global unused math guards safe exact but broad CPU/tails
regressed. Q specializes only already-explicit
OriginalSession::look (old dt=0,s=f=0,action0), no new
branch or changes in Game::step_shared, legacy step or
generic movement API. No pose cache, generator/schema,
world/owner/collision/ray/edit/stock changes, no production
or default. Goal evaluate one exact camera-only call route,
not another engine or approximation.

Generator adds Game camera helper using the **exact pinned
two existing angle assignments** from original step_shared
and asserts whole original step_shared remains byte-identical.
No change to those expressions, nonfinite input sanitation,
clamp/rem_euclid, raw external invalid state behavior.
Same WindowSession pending gate as old step; no axis/ground/
jump/action call in original dt0/action0 path (old h=0,
action&4 false, apply_action(0) returns Ok(false) without
world access). OriginalSession::look separately retains
original pending refusal, checked fresh revision, window
result mapping, revision commit, saturating steps and look
request counters (jump false, no jump count), same Ok/Err.
Outer finite ready/stale/pending/generation and NWP2 policy
checks unchanged. Existing movement advance untouched.

Test-only cfg(camera_oracle) fault setter compiled only in
A/Q independent oracle (invalid raw pose/angles, revision
overflow, saturation). No new production mutable escape.
Same actual normal full12-route finite/legacy oracle and
boundary checks pinned, plus explicit pending/revision/
ground/velocity/pose/horizon/stock/pair checks. Compare
fresh paired A/Q current host; not prior batch. No Android,
physical FPS, full-game performance or default claim.
Complete results below.

## Exact full actual state and camera authority gate

Current Q same prior exact original math oracle executed:
120,000 finite control states/12 routes,24,000 legacy controls,
512 public raw invalid angle cases, targeted dt0 jump and
actual successful place/remove,284 changed actions,
1,091,761 normalization bitwise pairs incl1,975 rounded-one.
Full 31,724,729B Q current state **byte cmp exact** to pinned
previous original A SHA
1b201e20142812460db8a1f16deca4cd6e3fd6b295df2c2bfe1d586eb25ae7ae.
All12 end digests incl nonfinite/signed zero. Original
step_shared captured1614B exact SHA
0fce8eb9f62b549382fdb3110db27bee6e51f6b01c0bc3a59707e0e6344f9662.
Additional source checksum exact legacy Game impl,
OriginalSession::advance and WindowSession step captured
source (no movement branch); finite, generator, delta,
prepared, pair and world files whole bytes equal. New
camera helper only mechanically two original lines.

Independent additional camera authority oracle freshly
executed both A/Q: **228,410B exact** SHA
d01a3efbde0a599903e4911485a5de73770f88a19083722e56dd73352b3fea78.
512 actual direct original raw-control looks,400 test-only
invalid raw pose/yaw/pitch cases incl NaN/Inf/signed zero,
pending/partially staged/cancel/commit refusal, revision
MAX and pending-precedence/saturating counters, exact
ground and zero-dt jump vertical velocity preserved,
actual finite stale/pending exact outer guard, current
look scene-only revision and unchanged NWP2/stock. Direct
camera oracle records exact pose, revisions/counters/phase
and digest of committed raw cells+stamp generation/revision/
metadata revision/tag; not complete raw arrays or explicit
dirty/pinned bits in this direct digest. Full prior actual
math oracle checkpoints compare all committed raw cells,
dirty/pin flags and NWP2 bytes exactly. Source shows no
owner access in Q look body. Test-only pose/revision/counter
fault setters gated cfg(camera_oracle), no normal build
mutable escape. Initial inexact synthetic X/Z8.2 rebase
correctly refused Precision on both original A and Q;
fixture changed to publicly teleported quarter-cell
coordinates for valid shift tests, no behavior change.

## Complete fresh matched normal A/Q timings, no default

Same virtual x86_64 Xeon8573C/Rust1.97 LLVM22.1.6
opt3/codegen-units1. Reuse exact already compiled original
A normal math bench from earlier pinned study; fresh
current paired timing with Q, same source fixture and
workload. Logical CPU5 and7, per-arm persistent processes,
fresh actual Session per sample, matched warmup1000,
then30,000 actual local controls per side. Each
case/affinity18 balanced pairs (9 AQ/9 QA).
**432 pairs /864 raw side rows /48 summary metrics**.
Exact counts and route end digests each pair. Thread CPU
and monotonic wall, timing excludes setup/digest/drop.
P95 n18 nearest-rank=max sampled batch-per-op, not actual
single-control latency. Shared virtual host/code-layout/
frequency variance; no causal claim from noisy tail,
no device FPS/thermal/power or whole JNI/game timing.

|actual route|Q CPU median change vs A, affinity5 /7|
|---|---:|
|idle|+3.10 / −0.77%|
|square|+0.47 / −5.89%|
|wall+jump|+3.29 / +0.10%|
|mixed|−4.22 / +4.25%|
|seam|−7.01 / −0.33%|
|edited|+7.87 / +1.72%|
|look-only|−9.03 / −14.74%|
|zero-dt jump|−7.64 / −0.31%|
|diagonal|+1.51 / +2.13%|
|fractional|+7.90 / +3.34%|
|nonfinite|−5.08 / −3.04%|
|alternating|+12.40 / −6.64%|

Pure look A→Q258→234ns /273→233ns per actual
local look call; CPU paired median −12.93/−14.74%;
sampled batch max **+12.34/+39.29%** (adverse).
Other routes (some no look, some mixed) retain original
movement function, still measured mixed/noisy.
CPU5 edited+7.87% median/max+45.46%, fractional+7.90%/
+67.72%, alternating+12.40%; CPU7 diagonal max+109.34%.
Do not claim cause from instruction/code layout (no direct
measurement) or subtract movement noise. Actual CPU
medians −14.74..+12.40%, max −51.41..+109.34%.
Wall medians −13.65..+12.40%, max −51.41..+109.34%.
No favorable sample selection or cross-batch percentage
comparison to prior Z/N.

Separate current Q allocator instrumented12×10k controls,
prior exact A same-scope reference; **all24 rows zero**
alloc/realloc/free/cumulative requested/net/peak requested.
Exact end states and digest vs pinned prior original P.
No new retained metadata/cache/fields; preserves memory
budget, not total stack/RSS/power claim.

**Decision: reject Q as default and close this control-math
family.** Look median decrease on both affinities is real
in this host batch, but modest absolute24/40ns per
controller call and adverse tails both, movement mixed.
No new default or production edit. Stop further variants
of this path; choose distinct independently attributed
bottleneck, not another motion/camera/physics variant.

Current Q inherited actual finite/controller/world/storage
tests with overflow checks plus Mesa surfaceless software
renderer **49/49 PASS** (actual pair reopen same pixels,
signed finite craft/place/edit and failure/transition).
No Android screen evidence. Actual isolated API29 NDK
Clang18.0.3 AArch64 diagnostic Rust-ABI DSO4×PT_LOAD 0x4000,
4,640,400B unstripped (+32B vs prior verified exact A),
SHA
ffb6eefdaabedd898de6f4a34bf73ad24d8773420d657c3b1e9b8e4bbbbb0aad.
Two diagnostic exports, no production ABI/library or
actual ARM execution. Fresh script compiles both; current
reference A exact prior verified diagnostic reused.

Reproduce full exact source-only A/Q:

```sh
RUSTC=/path/to/locked/rustc NDK_BIN=/path/to/ndk/llvm/bin \
  CPU1=5 CPU2=7 VERIFY_CPU=3 ./run.sh /path/to/fresh-scratch
```

Fresh script builds both A/Q and compares full actual
state and camera captures before normal timing. All input
source manifests pinned exactly. Raw captures and binaries
scratch only, outputs source/raw timings/build/test evidence.
No user data, no production changes. Prior WIP checkpoint
superseded by exact final manifest (Git history retained).
