# Rejected experiment: reusable SHA-1 read buffer

The existing receipt verifier in `44d5afd` streams each complete file
through a newly initialized 64 KiB read buffer. We tried reusing initialized
scratch per scanner/worker while creating a fresh digest for every file.
Correctness tests passed, including incomplete reads, interrupted reads,
errors and reuse across different file lengths. Both trial implementations
retained all path, length and complete-hash checks.

Neither candidate is shipped. The unrestricted trial improved one set of
dense-small-file workloads but regressed the small and large wall-time
medians. We then restricted reuse to receipts with at least 64 entries, mean
declared size at most 8 KiB and at least two available CPUs. That follow-up
did not reproduce a consistent eligible-workload improvement.

| Gated trial, 4 available CPUs | Baseline (ms) | Candidate (ms) |
| --- | ---: | ---: |
| Tiny, dense | 54.882 | 57.770 |
| Metadata-heavy | 17.561 | 15.454 |
| 64-file threshold | 1.698 | 2.135 |
| Small (original hash fallback) | 2.011 | 2.597 |
| Large (original hash fallback) | 60.367 | 61.327 |
| Damaged (original hash fallback) | 117.582 | 113.737 |

These medians come from independently built A/B binaries and identical local
fixtures using the public `inspect_launch` entry point. Whole-process CPU
and RSS measurements include fixture setup and were variable. The separate
affinity groups must not be compared directly. The trials were not Android
device or JVM-startup measurements.

The raw data and exact build/profile details remain available as
[unrestricted diagnostic](sha1-buffer-ungated-diagnostic.json) and
[gated diagnostic](sha1-buffer-gated-diagnostic.json). They record rejected
experimental code, not the production implementation. The receipt verifier
continues to use the original streaming SHA-1 path from `44d5afd` with its
bounded parallel file checks. The tiny receipt fixture remains available
for future comparisons. No speed-up is claimed from this experiment.
