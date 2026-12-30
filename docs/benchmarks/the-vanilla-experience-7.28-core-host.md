# The Vanilla Experience 7.28: real-archive headless Core test

This is the real mod-archive set of [The Vanilla Experience 1.21.8-7.28](https://modrinth.com/modpack/the-vanilla-experience/version/s0dIxtYD),
the exact release previously used in the Android game benchmark (Minecraft
1.21.8, Fabric Loader 0.16.14, Modrinth version ID `s0dIxtYD`). Unlike the
[earlier synthetic Core exercise](headless-modpack-host.md), every top-level
mod JAR in this test is the actual published file. This is still not a
game-running or full-installed-pack test.

## Inputs and validation scope

The official `.mrpack` archive (1,338,482 bytes, SHA-1
`ff412fabfe7766ed5072e75e6274b93c420e96d1`) matched the official version
metadata. Only its index was read; the pack overrides were not extracted.
All **152/152** client-required mod JARs, totaling 11,738,588 bytes,
matched the manifest's exact size, SHA-1 and SHA-512. The checked JAR
directories contain 47 nested JAR entries matching their declarations.
No mod JAR or other bundled content is rehosted in this repository. The
[source evidence](the-vanilla-experience-7.28-sources.json) records the
official artifact, manifest and each verified JAR hash. Only the exact
nonmusical animal sound-effect and silence-placeholder resources encountered
in those released code JARs were accepted; no music was downloaded for this
test or audio extracted/played.

The actual Rust CLI reads the real mod JARs from a dedicated minimal
instance with MC version and loader set to the manifest values. It
intentionally does **not** create a fake Minecraft client, asset index,
Java runtime, loader runtime libraries, managed receipt or pack config.
No game or mod code, loader or Java process is executed. No account,
network or renderer is used by Core itself. `health::inspect()` reports
precisely these three expected blocking issues:

| Core code | Reason |
| --- | --- |
| `CLASSPATH_MISSING` | The real Minecraft client JAR is absent. |
| `ASSET_INDEX_INVALID` | The asset index is deliberately absent. |
| `JAVA_MISSING` | The real Java 21 runtime is absent. |

There were **zero mod advisory warnings** returned: no duplicate mod,
missing dependency, version mismatch, partial metadata scan or archive
error. This means that Core's bounded metadata checks found no such issues
in this set, not that the real Fabric resolver accepted or launched every mod.

Independent `L2.mods` inspection succeeded on all 152 `fabric.mod.json`
entries. It counted 179 declared entrypoints, all with a local class-file
header in their archive, and zero unresolved entries. This is an archive
metadata/header observation, not class linking, entrypoint invocation or
proof of game compatibility.

## Actual Core measurements

The direct Rust host example was built with Rust 1.97.0, Cargo dev profile
(unoptimized, debug information and incremental disabled); Linux x86-64,
CPU affinity fixed to logical CPU 0. All measurements read the exact same
mod bytes; their hashes were rechecked after the exercise and wrapper
smoke test. Five independent timing-only processes each performed the
actual read-only health check, then eight opt-in prewarms with allocation
accounting disabled: one no-startup-hint scan followed by seven warm scans.
Only this dedicated fixture's generated hint was removed between groups;
the OS page cache was not flushed. Three separate processes measured
additional peak logical requested live heap with allocation tracking
enabled. Their elapsed times are not mixed into the latency samples.

| Actual operation | Samples | Median time |
| --- | ---: | ---: |
| Read-only health (incomplete instance; no receipt) | 5 | 262.461 ms |
| Prewarm without startup hint | 5 | 253.937 ms |
| Prewarm with unchanged hint | 35 | 7.272 ms |
| Prewarm with unchanged hint (p90) | 35 | 10.955 ms |

All first scans opened all 152 top-level archives and published a graph
hint. Every subsequent warm observation reused 152 metadata entries and
the graph, with zero archive opens. The no-hint versus warmed median
differs by about 246.7 ms (97.1% of the no-hint median). This is a
comparison of cache states of the **same code**, not a new optimization
or release-to-release A/B. Read-only health returns diagnostics and does
not consume the prewarm hint, so its time is shown separately. There are
no classpath JAR or runtime verification hits in the prewarm samples
because that install data is missing.

| Operation | Median additional requested live heap |
| --- | ---: |
| Read-only health | 618,855 bytes |
| Prewarm without startup hint | 628,327 bytes |
| Prewarm with unchanged hint | 396,219 bytes |

The warm prewarm requested-live-heap peak reduced by 232,108 bytes
(226.7 KiB, 36.9%) in the separate tracked samples. These measurements
exclude allocator reserves, process RSS and Android PSS. The test is not
start-to-title time, full installed-pack memory, real device startup,
gameplay or FPS. A real device additionally has JVM, asset, game and
loader work absent from this graph-only test.

The actual Python `L2.core-modpack` wrapper also returned exit 1 with the
same three expected errors, including the report and three cross-process
warm samples reusing all 152 mods. Its outer elapsed time includes a Cargo
rebuild and is not part of the direct timing distribution. The
[raw Core report](the-vanilla-experience-7.28-core-host.json) retains the
scope, source/build identities, all direct timing and heap samples, the
actual diagnostics, L2 metadata result and wrapper result. No JAR bytes or
private filesystem paths are included.

## Reproduce from the verified JAR set

Provide the exact 152 local JARs from the official version above (see the
source evidence for names, sizes and digests). The following steps create
a disposable graph-only fixture; they do not download or execute any
mod/game content. Run from the repository root with Python 3.11+ and
Rust/Cargo dependencies already available:

```sh
# Set MODS to the trusted local directory containing those manifest JARs.
MODS=/path/to/verified/mods
FIXTURE="$(mktemp -d)"
python3 - "$MODS" "$FIXTURE" <<'PY'
import hashlib, json, pathlib, shutil, sys
mods, root = map(pathlib.Path, sys.argv[1:])
source = json.load(open('docs/benchmarks/the-vanilla-experience-7.28-sources.json'))
raw = json.load(open('docs/benchmarks/the-vanilla-experience-7.28-core-host.json'))
profile = raw['local_fixture_profile']
home = root / 'instances' / profile['instance_json']['id']
game = home / '.minecraft'
(game / 'mods').mkdir(parents=True)
for row in source['files']:
    name = pathlib.PurePosixPath(row['path']).name
    src = mods / name
    assert src.is_file() and not src.is_symlink()
    assert src.stat().st_size == row['expected_size']
    for algorithm in ('sha1', 'sha512'):
        with src.open('rb') as f:
            assert hashlib.file_digest(f, algorithm).hexdigest() == row['expected_' + algorithm]
    shutil.copy2(src, game / 'mods' / name)
for key, filename in [('instance_json', 'instance.json'), ('launch_profile_json', 'launch-profile.json')]:
    (home / filename).write_text(json.dumps(profile[key]))
PY

python3 -B scripts/headless.py --levels 2 \
  --mods "$FIXTURE/instances/real-tve-7.28-graph-only/.minecraft/mods" \
  --report /tmp/tve-metadata.json

python3 -B scripts/headless.py --levels 2 --core-modpack \
  --fixture "$FIXTURE" --instance real-tve-7.28-graph-only \
  --core-prewarm 8 --core-timing-only --report /tmp/tve-core.json
# Expected exit 1: client, index and Java deliberately absent.
```

Run `cargo build --manifest-path rust/Cargo.toml --locked --offline -p
opencore-install --example headless_modpack` with
`CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0` for direct process-level
measurements, and use `--fixture "$FIXTURE" --instance
real-tve-7.28-graph-only --prewarm 8 --timing-only` against the resulting
example. On Linux `taskset -c 0` reproduces the measured CPU affinity
when allowed. Repeat on a fresh disposable fixture or remove **only that
fixture's own** generated `opencore/startup/real-tve-7.28-graph-only.json`
between groups. Omit `--timing-only` in separate runs to measure requested
live heap. Never perform this cache reset in a user's production instance.
