# Exact occupancy bitmask and conservative density dispatch (rejected default)

Isolated original streaming cube mesher experiment, not current APK code and
not a separate engine. The direct reference is `../streaming-playable-host/mesh.rs`.
The candidate independently classifies center cells into 16-bit air/solid
masks for each (y,z) row (1024-byte temporary row storage). Unsupported or
missing is neither. Known-air neighbor bit masks determine visible faces;
known-solid prevents exposure; unknown yields deferred counts. Edges use
exact validated neighbor cells; above/below the single resident layer is
unknown. Scan y,z,ascending x with trailing-zero extraction, ascending face
order, same six vertices and RGB bits, same allocation growth/bound and
immutable raw registry/stamps. No greedy merge or approximated shapes.

Initial force-mask-only source `mask-only.rs` and historical raw bench
reproduced with `MODE=mask-only`; high-visible checker/sparse regress so
never enable globally. Held-out candidate `mesh.rs` also carries exact
direct reference fallback: sample64 fixed spread indices, only if at least
48 approved solid samples are possible enter mask setup; confirm actual
solid count >=3072 during mask classification, otherwise direct fallback
before any vertex emitted. The sample is performance-only, never a
correctness shortcut. It can mispredict adversarial patterns and add CPU
cost; the exact density check does not make it free. No retained adaptive
cache or timing state. Threshold/strides fixed before held-out tests.

## Evidence and reproduction
```sh
export RUSTC=/path/to/rustc
./run.sh /tmp/bitmask-verify
MODE=mask-only CPU=6 ./run-bench.sh /tmp/mask6 > /tmp/mask6.csv
MODE=mask-only CPU=7 ./run-bench.sh /tmp/mask7 > /tmp/mask7.csv
CPU=6 ./run-bench.sh /tmp/adaptive6 > /tmp/adaptive6.csv
CPU=7 ./run-bench.sh /tmp/adaptive7 > /tmp/adaptive7.csv
python3 summarize.py
```
Host Linux x86_64 Rust1.97, 16 AB/BA pairs per case each affinity; nine exact
resident sections, 108 builds per sample, prewarmed same capacities. Thread
CPU measured separately from wall, setup/readback excluded. Direct and
candidate exact stats, ordered float bits, capacities, final digest; initial
252 builds3,439,494 vertices, held-out324 builds6,051,474 vertices checked
against direct+independent reference and both masked/adaptive variants,
foreign registry and tiny cap fail. Portable final QA additionally uses
actual Mesa software EGL19 frames/364800 exact RGBA8+sampled quantized D24
pixels including a high-density original scene with mask dispatch and cache
reuse. No ARM/device benchmark; no actual Minecraft section data or FPS.

Force-mask CPU6/7 median paired changes: terrain −46.7/−41.1%, solid
−90.1/−86.7%, dense −45.3/−47.0%, aggregate −39.4/−42.9%, checker
+35.3/+18.8%, sparse −4.1/+35.4%, empty and unsupported noisy. For held-out
adaptive solid −88/−85.5%, dense −49.3/−43.6%, clustered −67.3/−74%,
aggregate −59/−36.9%; direct-fallback cases remain inconsistent (terrain
+14.4/−29.4%, empty +7.6/+10.7%, unsupported +23.1/−0.5%, checker
+0.3/+12.9%, sparse +14.8/−12.3%), adversarial sample +2.5/+7.8%.
Raw 256 initial and320 held-out balanced pairs with exact output checks
and absolute times in results. Multiple agents sharing a cloud host caused
substantial affinity/process variation; do not infer mobile performance.
The dense-only mechanism is promising when future resident ownership
provides exact trustworthy occupancy cheaply, but **reject both global
mask and sample-based switch as default** because representative fallback
regressions are unproven safe. Keep existing production and streaming proof
unchanged. No phone FPS/thermal/memory claim.
