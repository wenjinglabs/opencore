# RendererBench 0.1.0 report checks

This validator is standalone (Python 3.9+, standard library only) and checks
the exact JNI and Android UI report schema. It is an analysis tool, **not device
attestation**, and cannot authenticate platform markers, thermal readings or
timings supplied by a JSON file. All test fixtures and the included historical
CSV/JSON references are explicitly **host** datasets or shape-only test data.
Do not present them as ARM64 measurements.

## Inspect phone exports

Save the complete JSON for each selected suite using the phone app. Run this
validator next to its reference directory:

```sh
python3 validate_report.py padding-quick.json sides-quick.json
```

The script accepts 0.1.0 app exports from either suite:
* Padding: all 12 deterministic scenarios, original digests, oracle counts,
  AB/BA groups (quick 6 groups × 192 fills, full 12 × 1024).
* Sides: all 7 deterministic scenarios, complete exact CSV ordering,
  queries/checksums/fixture/callback counts, all three variants and their
  order (quick 16 cycles × 6 groups, full 256 × 24).
* ARM64 Android target, minimum API29, matching profile/suite, positive
  integer timing, consistent enclosing/native wall vs measured serial CPU,
  successful and uninterrupted test required. Unknown/extra fields, duplicates
  (including duplicate JSON keys under nested objects), invalid data and
  truncated exports fail without printing a partial summary.

Only reports starting and ending with thermal status 0 are eligible for the
normal cool-device comparison. Nonzero/null thermal endpoints are structurally
valid, but timing summaries are omitted by default; cool the device and
re-run, or specify `--allow-non-cool` for diagnostic inspection. The thermal
markers do not measure intermediate throttling, sustained performance or power.

Successful output is JSON with suite/profile, explicit provenance, case counts,
median **thread CPU ns per operation** for each arm, paired median deltas and
per-arm win counts. Padding's operation is one synthetic section fill; Sides'
is one synthetic query. This is not actual gameplay FPS, whole-app RSS, GPU
performance or energy; a valid report does not make those claims.

## Historical standalone CSV

```sh
python3 validate_report.py --legacy-sides-csv ./some-old-sides-output.csv
```

The legacy CLI admits 16 × 6 and shipped 32 × 6 quick outputs and 256 × 24
full outputs. It explicitly labels them as unattested standalone CSV without
device/thermal metadata; the APK itself accepts only its actual 16 × 6 quick
and 256 × 24 full configurations.

Reference data and the two source validators are copied verbatim from
OpenCore `a8b39b9`, and pinned in PINNED.sha256. Old standalone source
reporting helpers may have other fixture-location conventions; use this
wrapper, not the copied helpers as entry points.

## Developer tests

```sh
sha256sum -c PINNED.sha256
python3 test_validate_report.py
python3 host_validate.py /path/to/rendererbench-host ./host-run
```

The host runner invokes the actual compiled native CLI, both suites and
profiles, wraps the result with a clearly labelled host-only envelope in
memory, validates it with explicit host admission, and checks default
phone admission refuses it. It saves only the original Linux-native reports.
The separately provided `--host` mode is for such developer envelopes; it
never marks host output eligible for a phone comparison. The malformed
and synthetic shape-only tests use temporary files and memory, never generate
a saved Android performance report.
