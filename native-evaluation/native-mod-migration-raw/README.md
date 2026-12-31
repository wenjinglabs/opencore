# Checked native MCS2 raw-code migration (isolated)

Optimizes only an original **storage-only** migration between two exact,
immutable native declarative Pack registries. It avoids repeatedly parsing
4096 canonical state strings per section, while preserving the original
MCS2 codec and complete migration receipt. This is not a new world format,
a Java mod loader, a proof of game behavior, an actual save migration,
a production/default change or a device/FPS result. The original migration
and registry source files are unchanged. All inputs are synthetic NMOD1 packs
and authored cells, no player/user world data.

## Exact path

The generator checks SHA-256 of the original migration, registry, manifest,
inventory, legacy bridge and hash source (and original tests/workload);
it changes only path attributes to compile those exact files from a scratch
directory and appends `extension.rs`. Original `migrate_section` remains
the baseline. Optional `MigrationPlan::migrate_section_raw(old_pack,input)`
accepts the **same exact immutable, validated mapping and caller-declared old
Pack fingerprint**. MCS2 embeds registry fingerprint, not Pack provenance.
Item mapping, canonical recipe-identity report and inventory migration are
untouched. Matching storage identity still does not establish behavior or
recipe compatibility.

1. Confirm exact old Pack declaration. Run actual `Section::load` of source:
   exact 8248 bytes, canonical 8-byte MCS2 header, registry fingerprint,
   checksum, each aligned origin in ±30,000,000 inclusive, all 4096 raw IDs.
   Like original MCS2, bounds apply to section origin, not the last cell.
   Reject wrong version/header/fingerprint/CRC/length/gaps/unknown codes.
2. Allocate exactly 8248 requested bytes for temporary target wire. Copy header
   and origin from **already validated** source, change fingerprint only.
   Map each source via actual immutable plan, resolve target with
   `Registry::from_raw`, compare exact canonical old/new strings (no parse).
   Never substitute air for missing or changed state. Any used unmapped state
   returns original position/raw/reason; no partial output or source mutation.
   Emit each mapped raw code little-endian and compute actual MCS2 CRC.
3. Run **actual checked** `Section::load` on target. Require same origin,
   exact target fingerprint and all 4096 raw values match the mapping again.
   Call **actual canonical** `Section::save`, require its bytes equal the
   intermediate wire exactly, drop intermediate buffer, return canonical
   output and same source/target SHA-256 receipt fields including rewritten
   count and immutable plan identity. No private-field construction, unsafe
   code, raw membership bypass or alternate permissive decoder.

The fixed header offset is deliberately tied to the pinned original
format. Successful source and target both pass the existing codec; the
actual serializer remains output authority. Even an updated codec cannot
silently pass stale generator pins. The candidate pays an extra CRC and
target-wire copy/check, **not** a shortcut around validation. No claim of
operation-wide allocator-OOM recoverability beyond original APIs; exact
sizes below are allocated-request accounting, not physical RSS or stack.

## Evidence

`results/tests.txt`: 15 tests passed (including pinned original tests).
Exhaustive 65,536 numeric membership checks for both actual 4211-state max
registries, actual successful MCS2 conversions of all valid IDs (both index
representations), all valid common mapped IDs across version reorder, eight
explicit last-cell missing failures, small registry exhaustive raw lookup on
both indices, hostile all truncations/2MB input/header/CRC/fingerprint/origin
extrema/gap/large raw codes, exact source/error order and 128 randomized whole
section conversions. Independent review separately exercised the original
migration/inventory oracle, **262,144 full-domain raw lookups**, **4,000
inventory cases**, **128 signed extreme sections** (348,160 mapped cell
identities and 43 missing failures), **8,318 hostile** source cases including
independently repaired CRC, and both paths' exact full receipt and bytes.
Independent review approved source and all raw counts/metrics.

Complete paired CPU-clock / monotonic wall-clock workload under Rust 1.97
`-O -C overflow-checks=yes`, x86_64 Dot cloud, pinned logical CPUs 5 and 8.
Three registry sizes 147/1139/4211, both immutable plan indices, eight actual
authored independent 4096-cell sections per sample, both paths, 12 balanced
AB/BA groups for each, 1440 timing rows / 720 paired groups. Five workloads:
uniform air, random built-in mix, local 8-extension palette plus air,
wide mixed states, and deliberately missing last cell. Expected successful
bytes produced by actual canonical state constructors and independent name
mapping; inputs and expected outputs outside timed loop; exact output bytes,
rewritten/identity/cell counts or exact refusal checked outside. Both plan
indices tested separately, no changed pack or plan construction timed here.
Median of paired ratios (negative faster), not ratio of medians.

**4211-state, same direct plan index, complete successful operation**:

| Workload | CPU5 paired change | CPU8 paired change | CPU5 per-section median A→B | CPU8 A→B |
|---|---:|---:|---:|---:|
| Uniform air | −54.97% | −55.68% | 0.892→0.411 ms | 0.755→0.329 ms |
| Built-in mix | −81.82% | −80.06% | 2.838→0.566 ms | 2.148→0.456 ms |
| Local palette | −63.97% | −71.41% | 1.893→0.587 ms | 1.540→0.436 ms |
| Wide mix | −79.27% | −79.89% | 2.311→0.492 ms | 2.195→0.538 ms |
| Missing last cell (refusal) | +1.22% | +0.37% | 0.103→0.096 ms | 0.083→0.077 ms |

Wide mixed successful cases all 24 pairs win at max/direct; all other
registry sizes/index variants of successful wide/mixed gain strongly.
One local max/direct pair +5.79%; uniform air contains noisy regressions on
individual groups (small/direct +28.4% worst). Late-refusal path doesn't
perform original expensive parse; often little CPU benefit, regressions
and noisy tails retained, max/direct worst +234.73% on CPU5. Absolute
median times and paired-ratio medians need not have same relative order.
All individual raw timings (including tails) in `results/host{5,8}.csv`,
all CPU/wall paired median, worst pair, wins/ties and P95 nearest-rank
(maximum with 12 samples) in `results/summary.json`. Independent check
recomputed all 120 statistics and 60 measured allocator rows.

Measured **additional** requested heap for one actual complete successful
conversion over already-allocated immutable plan/registries/source:

| | Original text parser | Checked codec raw |
|---|---:|---:|
| Peak, all measured successful workloads | 98,360 B | 32,880 B |
| Retained canonical output | 8,248 B | 8,248 B |
| Maximum registry wide-mix allocation calls | 8,061 | 4 |
| Maximum registry wide-mix realloc calls | 7,978 | 0 |
| Final after output drop | 0 B | 0 B |
| Missing-last-cell peak | 73,728 B | 16,440 B |
| Missing-last-cell retained | 0 B | 0 B |

Successful peak −66.57%, late refusal −77.70%. Raw peak comprises source
8192B + intermediate wire8248B + target decoded8192B + target canonical
wire8248B, all included even though only result retained. Refusal peak
source8192B + partial reserved8248B. Actual allocator probe tracks requested
bytes on this thread, counts allocations/reallocs; old plan/registry/input
already held, excluded. No physical memory, energy, frame-time, live world,
or ARM runtime speed claim. ARM64 Android rlib and relocatable ELF
cross-build succeeded (compile-only). The tested cold path is a promising
opt-in candidate for exact stored native content migrations; original path
remains unchanged (no automatic switch, no production).

## Reproduce

From this directory (scratch output directory must not exist):

```sh
python3 prepare.py /tmp/mcs2-raw-study
RUSTC=rustc
B=/tmp/mcs2-raw-study
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --test "$B/lib.rs" -o "$B/tests"
"$B/tests" --test-threads=1
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --crate-name native_migration --crate-type rlib "$B/lib.rs" -o "$B/libnative_migration.rlib"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --extern native_migration="$B/libnative_migration.rlib" "$B/probe.rs" -o "$B/probe"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --extern native_migration="$B/libnative_migration.rlib" "$B/alloc_probe.rs" -o "$B/alloc_probe"
taskset -c 5 "$B/probe" > "$B/host5.csv"
taskset -c 8 "$B/probe" > "$B/host8.csv"
taskset -c 5 "$B/alloc_probe" > "$B/alloc.csv"
# Explicit Android target std must be installed:
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --crate-name native_migration_raw --crate-type rlib --emit=link,obj "$B/lib.rs" --out-dir "$B/arm64"
```

Choose available CPU affinities on another host (not equivalent physical
hardware). Checked-in measurements are frozen; verify with
`python3 summarize.py`. Reproduction output can differ by machine/load.
