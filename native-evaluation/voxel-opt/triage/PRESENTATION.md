# Real-phone presentation evidence (offline only)

Sustained callback JSON samples every fourth successful rendering callback.
It measures work/interval/CPU at that boundary, **not displayed frame
timestamps or GPU utilization**. A periodic workload aligned with the
sampling stride can evade a sample. Do not convert callback duration
quantiles to displayed FPS. The cloud's llvmpipe headless exact-pixel
tests are correctness evidence, not actual phone graphics performance.

For a future **explicitly authorized test on a phone**, [Android frame
rate guidance](https://developer.android.com/games/optimize/framerate)
documents a SurfaceFlinger timestats acquisition and per-layer
presentation intervals. It is device-wide instrumentation; do not clear
or enable remotely without the operator's agreement. Keep any raw dump
local/private (other apps may be listed). On an authorized device run
a controlled same-duration, same scene/resolution/quality/refresh/
power/thermal route. The operator can use:

```sh
adb shell dumpsys SurfaceFlinger --timestats -clear -enable
# Run game-only controlled foreground route; mark start/end, no switching.
adb shell dumpsys SurfaceFlinger --timestats -dump > private-sf.txt
# Stop instrumentation when testing ends according to operator's setup.
adb shell dumpsys SurfaceFlinger --timestats -disable
```

Identify exact game GLSurfaceView name from the local dump; never guess
based on layer count / highest FPS, never use launcher window, system
panel, parent layer or global display present histogram. Keep capture
separate for A/B and do not mix layer generations or rate slices.
If exact layer is absent/ambiguous, or capture duration and route cannot
be verified, report presentation timing unmeasured.

The offline parser requires the exact selected layer name and known
own activity. Example (replace **actual** suffix locally):

```sh
python3 -B present_stats.py private-sf.txt \
  --activity MainActivity \
  --layer 'SurfaceView[io.opencore.voxelpreview/io.opencore.voxelpreview.MainActivity]@0(BLAST)#31'
```

Strictly accepts one selected record with matching package, count,
complete ordered 85-bucket histogram, and optional consistent
bucket-derived average FPS. Only supported numeric SurfaceView suffix syntax; no arbitrary suffix or prefix/fuzzy match or aggregate across
duplicate names. Both recognized layer-local spelling variants supported.
No raw dump output, other names, unique device ID, automatic upload,
callback substitution, or command execution in the parser.

[AOSP source TimeStatsHelper](https://android.googlesource.com/platform/frameworks/native/+/refs/heads/main/services/surfaceflinger/TimeStats/timestatsproto/TimeStatsHelper.cpp)
(blob cbbcb914692cd6f5e5cbec4ebd57bef84fe06fcc as reviewed) inserts
nonnegative integer-ms deltas at the first bucket not less than the
delta; the last bucket saturates all greater values. Consequently the
output reports nearest-rank P50/P90/P95/P99 **integer-ms bin bounds**
and an unbounded upper tail when the last bucket contains that rank,
not falsely exact raw nanoseconds. The optional reported average is
derived from bucket labels; it is not independently calculated from
raw presentation timestamps. Interval count may differ from total
layer frames and the tool exposes both. Insufficient, vendor-modified,
or incompatible input is unmeasured, not estimated. Source scope not
verification of a particular Android vendor build.

Generic app FrameTimeline tracks are not a substitute: [Perfetto
FrameTimeline documentation](https://perfetto.dev/docs/data-sources/frametimeline)
currently explicitly notes SurfaceView coverage is unsupported.
Keep CPU callback metrics, sampled PSS/thermal observations,
presentation histograms and actual quality/scene provenance separate.
Capture duration, dropped frames, physical power/temperature and
cross-device results require independent evidence. Six synthetic
parser test groups passed, including ambiguous/foreign/wrong histogram,
saturation, duplicate records, exact selected identity, nofollow file
bounds; no actual device or dump tested.
