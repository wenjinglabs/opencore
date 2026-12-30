# Headless host Core modpack preflight exercise

This exercise uses the actual Rust launcher code, not a Python substitute
for its dependency inspection. It is possible on a host without Java, an
Android SDK, emulator, GPU or display server. The new optional
`L2.core-modpack` runner invokes read-only `health::inspect()` and can
explicitly run the existing `health::prewarm()` on a disposable fixture.
It does not run Minecraft, the real loader, a mod entrypoint, a Java
processor, account/authentication code or graphics. No game files are
downloaded or bundled. A real installed trusted local pack can be supplied,
but that only checks Core's actual preflight behavior; a game-running
test still needs L3. See [HEADLESS.md](../HEADLESS.md) for the report
contract, allowed fixture paths and exit codes.

## Synthetic fixture and correctness exercise

`scripts/headless_modpack_fixture.py` generates a deterministic inert
Fabric-shaped pack: 192 top-level mod ZIP/JARs and 48 nested mod archives,
realistically sized synthetic resource entries, versions, aliases,
dependency relationships and nested metadata. Its minimal installed
layout includes five classpath ZIP/JAR files, an asset index with 96
content-addressed synthetic assets and a real 102-file managed receipt
with valid size/SHA-1s. The Java/JVM files are mere presence-check
placeholders, never loaded. There are no executable class files or real
game/mod content. The complete input fixture consists of 301 files and
8,413,124 bytes (approximately 8.0 MiB); two intentionally hidden/disabled
entries are ignored by the scanner. These are synthetic counts, not proof
of loading 240 actual mods.

The exercise runs the independently compiled Rust host example, checks
its exit codes and aggregate issue counts, hashes fixture inputs before and
after each invocation, and restores all intentionally mutated fixture
inputs. The final 24 successful test phases (including expected failures)
verify the following real Core behaviors:

- Clean read-only inspection does not create startup hints. With explicit
  prewarm on a clean no-hint fixture, all 192 top-level mod archives and
  five classpath JARs are opened/checked; all subsequent unchanged warm
  observations reuse their hints and graph, including a new process.
- A same-length mod version edit with the original modification time
  restored invalidates the cached entry and graph; the advisory version
  mismatch is four warnings (passes default mode, fails `--strict`).
  Removing a provider produces five missing-dependency warnings. Repairing
  these fixture inputs restores graph reuse.
- Duplicate mod ID, missing nested JAR, corrupt ZIP, malformed metadata
  and loader mismatch all produce the expected Core warning codes and
  prevent reuse of the unclean graph.
- Corrupting an asset without changing its length produces the receipt
  `FILE_CORRUPT` warning even while prewarm can reuse the mod graph. A
  missing managed client gives `FILE_MISSING`; an invalid unreceipted
  asset index gives `ASSET_INDEX_INVALID`. All original bytes are restored.
- Invalid argument cases and linked fixture/cache directory/hint paths
  are rejected where appropriate, and the linked external test sentinel
  is unchanged. Read-only checks do not touch unrelated cache hints.

These are deterministic assertions of Core's own diagnostics and hint
invalidation, not comprehensive Fabric dependency resolution, real JRE
executability or proof of compatibility with third-party mod code.

## Host measurements

The measurement uses Rust 1.97.0 on Linux x86-64, the default Cargo dev
profile (unoptimized, debug information and incremental disabled),
and the actual host example. Both the initial 21-phase capture and the
expanded final 24-phase capture used the exact same binary and input bytes.
Each has three independent processes measuring one no-startup-hint
prewarm and seven unchanged warm prewarms with allocation accounting
disabled (`--timing-only`); all six groups are retained. The disposable
synthetic exercise resets only its own generated startup hint between the
groups. Host CPU affinity was not fixed, host load varied, and the fixture
and OS page cache may already be warm. This is not an A/B between different
code revisions.

| Actual Core host operation | Median |
| --- | ---: |
| Read-only health with managed receipt hashing (6 samples) | 43.931 ms |
| Prewarm without startup hint (6 samples) | 35.459 ms |
| Unchanged prewarm with hint (42 samples) | 8.905 ms |
| Unchanged prewarm with hint (p90) | 12.394 ms |

All six first prewarms reopen the 192 archives. The 42 subsequent warm
samples each reuse all 192 metadata entries and five JAR hints, with
zero mod archives reopened and no graph reconstruction. The existing hint
path's combined median was about 26.6 ms lower than the first no-hint
prewarm in this synthetic test. The two captures varied: the initial
no-hint/warm medians were 44.254/9.745 ms and the final medians
24.540/8.166 ms. Read-only health does a different job (including
managed receipt hashes and returning diagnostics) and cannot be treated
as a directly comparable alternative to prewarm.

Separate tracking-enabled observations measured additional requested live
heap during each call: 916,840 bytes for read-only health, 1,050,746 for
the first prewarm and 1,050,623 as the median of seven warm prewarms. This
exercise establishes a performance regression-testing harness and existing
cache effectiveness, not a new optimization or Android memory reduction.
These are instrumented host measurements, not process RSS, real pack
startup, in-world gameplay or FPS. Actual pack data, device CPU/storage,
JVM and loader execution can change the result substantially.

The [raw report](headless-modpack-host.json) retains both full captures,
every synthetic phase, its diagnostic and cache statistics, per-call
measurements, and evidence that the original input bytes remain unchanged
after the exercise. The actual Python wrapper independently passed clean
execution and non-strict advisory warning behavior, and returned a failed
report for strict warnings. Four direct invalid-argument cases and ten
link guard cases passed, external sentinels were unchanged, and all 34
Python unit tests passed.

Independent review ran the same exact host binary on a fresh 64 top-level
and 16 nested synthetic fixture, passing all 24 phases and restoring all
input hashes. A separate actual wrapper run used a 32-mod fixture, also
checking core-only/offline dispatch, timing-only null heap values and
strict/non-strict behavior. All four linked cache directories and a
linked startup hint were rejected with the outside sentinel intact.
Targeted strict Clippy (`cargo clippy -p opencore-install --example
headless_modpack -- -D warnings`), Cargo formatting and diff checks passed.
No production Core path changed; the full workspace suite was not rerun for
this host-tool-only addition.

## Reproduce

With Rust 1.97.0 and cached Cargo dependencies, from the repository root:

```sh
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo build --manifest-path rust/Cargo.toml --locked --offline -j3 \
  -p opencore-install --example headless_modpack
python3 -B scripts/headless_modpack_fixture.py \
  --exercise rust/target/debug/examples/headless_modpack \
  --mods 192 --warm-samples 8 --report /tmp/headless-modpack-host.json
```

If `CARGO_TARGET_DIR` points elsewhere, supply the corresponding binary.
The exercise creates and modifies only its own temporary generated fixture.
The following command generates a reusable local fixture in a new or empty
directory instead, without running any tests or executing game code:

```sh
python3 -B scripts/headless_modpack_fixture.py --generate /tmp/synthetic-fabric --mods 192
python3 -B scripts/headless.py --levels 2 --core-modpack \
  --fixture /tmp/synthetic-fabric --instance synthetic-fabric \
  --core-prewarm 3 --core-strict --report /tmp/core-modpack.json
```

The explicit prewarm option writes advisory hints to that disposable
fixture. For a trusted real installed fixture, omit `--core-prewarm` to
keep the default inspection read-only. Never use the synthetic exercise's
fault injection on an existing user pack.
