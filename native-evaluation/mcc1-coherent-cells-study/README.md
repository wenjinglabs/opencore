# MCC1 coherent cell validation (source-only)

This distinct experiment pins the previous exact C checked-admission codec,
keeps actual original terrain, CRC IEEE/runtimed ARM feature detection,
registry, wire/schema, save/persistence, SWD2, metadata/admission budgets,
decoded owner/controller and renderer unchanged. No production changes.
"Coherent" means exact equal cell codes in a contiguous sixteen-cell block;
it is not a semantic, guessed or compressed validation bypass.

## First attribute actual C after packed decode improvement

Separate `--profile` trees instrument actual OriginalSession complete
sections at non-overlapping encode unique-domain/count, palette/packing
(including output allocation), dominant, encode CRC, parse header,
parse CRC, parse payload validation, hot allocation, decode, terrain
fill boundaries. Other = elapsed minus those intervals, i.e. remaining
ledger/admission/planner/lifecycle and timer overhead, **not** pure mutex or
metadata cost. 13 actual workloads (near/far/odd open, complete shifts
commit/cancel, teleport, exact UI-default open), 8 samples each, four
actual operations/sample, 2 affinities separately. Do not compare actual
profile timings to normal timing, clocks disturb costs and caches. No
exact attribution for the tail of a different run. Each row sums exactly
and same per-workload work/digest. No sample skipped.

Median of 13 per-workload median CPU shares, independently (not
an additive partition of one individual observation):

|variant / CPU|raw ID count+validation|terrain|pack|encode CRC|parse CRC|parse payload|hot alloc|decode|
|---|---:|---:|---:|---:|---:|---:|---:|---:|
|C 5|20.33%|32.93%|1.79%|0.68%|0.65%|4.31%|1.47%|0.49%|
|C 7|15.19%|35.69%|2.67%|0.90%|0.78%|2.35%|4.13%|0.62%|
|D 5|2.08%|38.93%|3.65%|1.14%|1.03%|2.43%|3.76%|0.78%|
|D 7|2.05%|38.18%|3.77%|1.02%|0.98%|2.90%|2.41%|0.79%|

C remaining median share 4.88%/3.46%, dominant1.40%/2.16%,
header0.10%/0.11%. The largest non-terrain target is now repeated raw
domain/unique membership. CRC is not priority and isn't changed.
D profile is separate, observational, not paired CPU speed. Absolute times
and all components in raw CSVs and 104 summary metric rows.

## Exact bounded D change

For each 16-u16 block in the 4096-u16 caller array (exactly 256 blocks,
no remainder), first read **every lane**: OR of all `lane XOR first` is
zero iff all 16 exact raw u16 values equal. Only then perform the same
registry membership + unique-bitset insert once for that exact identical
value. Even uniformly invalid codes fail. Mixed blocks use original
per-cell validation and bitset insertion, not a sampled/predicted shortcut.
No reliance on a palette/unknown default, no new allocation or raw exposed
mutation. Wire uniqueness is same set of known raw IDs; sorted palette,
exact indices, all CRC and output bytes unchanged. Checked borrowed
parser/decode from C remains exactly the same code. D has no new heap or
named backing. All parts checked by domain test before any indexed
membership access; only all-equal duplicate work deduplicated. Safe Rust
compiler can vectorize full comparisons, no explicit intrinsics/runtime
global ISA assumption.

D vs exact C:
* dedicated oracle 4,915 valid encodes and 20,131,840 exactly recovered
  cells; 66,445 checked unknown-code refuses. Every one of the16 lanes
  in each of256 blocks independently hostile, invalid wholly equal
  blocks at every location and all65,536 raw u16 values, exact mixed,
  alternate, coherent and straddling block shapes, full palette/dense
  boundaries. Exact C/D bytes and adaptive decode.
* additionally prior baseline codec oracle against unchanged A:
  336 wire encodes/1,376,256 cells each3 decoders,12,320 repaired and
  unrepaired mutation comparisons, full raw code domain, foreign and
  unchanged output. 34 actual inherited planner/owner/budget/controller/
  world tests passed.
* actual C/D full state and 223 original canonical wire captures
  byte-identical against each other and previous approved A/B/C result
  SHA f7f28d0099235bfeb2d57135f9701af1aa0f0cdeeea02164d74de00171a1e6f5.
  Nine committed checkpoints/97 staged sections plus UI/negative/
  constrained cases, normalized process owner ID only. No saved
  material/world file shipped.

## Normal timing and separate heap gate

Same actual approved C pipeline vs D. A/B notation in CSV means C/D order,
16 balanced pairs per case/work/affinity (AB8/BA8), alternating order in
persistent separate host executables pinned to same one logical CPU.
CPU thread and monotonic elapsed, no startup/IPC in timer. 256 raw completed
sections or 8 actual complete operations/sample (setup/drop outside actual
scene work). Every row checked exact work and full-state/raw-wire digest.
35 workloads incl four added coherence/adverse variants, 1120 pairs
across CPU5/7, 140 normalized summary metrics. Raw CPU/wall per-section
and actual per-operation absolute medians, paired changes, P95=max
(n16), wins. Affinity labels not types of mobile CPU; host shared/load
and timing variability; no cherry picking. Reopen unchanged controls
are deliberately included and exhibit substantial mixed noisy tails
(e.g. p16 CPU7 median +59%, uniform median near-flat but P95+2582%);
we cannot infer cause from these measurements or claim physical
ARM timing.

Representative CPU medians (us/section):

|raw encode|C→D CPU5|C→D CPU7|
|---|---:|---:|
|uniform|16.242→0.849 (-94.8%)|15.357→0.814 (-94.7%)|
|2 codes sparse|17.547→7.331 (-58.2%)|22.887→6.140 (-73.2%)|
|8 codes exact16 aligned|23.479→8.171 (-65.2%)|23.808→7.176 (-69.9%)|
|8 codes final-lane mismatch|19.986→20.310 (+1.6%)|22.520→23.102 (+2.6%)|
|64 mixed|29.496→34.330 (+16.4%)|32.478→36.754 (+13.2%)|
|256 mixed|19.033→25.510 (+34.0%)|25.950→29.632 (+14.2%)|

Actual CPU ms per complete operation, 24/26 medians improved:
|work|C→D CPU5|C→D CPU7|
|---|---:|---:|
|near open|1.044→0.647 (-38.1%)|1.201→0.965 (-19.7%)|
|near full shift|0.893→0.517 (-42.1%)|0.992→0.686 (-30.8%)|
|near cancel|0.948→0.746 (-21.3%)|0.705→0.724 (+2.7%)|
|far full teleport|1.304→0.848 (-34.9%)|1.486→1.200 (-19.3%)|
|odd open|1.127→0.886 (-21.3%)|1.937→2.346 (+21.1%)|
|exact production UI open|1.637→1.380 (-15.7%)|1.301→1.015 (-22.0%)|

UI-default P95 CPU−34.4%/−27.2%, near-open CPU7 +10.3%, near cancel
CPU5 +0.8%, far teleport CPU5 +6.4%, odd shift CPU7 +5.9%. Mixed
encoder adverse/tails remain, e.g. p64 mixed +61.6% P95 CPU5,
p257 dense +75.5% CPU7. All wall values in summary. Absolute
values differ from other studies due to host conditions; compare only
paired rows, never multiply cross-session percentages.

70 separate allocator rows exact equality across 35 C/D workload
pairs of same work/digest, allocation/reallocation counts/requested
cumulative and peak, begin/end live backing. No allocation changes or
memory benefit. The prior instrumented allocator counts only
requested backing (not allocator overhead, physical RSS/stack or
temporary old+new internal reallocation). Conservative reservations
remain exact.

ARM64 API29 cross-link: all4 PT_LOAD 16 KiB alignment; C encode body
3084 B, D2624 B; compiler prologue frame5072 B both, not total call-chain
stack. D disassembly includes ordinary NEON equality compares; no evidence
of speed on physical ARM, no global target extension or CRC change.

**Reject default/adaptive selection across arbitrary sections from this
evidence.** Coherent D is a strong optional authored-terrain physical ARM
candidate, with important adversarial mixed regressions. No change to
production, no mobile CPU/FPS, screen, battery, or RSS claim. Future
refinement can cheaply reject unequal endpoints *before* full comparison,
but must still prove every lane equal before coalescing and rerun exact
matrix and mobile gates. No such change is in D.

Reproduce from this pinned source tree:
`CPU1=5 CPU2=7 VERIFY_CPU=2 RUSTC=/path NDK_BIN=/path ./run.sh /fresh/scratch`.
Only exact verification should repeat byte-for-byte; host timings may vary.
Hashes in `results/SHA256SUMS`.
