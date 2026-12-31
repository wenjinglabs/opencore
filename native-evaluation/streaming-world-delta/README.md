# Original generated streaming world sparse deltas (SWD1 prototype)

Source-only original engine storage study. No disk store in this module,
no app, actual Minecraft imports, old save edits, player interaction,
automatic eviction or durability claim. Intended future behavior: explicit
create/load/save with a separate local world identity, dirty blocks
window shifts and close until checked save or explicit confirmed discard.
Current 0.17 remains read-only original roaming. A separate guarded
disk adapter and actual integrated game transaction must prove these
before enabling edits.

## Exact identity, format and mutation

Only approved original materials 0..7 (index in a separately bound
original policy, never raw Minecraft states). One Y layer 0, signed
section x/z [-1,875,000,1,875,000], cell index 0..4095 with x-fastest
section ordering. Generator must be trusted pure integer deterministic
code; this prototype accepts a caller-supplied exact generator/registry
fingerprint and validates recorded base by that function. Identity is
an accidental mismatch guard, not cryptographic authenticity or proof
about an arbitrary callback. Separate nonzero 128-bit local world
instance identity (not user/person/device ID, never report it); same seed
can have independent worlds. Generator and registry must be nonzero
32-byte exact identifiers. New revision1; successful changed edit
requires exact expected revision and current material, checked increment;
same value no-op, reverting to generated base removes stored delta.
Unknown, bounds, base disagreement, revision overflow, stale or budget
failure is atomic logical refusal.

Wire little-endian fixed header104:
- magic SWD1, version1 + three reserved zero bytes, seed i32.
- generator32, registry32, local world16, revision u64, count u32.
- sorted unique 12-byte records x i32, z i32, cell u16,
  exact original base u8 and new material u8. Baseline-equal records forbidden.
- trailing IEEE CRC32 (existing portable/guarded ARM backend). Max
  16,384 records, length = 104 + 12*N + 4, exact. No full world or data
  outside generated base stored.

Decoder validates all identity, lengths, count, CRC, ordered keys,
canonical materials and exact generated base **before allocating**. Peak
budget charges simultaneous caller-owned input bytes + resulting Vec
backing; encoder similarly live Vec + allocated output capacity. Edit
growth stages a new Vec only when needed, checks old+new logical
capacity and actual Vec capacity before replacing old; no mutation on
reserve/cap failure. No promise about allocator overhead or OS OOM.
An input decode or encode budget can reject even when state itself fits.
Explicit empty release frees retained capacity only with no delta entries.
Flat sorted Vec supports live **delta edits**; not a gameplay collision
or hot render array. A complete section materializes through trusted
generator, then applies exact ordered range and checks every changed
base; no input mutation or corruption fallback. Materialized dense
sections are the appropriate hot game representation.

## Optional immutable cold grouped view

Consume flat source only after exact bounded group stage. Sorted section
ranges (16 B each on this host) point into flat local records (4 B each:
cell/base/new). No duplicate key or hash, no random mutable pointer,
same exact SWD1 bytes and revision/identity. If no backing gain or
old+new staged bytes exceed the same explicit cap, return original flat
ownership intact. For one record per section, grouped metadata exceeds
flat, so no-gain fallback. To edit, reopen via checked flat SWD1; no
in-place grouped edit API. Materialize dense when hot; not a second
game engine/authoritative world. Do not treat concurrent caller-kept
flat+group copies or other buffers as free.

Eight directed groups plus the inherited exhaustive IEEE CRC group (exact signed extremes, wire/reopen/base mismatch,
full 16,384 maximum, no-op/revert, atomic budget and overflow, hostile
framing/CRC/order/identity, randomized 50k operations vs independent
BTreeMap; grouped exact 524,288 section cells and same wire, no-gain
fallback, and exclusive prepared edit abort/commit parity). ARM64 Android object cross-compiled. Tests are authored
synthetic generator, not actual user worlds, device or disk.

## Explicit transaction preflight for a future hot owner bridge

`prepare_edit` has the same exact validation and cap as `edit`, but
returns an exclusive mutable-borrow plan without changing Delta state.
If growth is necessary, the complete new Vec is allocated and populated
before returning. Otherwise insert/update/remove index and existing
capacity are proven; no allocation needed at commit. Dropping the
plan aborts and frees any staged buffer, preserving revision, entries
and actual backing. The intended caller may perform the *exact* checked
world-owner mutation while that plan holds a disjoint mutable borrow,
then commit the prepared delta with no fallible operation. An owner
refusal drops the plan. Rust borrow prevents any intervening mutation;
this is not an arbitrary cross-FFI/panic/durable disk transaction.
No actual game-owner bridge in this module. 40k authored prepare/
abort/direct operations and independent 60k histories (6,941 exact
commits, 3,179 aborts, 37,644 refusals) match direct bytes and capacity.

## Paired host study

128 authored sections (524,288 dense u8 cells), 1/8/32/128 edits per
section, exact reconstructed cells and roundtrip. Two CPU affinities,
12 deterministic alternating AB/BA pairs per workload; 100k random
queries (same results), 4×128 section materialization + same digest,
8 synthetic memory-only exports. For the dense export comparison only,
A copies raw full dense data and digests it while B builds checked
smaller SWD1 plus CRC and digests it; differently sized formats and
different work, not a real disk store benchmark or interchangeable
wire. Same logical reconstructed cells independently verified. Warm
host x86_64. Wall/CPU times and capacities raw.

| Edits per section | Flat backing vs dense 524288 B | SWD1 wire | Grouped backing |
|---:|---:|---:|---:|
| 1 | 2048 B | 1644 B | no-gain fallback |
| 8 | 16384 B | 12396 B | 6144 B |
| 32 | 65536 B | 49260 B | 18432 B |
| 128 | 262144 B | 196716 B | 67584 B |

At 128 edits/section grouped vs flat backing −74.22%, vs retained
full dense −87.11%; wire exactly unchanged. Conversion peak for
that row requires old262144 + new67584 =329728 B logical, before
caller input/other memory. At 8 edits/section grouped vs flat −62.5%.

Flat cold random reads vs dense hot array are much slower:
CPU paired median +1258..4182% across workloads/affinities. Regeneration+
overlay+digest mixed −9.8..+38.5%, not a universal CPU win.
Export smaller wire+CRC vs raw dense copy+digest −41..−99.8% CPU
in this particular synthetic memory-only comparison; not disk
durability or an equivalent wire serializer claim. Do not replace
hot dense arrays or assume all scenes are sparse.

Grouped cold random lookup vs flat is faster in measured grouped
workloads: CPU5/8 8 edits −47.09/−30.31%, 32 edits −49.36/−39.27%,
128 edits −48.91/−59.77%. Materialize and exactly same SWD1 encode
are mixed (materialize −16.08..+11.90%, encode −5.5..+3.86%);
not an overall faster engine. Keep flat mutable and grouped optional
cold representation only when bounded conversion and actual backing
gain are worthwhile. Neither is the hot game storage. No phone/energy/
FPS or real-world persistence claims.

Raw CSV: prior flat trial before local world identity (host5/8.csv,
wire 16B shorter; current source reproduces final only), final flat
final5/8.csv, grouped group5/8.csv. 288+288+216 paired rows.
Reproduce:

```sh
rustc --edition=2024 -O --test delta.rs -o /tmp/streaming-delta-tests
/tmp/streaming-delta-tests
rustc --edition=2024 -O probe.rs -o /tmp/streaming-delta-probe
taskset -c 5 /tmp/streaming-delta-probe > flat.csv
rustc --edition=2024 -O group-probe.rs -o /tmp/streaming-delta-group
taskset -c 5 /tmp/streaming-delta-group > group.csv
rustc --edition=2024 -O --target aarch64-linux-android --crate-type lib --emit=obj delta.rs -o /tmp/delta-arm64.o
```
