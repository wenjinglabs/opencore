# Managed receipt preflight: bounded parallel verification

This compares the full Rust `health::inspect_launch` entry point used by
the Android Play flow before JVM startup. It uses synthetic installed
instances with actual ZIP/JAR files, local content-addressed assets, valid
launch profiles and repair receipts. No Minecraft JVM, real device, network,
or rendering benchmark is involved.

The baseline is `14ac613` with only the identical benchmark fixture added.
The measured parallel candidate is the code published as `44d5afd`;
these data are not a measurement of later buffer or launch changes.
The later [SHA-1 scratch-buffer experiment](sha1-buffer-experiment.md)
was rejected and is not part of the shipped receipt verifier.
Both binaries used Rust 1.97.0 on a Linux x86-64 Dot cloud host: Cargo's test
profile with SHA-1 optimized at level 3 and `opencore-mrpack` and
`opencore-install` at level 2 (other crates use normal test settings).
Independent artifacts were checked before timing. Each process measured 12
launch preflight calls after the first call and 3 excluded warmups. The
following values are medians of process medians from alternating A/B
pairs; CPU affinity was fixed within each group.

| Fixture | Available CPUs | Baseline (ms) | Parallel (ms) |
| --- | ---: | ---: | ---: |
| Small, 12 files | 4 | 1.623 | 1.639 |
| Threshold, 64 small files | 4 | 2.646 | 2.105 |
| Metadata-heavy, 860 files | 4 | 27.386 | 21.021 |
| Large, 1,226 files / 92.8 MB | 4 | 135.456 | 82.745 |
| Damaged large receipt, same-size wrong client JAR | 4 | 141.542 | 113.758 |
| Large | 2 | 280.511 | 143.463 |
| Large | 1 | 269.699 | 264.498 |

On four available CPUs the large fixture was about 39% faster in median
preflight wall time, with median P90 158.957 to 113.153 ms. The metadata-heavy
fixture improved about 23%. Small and single-CPU serial checks were flat
within measured variation. The tiny threshold and damaged cases were noisy;
the latter still returned the same corruption error and retained the damaged
file until the fixture restored it. The separate affinity groups ran under
different host load, so their absolute timings do **not** compare a two-
worker policy directly against a four-worker policy.

The implementation selects at most four participants from available CPUs,
with batches of at most 256 files and a minimum of 64 for parallel checks.
It uses at most three additional threads (512 KiB requested stack per
thread), each running the existing streaming full SHA-1 verification, and
bounded read-only per-entry status storage. Small batches, duplicate paths
and single-CPU environments remain serial. Repairs/reports are ordered; a
repair attempt invalidates later speculative statuses in that batch.
No hash, symlink, path or length check is skipped.

For the four-CPU large fixture, median whole-process peak RSS was 34,684 to
34,600 KiB and total process CPU time was 2.701 to 4.179 seconds. These
figures include fixture creation and other process work, not just the timed
preflight. They are neither a memory bound nor energy/battery measurements.
Initial scans occurred after local fixture creation and do not represent
cold physical storage. Android UFS speed, thermal behavior and actual
Minecraft startup latency/FPS are unmeasured. Further worker tuning needs
same-device evidence.

See [raw host measurements](receipt-preflight-host.json) for all groups,
individual samples, configuration and binary identities.

## Reproduce

From `rust/`, with the locked dependencies available:

```sh
OPENCORE_RECEIPT_BENCH=large cargo test --locked --offline -j2 \
  --config 'profile.test.package.sha1.opt-level=3' \
  --config 'profile.test.package.opencore-mrpack.opt-level=2' \
  --config 'profile.test.package.opencore-install.opt-level=2' \
  -p opencore-orchestrator managed_receipt_launch_benchmark -- \
  --ignored --nocapture --test-threads=1
```

The fixture selector also accepts `small`, `threshold`, `metadata` and
`damaged`. For A/B, copy only the benchmark/test fixture to the baseline,
build separate target directories with identical flags, and alternate the
two binaries with identical CPU affinity. The harness verifies issue lists
on every timed invocation. Run the non-ignored tests as well: the forced
parallel unit test and public receipt tests cover file-order results,
incorrect same-length contents, missing and unsafe files, shared asset pool
routing, symlink rejection and duplicate-path repair ordering.

```sh
cargo test --locked --offline -j2 -p opencore-install -p opencore-orchestrator
```
