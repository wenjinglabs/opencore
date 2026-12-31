# Mesh dispatch budgets: bound *section jobs*, not merely selected columns

Historical pin: [Starling 97dd365, streaming.rs](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/streaming.rs#L2294-L2340).
The baseline computes available room as `(workers * 32).saturating_sub(meshing.len() + upload_backlog)`.
This is a number of **section** jobs. It then selects at most that many *columns*,
and submits a job for **every set section bit in each selected column**. A historical
`SectionMask` has four 64-bit words; a positive room R can therefore admit up to
256R jobs in one pass (subject to ready dirty work). A job owns its own settings and
a shared Arc to the column's region; **these are not independent deep copies of
the region per job**. The peak bytes of incoming/outgoing payloads depend on
actual geometry, shared lifetime and consumption and are not measured here.

Two **separate alternative patches**, each applied directly to the immutable original:

- **Strict / section_budget.patch:** at most R new section jobs in this dispatch
  pass. Retains the original rank, region admission and low-to-high section
  iteration for work that is admitted. Stops before constructing another region
  when room is exhausted; after partially admitting a column uses the historical
  DirtySections OR operation and suffix mask to keep its unsent dirty bits.
  A missing region leaves the column alone. No jobs are thrown away because of
  the cap, and a static ready backlog drains given continuing positive room,
  successful region creation and worker progress. This does not preserve the
  time at which each job reaches the workers or the relative order under new
  dirtiness. One partial column may need another snapshot on a future pass.
- **Soft / column_budget.patch:** at most R + 255 submitted jobs for a positive
  R (zero when R is zero), because it stops before another column after room is
  used up but finishes the already-started one. No partial dirty-column rewrite,
  and no newly induced starvation of high sections *inside an admitted column*.
  When a full column is larger than an almost exhausted budget, it can still
  overshoot substantially. Neither policy promises fairness across columns when
  the workload or centre continuously changes. The two benefits are not additive.

**Not a bound on total queued jobs or engine memory.** The meshing map tracks the
latest sequence per key, not the number or bytes of all old instances. Repeated
invalidation may submit several sequences for one tracked key. Mailbox results,
uploads returned in this update, actual renderer consumption and job frees follow
other lifetimes; room is computed from a sample of caller-provided upload count
and the outstanding key count. Existing stale-result handling, saves, job bias,
workers, queue priority, visual quality and view distance are not changed here.
Loading latency, pressure, power or frame quality may nevertheless be worse.

## Reproducibility and evidence

Acquire only the four fixed source files from the same historical commit.
Use their basenames (plus the root LICENSE and THIRD_PARTY_NOTICES.md) in
a scratch input directory. Pinned SHA-256 values enforced by probe.py:

| path below crates/horizon-client-render/src | SHA-256 |
|---|---|
| streaming.rs | 313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48 |
| streaming/bounded.rs | 779673438578d5f4e21a0e69fa67054dee8af33cf9b2af22986d9cb487663d71 |
| section_mask.rs | 032ac5644e93255089b0a8ad5a78b2d4340b9b78d54a2807a21c5c0a498f9c4c |
| world.rs | 9e1e9f52ba81f71c77605252ea711ca567c06516c26e36361a8d6a968f3da360 |

The historical repository MIT license is attributed to Ludovic Marie and Horizon
contributors. Its verified third-party notice list does not identify these
specific mechanisms as a separately licensed exception; preserve both notices.
This is a scoped review, not a legal conclusion for third-party dependencies,
current Starling or the entire Minecraft engine. Only original harnesses and
small source patches are included, no game assets or full upstream sources.

```sh
python3 probe.py /path/to/six-pinned-files --rustc rustc --android-object > observed.txt
diff -u expected.txt observed.txt
```

Optional --android-object requires the Rust aarch64-linux-android standard
library. Otherwise omit it and disregard the two/three build-status lines.
Rust 1.97.0. The actual pinned dispatch block is spliced verbatim into a CPU
harness; actual DirtySections, SectionMask and nearest_first methods run.
A std hash map backs the upstream dirty struct here. A small substitute supplies
ready dirty columns, region identity, mesh settings, submits, backlog and
tracked keys. It does **not** perform real 3×3 terrain snapshots, execute workers,
produce geometry, invoke graphics APIs or measure physical memory/time.
An external sorted-key oracle checks exact ordered selected sections and
contents of all retained dirty flags after every round, including 800 seeded
moving-centre/backpressure/missing-region/edit rounds per version.

| Matched fixture and metric | Historical | Strict | Soft |
|---|---:|---:|---:|
| 128 ready columns × 24 sections, 2 workers, zero backlog: jobs on first pass | 1,536 | 64 | 72 |
| Same: distinct per-column mock region snapshots on first pass | 64 | 3 | 3 |
| Same: passes to drain with all completions between updates, 3,072 unique sections | 2 | 48 | 43 |
| Same: aggregate snapshot constructions over complete drain | 128 | 160 | 128 |
| 128 columns × 1 section: jobs on first pass / passes to finish | 64 / 2 | 64 / 2 | 64 / 2 |
| One 254-section column, 1 slot: jobs on first pass / passes to finish | 254 / 1 | 1 / 254 | 254 / 1 |
| Constant low-section redirty, 1 slot: other dirty sections after 16 passes | 0 | 255 | 0 |

The passes above assume immediate unlimited worker completion at a known check
point, **not** actual delay or frame counts. Repeatedly invalidating a single
key without removing its old jobs yields 128 test job instances versus a
latest-sequence map size of one under all three policies. This counterexample
prevents presenting either candidate as a strict bound on total memory.

**Decision:** soft whole-column budgeting is the less disruptive candidate for
a subsequent integration experiment, strict admission a more aggressive
pressure-only candidate. Neither is an established default. Check paired Android
traces for sustained enqueue/dequeue bytes (deduplicate region identities),
real job age, oldest deferred section, time to nearby visible coverage, missing
meshes, cancellation and replay after edits, standing/flying/teleport trajectories,
thermal state and frame P95/P99. Preserve the old scheduling path in tests; no
speedup, GPU counter, FPS, watts or true process memory reduction is claimed.
