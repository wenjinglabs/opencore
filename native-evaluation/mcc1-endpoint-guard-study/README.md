# Exact endpoint inequality guard E (rejected source candidate)

This isolated follow-up pins the reviewed MCC1 coherent-cell C/D study.
C = borrowed checked admission + fused histogram/packed lanes; D = C
plus full exact 16-lane equality proof and single registry check for
genuinely equal block. E adds only a short-circuit condition before D's
full proof: if lane0 differs from lane15 the block cannot be uniform,
so immediately perform the original full per-cell validation; if
they match, **still** examine all sixteen lanes with OR(XOR) equality
before validating the common raw code once. Equal endpoints do not
imply equality. No unknown coercion, trust shortcut, stripped CRC,
wire change, registry change, schema or reservation change. E keeps
exact same authored terrain A for comparability, no production/SWD2.

## Exact gates

C/E new direct verification against untouched C:
4,915 valid exact canonical encodes and 20,131,840 recovered cells,
66,445 same unknown-code refusals, every single position in each 16-lane
block including middle with endpoints equal, wholly unknown equal blocks,
mixed/straddling block shifts and all65,536 raw u16 codes. Inherited original
A oracle: 336 wire encodes/1,376,256 cells each three decoders, 12,320
repaired/unrepaired mutation results, all raw IDs and foreign unchanged
output. E34 inherited actual owner/admission/controller/world tests pass.
Separate C/D/E actual complete scene state + canonical 223 initial/staged
wire captures byte-equal including 9 committed checkpoints/97 staged
sections, exact UI spawn, signed routes, constrained/refused and canceled.
Byte hash same previous original A
f7f28d0099235bfeb2d57135f9701af1aa0f0cdeeea02164d74de00171a1e6f5.
Only synthetic-host raw snapshots/results, no official Minecraft files.

## Normal paired timing

Persistent C/D/E same exact compiled source closure, one pinned CPU each,
all six possible orders exactly three times per work case (18 matched
triplets per case per affinity, every pair balanced9/9). 36 cases ×18 ×2 =
1296 complete matched triplets (3888 side rows; 3888 *derived pairwise*
comparisons, not independent). 432 summary statistics rows for three
paired comparisons × two metrics × two affinities ×36. Exact output and
same work for every arm. Prior nine raw distribution encode/reopens
plus aligned16, last-lane mismatch, alternate blocks, all256 coherent
blocks and added adverse middle-lane-only mismatch with equal
endpoints (encode). Raw256 sections/sample, actual 8 full operations/sample:
open and begin/stage-all/commit-or-cancel and teleport. Same boundaries as
prior study; exact UI-open path. Thread CPU + monotonic wall; exclude
process startup/IPC, setup/drop outside scene work. P95 nearest rank of
18=max, disclose both absolute and relative, median paired deltas and
wins. Host shared; unchanged reopen control variability demonstrates
noise/possible placement effects, not a source change in decode.
No physical ARM/FPS/battery/server claim.

Endpoint inequality shortcut **does not solve the mixed-path regression**.
Representative D→E CPU us per raw section:

|raw encode|CPU5|CPU7|
|---|---:|---:|
|uniform|2.484→1.510 (-39.2%)|1.477→1.161 (-21.4%)|
|8 aligned blocks|38.053→44.029 (+15.7%)|20.684→20.685 (+0.0%)|
|8 last mismatch|75.915→85.777 (+13.0%)|55.814→42.971 (-23.0%)|
|8 middle mismatch, equal endpoints|75.774→94.649 (+24.9%)|60.582→56.055 (-7.5%)|
|64 mixed|67.476→75.914 (+12.5%)|84.145→83.800 (-0.4%)|
|256 mixed|63.999→87.342 (+36.5%)|74.207→59.383 (-20.0%)|
|257 dense|79.461→92.883 (+16.9%)|40.279→48.114 (+19.5%)|

E only improves 5/13 actual medians on CPU5, 6/13 CPU7 relative
to D; even if some wins are large, complete scenes not robust.
Exact UI open CPU median D3.198→E2.816 ms (-11.9%) /
D2.514→E2.167 (-13.8%), but P95−42.1%/+30.4%. Far open CPU5
1.949→2.656ms (+36.3%) and P95+343.7%; far shift CPU5+35.6%/
CPU7+38.7%. Near cancel CPU7 +73.7%, odd teleport CPU7 +36.8%.
Some adverse tails opposite direction, exact all retained. Mixed
p256 vs C CPU5 +50.6%; guard did not fix intended problem. No direct
multiplication of prior study percentages or mobile extrapolation.
Full results `summary.csv` absolute CPU/wall every workload.

## Allocation, ARM and conclusion

108 separate instrumentation side rows, all36 triplet work/output/
allocation/reallocation counts and cumulative requested/peak/live backing
exact equal. No new heap or measured backing improvement, still
conservative reservation. Requested allocations only, excludes physical
allocator/RSS/total stack. ARM64 API29 cross-linked all three actual
diagnostic Rust ABI libs, all4 PT_LOAD16KiB. C/D/E encode body3084/2624/
2628 B, compiler frame5072 B all (not total call stack). Ordinary
NEON equality emitted in D/E, no explicit global target assumptions,
no mobile execution.

**Reject E even as preferred isolated candidate.** The exact guard
is semantically sound, but fails the intended robust mixed/actual
performance target. D remains the prior optional authored-coherence
candidate, not a general default, pending actual physical ARM.
Any whole combination with terrain B shall be independently measured
against original A and both individual changes, not inferred from
microbenchmarks.

Reproduce using `RUSTC`, `NDK_BIN`, optional `CPU1=5 CPU2=7 VERIFY_CPU=2`
`./run.sh /new/scratch/endpoint`. Hashes in `results/SHA256SUMS`.
