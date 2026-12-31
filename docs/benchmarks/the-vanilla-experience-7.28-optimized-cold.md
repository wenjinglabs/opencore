# TVE 7.28: optimized host cold-scan experiments

Follow-up to the [real-archive graph test](the-vanilla-experience-7.28-core-host.md)
using the same 152 release JARs (11,738,588 bytes, 9,820 top-level central
directory entries, 47 nested JARs). The [pinned source hashes](the-vanilla-experience-7.28-sources.json)
identify the input; all sizes and SHA-1 / SHA-512 / SHA-256 values are checked
before and after. The instance remains graph-only: no real client, assets,
JRE, managed receipt or game configuration. No mod code or game is executed.
The only blocking diagnostics are the same three expected missing-input
codes (CLASSPATH_MISSING, ASSET_INDEX_INVALID, JAVA_MISSING); there are
no Core mod-advisory warnings.

## Measurement method

The baseline production source is `ab7c530`, with the same measurement
driver additions applied to every binary. Rust 1.97.0, Cargo release profile
(global opt-level z, fat LTO, single codegen unit, existing speed overrides)
on Linux x86_64 (reported Intel Xeon Platinum 8573C), bound to logical CPU 0.
The fixture is disposable. Its input files were verified and therefore
already read into the OS page cache; no global cache was flushed. "No hint"
means no Core startup hint, **not** cold storage or cold-device startup.
Every process starts with no startup hint. Two separate cohorts run:

- first operation: prewarm before any read-only health scan in that process;
- post-health: read-only health scan before prewarm (old measurement order).

Timing-only processes perform an initial no-hint prewarm and three unchanged
warm samples. Separate tracked processes measure the peak extra requested
live heap, not RSS/PSS. Core opens all 152 files on the no-hint pass,
then reuses all 152 and the graph on each warm pass. Timing-only excludes
allocator tracking counts, but still checks the atomic switch. Build and
wrapper time are excluded.

Initial baseline-only check, 12 fresh processes per order:

| Operation | Median (ms) | P90 (ms) |
|---|---:|---:|
| First operation, no hint | 36.225 | 49.964 |
| Post-health no hint | 36.563 | 39.084 |
| First operation cohort, unchanged warm | 1.854 | 3.193 |
| Post-health cohort, unchanged warm | 1.869 | 2.874 |

The preceding unoptimized 254 ms measurement is **not** directly comparable
to these release numbers, nor is the warm/no-hint ratio an optimization
between versions. The release no-hint latency is much smaller than the
unoptimized measurement suggested.

## Rejected candidate: reuse ZIP reader buffer across absolute seeks

The prototype retained the standard 8 KiB BufReader and tracked the most
recent physical read; a proven in-buffer absolute seek tried seek_relative,
otherwise the normal seek path was used. Nested ZIPs, receipt verification,
file stamps, metadata and nested budgets, and graph publication were preserved.
An isolated ZIP read-count probe using the identical real archives observed:

| Underlying File operations | Stock | Prototype | Change |
|---|---:|---:|---:|
| Read calls | 1,333 | 809 | −39.3% |
| Seek calls | 1,158 | 610 | −47.3% |
| Bytes returned by reads | 7,644,920 | 5,038,741 | −34.1% |

Both parsed 9,820 central entries and 47 nested JARs. These are calls/bytes
observed below the buffering layer, **not** physical-storage traffic or
the full Core elapsed time.

Independent correctness checks passed six generated scenarios (mixed ZIP
compression/prefix/comment/BOMs, exact and over-limit 16 MiB metadata and
32 MiB nested budgets, and a single same-size/mtime edit). The graph
metadata and counters matched, including 151/152 cache hits on a one-mod
edit. These tests do not make a latency improvement.

24 balanced alternating A/B groups per operation order:

| Operation | Stock median | Prototype median | Stock P90 | Prototype P90 | Prototype faster groups |
|---|---:|---:|---:|---:|---:|
| First operation, no hint | 38.556 ms | 37.910 ms | 54.741 ms | 65.166 ms | 12/24 |
| Post-health no hint | 38.936 ms | 38.907 ms | 57.883 ms | 50.677 ms | 13/24 |
| First operation cohort, warm | 2.030 ms | 1.792 ms | 3.402 ms | 3.910 ms | 12/24 |
| Post-health cohort, warm | 1.955 ms | 2.001 ms | 3.869 ms | 3.831 ms | 12/24 |

Median paired time difference was +0.045 ms for first no-hint and
−0.094 ms for post-health no-hint. The first no-hint median peak requested
live heap was exactly 627,809 bytes on both. Synthetic 192+48 single-mod
change (same size and mtime) also preserved invalidation, but the candidate
only won 5/12 pairs. **No reliable latency benefit: do not ship this
production reader change.** The [raw paired observations](the-vanilla-experience-7.28-optimized-cold-zip-rejected.json)
include the binary SHA-256 values, all initial baseline and A/B samples
and the scope checks.

## Profile-only candidate: install crate opt-level 2

A second A/B used unmodified production logic (the ZIP reader prototype
was removed), with only `[profile.release.package.opencore-install]`
`opt-level = 2` changed from the inherited size-first `z`. The same host
example belongs to that package, so this also changes optimization of the
measurement driver and its monomorphizations. It is not an isolated measure
of the Android FFI code or a justification for changing all release flags.

| Operation | Stock median | opt2 median | Stock P90 | opt2 P90 | opt2 faster groups |
|---|---:|---:|---:|---:|---:|
| First operation, no hint | 40.964 ms | 38.082 ms | 70.885 ms | 52.055 ms | 17/24 |
| Post-health no hint | 40.660 ms | 38.683 ms | 84.085 ms | 50.889 ms | 18/24 |
| First operation cohort, warm | 2.174 ms | 1.733 ms | 4.212 ms | 3.245 ms | 16/24 |
| Post-health cohort, warm | 2.110 ms | 1.840 ms | 4.067 ms | 3.532 ms | 13/24 |

First no-hint median is 7.0% lower (2.882 ms), median paired difference
−5.530 ms; post-health median is 4.9% lower with median paired difference
−4.418 ms. Separate tracked heap was identical per variant, and
single-mod invalidation and graph/diagnostic checks passed. The synthetic
single-mod median went from 7.966 to 6.098 ms, with 6/12 faster pairs.
These data are directional, not a phone benchmark.

The stripped x86-64 **host example** grew from 3,168,920 to 4,540,176
file bytes (+43.3%), and its ELF .text grew from 1,984,867 to 2,403,619
bytes (+21.1%). File bytes may include section/segment padding. Neither
number is the Android shared library or AAR size. A small host timing
gain does not justify such a broad profile change without a fixed external
driver and actual Android release size and latency evidence. **The default
release profile remains unchanged.** The
[profile raw observations](the-vanilla-experience-7.28-opt2-profile-experiment.json)
preserve the distinct B binary and timing/heap samples.

## Repeat on a verified local JAR set

The repository does not contain the mod archives. Obtain the pinned release
from the official source and verify the [source evidence](the-vanilla-experience-7.28-sources.json).
With two separately built binaries supporting the same new driver (build
the baseline with the same driver but the stock production code and config),
use the Linux host-only runner, which automatically creates a private
temporary graph fixture, verifies both the original and copied inputs,
alternates variants/orders, checks expected diagnostics and graph counters,
and writes a new raw report:

```sh
python3 -B scripts/headless_tve_ab.py --mods /path/to/verified/mods \
  --baseline /path/to/stock/headless_modpack \
  --candidate /path/to/candidate/headless_modpack \
  --groups 24 --tracked-groups 3 --prewarms 4 --report /tmp/tve-ab.json
```

Or use the actual L2 wrapper with an independently created disposable
fixture and `--core-release --core-prewarm 3 --core-prewarm-first --core-timing-only`.
Omit `--core-prewarm-first` for the original order, and omit
`--core-timing-only` only on a separate heap-accounting sample.
The graph-only fixture intentionally exits 1 with the three expected missing
items; no full Minecraft or Android game startup, renderer, FPS or physical
cold-disk measurement was made. Prioritize measuring the complete startup
sequence at the actual Android launch boundary before further optimizing
a tens-of-milliseconds graph scan.

Verification of the retained tooling: 38 Python script regressions passed;
the rebuilt stock release binary had exactly the same SHA-256 as the
baseline A/B binary. The L2 wrapper invoked that binary with offline Cargo
and the new first-operation/release flags, returned the expected exit 1
with just the three missing inputs, reported 152 opened on the first
prewarm and 152 reused on the next two. This smoke run is not included
in the timing comparison.
