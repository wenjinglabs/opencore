# Private, offline preview triage

This tool consumes **local** copies of the preview v1 event envelopes. It requires
the already-verified sibling `renderer-bench/report-qa` folder and Python 3.9+;
it never contacts the receiver, changes config or publishes/deploys anything.

```sh
python3 triage.py exported-events.json event-batch.ndjson > triage-summary.json
python3 triage.py --d1-results d1-local-export.json > triage-summary.json
```

Input is either one envelope, an array of envelopes, or JSON/JSONL/NDJSON
records (one per line). Explicit `--d1-results` reads the previously saved
Wrangler JSON output of the read-only query
`SELECT body FROM preview_events ORDER BY created_at,event_id` (body column
only). This command does **not** run a remote query. Each input file is capped
at 16 MiB, total records at 5,000 and each canonical envelope at 64 KiB. Split
large exports; malformed individual NDJSON records are rejected/countable,
an invalid JSON document aborts without a partial summary.

The schema matches the receiver's v1/0.1.0 contract. New build schemas are
rejected until deliberately reviewed. Strict field/type checks, pinned source
identifiers, all deterministic renderer oracle/digests and fixture orders,
positive bounded raw CPU nanos and serial CPU/native wall sanity checks
are required. Duplicate IDs with identical payloads count once; a conflicting
valid reuse of an ID excludes every version of that event. Unknown fields
(such as interrupted flags in nested payloads), incomplete/false oracle or
non-Android host markers do not qualify. The client should enqueue performance
only after its foreground report validity check. Since that flag is deliberately
not uploaded, we cannot independently re-attest a run's interruption state.

## Summary semantics

* Counts by build/phase, native platform category (Android/AArch64 only), and
  feedback category; **no model, serial/install identifier, message text,
  event IDs/UUIDs, timestamps, stacktrace or private token** is printed.
* Crash counts distinguish Java uncaught exceptions from previous-run
  unclean-exit observations. A force-stop or OS kill could look like an
  unclean exit; it is not counted as a crash. No session/time/opt-in denominator
  is collected: crash rate is null.
* Only performance reports with thermal endpoints 0/0 enter normal timing
  comparisons. Nonzero/unknown thermal endpoints are counted separately.
* Within each report, compare candidate B/A or C/A/C/B with matched fixture,
  profile, group order and paired CPU samples. Then aggregate the per-report
  paired median deltas, weighting each report equally, not each raw timing.
  Since model/unit/frequency/consent metadata are absent, cross-build/device
  causal improvement or rollout criteria cannot be established from aggregates.
  These are synthetic CPU mechanisms, **not Minecraft frame rate, whole-app
  memory, power or reliability measurements**, nor verified phone attestation.
* The summary supports human decision-making only. It does not submit
  feedback, retrieve raw reports, change the rendering path or trigger releases.

## Tests

```sh
python3 test_triage.py
python3 worker_parity.py   # requires Node to exercise the actual Worker validator
```

All test records are synthetic local shapes, including those derived from
pinned host-native reference fixtures. They are only admission tests and
**never handset performance evidence**. No test uploads anything, logs
feedback text or creates an Android-looking public report.
