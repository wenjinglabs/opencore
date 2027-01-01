# Forge planner duplicate base JSON parse experiment (not enabled)

## Scope and decision

Source anchor: OpenCore `a8c7927e55dc009cd385456c601c2d911b571b9d`.
The proposed change did not alter the supported Minecraft versions, manifest
validation, rule evaluation, file ordering, classpath generation, or downloads.
It removed one repeated parse of the same base-version JSON from
`build_forge_install_plan` and reused the already validated base plan's
`mc_version`.

**HOLD: keep the existing implementation.** The allocation gate passed, but the
separate predeclared timing gate failed. Do not extrapolate the allocation result
to retained process memory, Android devices, Minecraft loading, FPS or battery.

## Actual verification

- Full real `opencore-install` workspace builds, two isolated source variants
  and two instrumentation modes, four distinct Linux x86_64 executables.
- 27 authored correctness cases (10 full plan values and 17 error cases) with
  independently constructed expected values, ordered files/classpaths, error
  precedence and exact serialized output. All four actual executable outputs
  matched byte-for-byte. No game, mod, account, installer or download executed.
- 560 requested-allocation records, 280 paired executions, two host CPU cores,
  separate first/warm groups and balanced order. All 120 allocation checks passed.
- Separate plain timing (no allocation instrumentation), 560 records,
  280 pairs, same fixed inputs, no timing rerun. Of 168 timing checks, 74 failed.

## Requested allocation results

In these authored full-planner workloads, both cores and first/warm groups
reported identical allocation totals. The counts are requested bytes tracked
by an allocator wrapper, **not RSS/PSS, allocator internals, or device memory**.

| Full planner workload | Cumulative requested bytes | Allocation calls | Extra peak live requested bytes |
|---|---:|---:|---:|
| Forge, 128 base libraries | 2,924,133 → 2,544,442 (−12.98%) | 22,578 → 20,478 (−9.30%) | 1,223,043 → 964,325 (−21.15%) |
| NeoForge, 512 base libraries | 11,246,410 → 9,752,351 (−13.28%) | 85,914 → 77,764 (−9.49%) | 4,667,710 → 3,832,661 (−17.89%) |

Returned live requested bytes were identical: 399,715 for Forge and 1,569,037
for NeoForge; the allocation wrapper's post-drop balance was zero.

## Why the candidate was not enabled

Some paired CPU medians improved (Forge first −19.36% and −21.12% on the two
host cores). But NeoForge first increased 2.66% on one core and multiple warm
and control tails failed their predeclared limits. Some controls that performed
little or no candidate work were also noisy; that is not evidence of a specific
causal performance regression. There was no universal runtime improvement.

Keep the original code rather than changing acceptance thresholds, repeating the
same timing run, or presenting only the favorable samples. A future materially
different optimization should define new correctness and performance criteria
before measurement and include realistic Android device workloads.

## Build reproducibility note

During the separate ARM64 Core packaging validation, two fresh builds of the
same Rust sources and pinned tools differed only in the Cargo registry home.
Each reproduced its respective existing raw stripped ELF byte-for-byte. The
difference was in embedded source paths and ELF address layout; both native
ABIs matched. No binary was rewritten or normalized.

Future reproducible-build work may separately evaluate Rust's
[`--remap-path-prefix`](https://doc.rust-lang.org/rustc/remap-source-paths.html)
and [Cargo flag configuration](https://doc.rust-lang.org/cargo/reference/config.html).
The compiler describes source-path remapping as best-effort; it is not an
automatic equivalence proof. Keep that experiment independent of runtime changes.
