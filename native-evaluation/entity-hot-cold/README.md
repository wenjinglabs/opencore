# Original synthetic entity hot-record/cold-metadata split

This isolated experiment pins the existing fixed integer entity-motion
source (not Minecraft physics), adding a two-vector representation.
32-byte hot AoS records carry position/velocity/age/grounded, 24-byte
cold metadata remains separately contiguous and is never read by motion.
The same exact shared horizontal and vertical functions, old grounded
flag, saturation and 20-step operation order. All logical fields including
original cold record compared after every untimed step and after measured
repetitions; reset/memory allocation outside the measured interval.

The full AoS baseline is 56 B/entity, the new split is also 56 B total
but only 32 B touched by the update loop. Existing SoA fused capacity
53 B/entity, different headers (24/48/216 B for AoS/hot-cold/SoA).
No process memory, allocator metadata, physical cache-miss, battery
or per-frame claims. Cold access comparison uses explicit synthetic
1/16 or every cold record; SoA path uses the existing entity accessor,
not a new optimal direct cold-only accessor. The workloads have no
entity interactions, AI, real physics, rendering or Java mods.

Reproduce `CPU=6 RUSTC=/path/to/rustc ./run.sh` and second available
CPU affinity; Linux thread CPU nanoseconds + monotonic wall, 12
balanced three-path groups per case, same exact input and reset.
Raw 288 rows ×2; `python3 summarize.py` retains paired medians,
worst ratios and wins. ARM64 object cross-build only.

**Do not replace default AoS.** Hybrid vs AoS CPU median mixed:
4,096 −1.65%/−19.63%; 131,072 hot-only −0.96%/−13.27%; 32,768
airborne −20.93%/+23.53%, grounded +4.14%/−13.63%, mixed hot-only
−3.66%/+6.70%, 1/16 cold read −13.76%/+4.26%. 131,072 1/16 cold
read +10.49%/−2.00%. Full cold reads in32,768 mixed −12.40%/−6.83%
here, but no stable overall gain and no total memory savings. Keep
existing default and test actual world/entity workloads before any
adaptive selection; results are scoped to this synthetic fixed-step
benchmark, not physical ARM.

Independent source oracle covered 19,087,248 exact full-field entity ticks,
including max262,144, boundary/grounding/age saturation, exact cold getter,
reset, capacity and invalid/MAX+1 refusals. All 576 raw rows/192 balanced
triplets, paired median/worst/wins, identical digests and exact capacity
values independently verified. No stable default benefit; preserve negative.
