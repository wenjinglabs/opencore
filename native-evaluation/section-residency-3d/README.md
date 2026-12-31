# Bounded signed three-dimensional residency planner (metadata only)

Source-only candidate for later multi-layer original Rust world residency.
The released 0.17 has a single active Y layer; this does NOT extend the
gameplay or renderer. No real cells, chunk generation, disk, model import,
actual owner payload allocations, JNI, or physical phone.

## Exact shape and ownership

Horizontal radius0..3 (side1..7), vertical height1..8 consecutive section
layers, at most392 present metadata entries. Signed section origins x/z
bounded ±1,875,000 minus radius (origin domain, not a claim all far section
cells fit a block coordinate limit), y band starts in −64..63 with whole
height inside that domain. Fixed shape in each Window; a different shape
requires explicit reconstruction. Exact contiguous 3D box maps bijectively
to a toroidal slot:
x mod side, z mod side, y mod height, with Euclidean remainders.
Actual frame bounds and exact owner/key equality still checked; modular
collision cannot expose unrelated entries. No stale cache pointer.
Unique checked process-local monotonic owner ID in every Entry/Ticket,
no wrap; not a persisted identifier/authentication. Generation per incoming
entry monotonic, payload revision changes only on synthetic changed
payload, separate metadata revision increments on edit/pin/ack so ABA
cannot reuse stale expected entry. No raw mutable slot exposure.

Explicit begin/stage/commit/cancel. Begin refuses dirty or pinned leaving
entries, NoChange on identical frame, exact sorted entering set. Resident
count + previous staged synthetic tags (if superseding) + all newly
requested tags must fit configured count cap. On refusal old pending
request and resident state survive; caller may explicitly cancel.
Bounded fallible Vec reserves for metadata; actual peak old+new pending
arrays recorded separately (≤392 keys and stage flags each). This is a
conceptual payload **count** budget and measured metadata capacity, not a
real chunk byte or OS memory bound. Stage exact ticket/epoch/key, unique
tag; pending never visible as resident. Commit prevalidates all stage,
modular retained/enter association and counters, then infallible entry
replacement; overlap preserves exact complete Entry. Metadata-only
payload tags are arbitrary synthetic u32, not actual cell integrity.
Dirty clear requires an explicit matching synthetic readback tag; this
is NOT an actual readback-byte/durability or authentication proof.
No hidden discard/eviction/saving, no world I/O.

3 Rust groups all32 shape/radius combos signed extrema and bijection,
1,000 deterministic moves with exact retained Entry and entering set,
foreign owner/ticket & metadata ABA, dirty/pinned, staged supersession
capacity and cancel/missing/no-change atomic refusals. ARM64 Android
object compiled, no real device. Additional independent BTreeMap oracle
12.52M exact metadata checks, 1.10M retained overlaps, 15,070 commits,
1.05M refusals across124,800 rounds and all shapes/caps.

## Host metadata lookup study

A BTreeMap keyed exact signed 3D Key retaining same Entry; B direct
bounded ring Window.get (frame and key checks). Same100k queries and
exact result digests per sample, 12 alternating AB/BA pairs; sequential
hits, deterministic random hits, random mixed with every third query
outside vertical frame. Setup not timed. Two x86_64 CPU affinities;
not collision/physics/slot move/disk/GPU benchmark.

| Shape / entries | Ring vs map CPU5/8 sequential | random | mixed |
|---|---:|---:|---:|
| r1 h1 / 9 | −15.33 / +22.33% | −62.93 / −56.95% | −60.97 / −47.83% |
| r1 h8 / 72 | −34.75 / −22.30% | −75.30 / −77.49% | −90.74 / −78.16% |
| r3 h4 / 196 | −15.84 / −49.99% | −83.13 / −83.82% | −90.32 / −85.00% |
| r3 h8 / 392 | −70.36 / −56.29% | −90.60 / −80.30% | −86.77 / −87.36% |

Separate queue-only requested allocation counter (not timed, excludes
source keys/tags/allocator overhead/OS), actual live requested bytes:

| Entries | Ring | BTreeMap | One full new pending metadata |
|---:|---:|---:|---:|
| 9 | 504 | 760 | 180 |
| 72 | 4032 | 6176 | 1440 |
| 196 | 10976 | 15488 | 3920 |
| 392 | 21952 | 28504 | 7840 |

392 ring metadata −23.0% requested vs map; signed random lookup strongly
faster in this isolated shape, small sequential case mixed. Actual
payload memory and vertical loading/raycast/collision/renderer still
unimplemented. No FPS, power, PSS, game runtime or production default
claim. Raw [CPU5](results/host5.csv), [CPU8](results/host8.csv) 288
pairs, [alloc](results/alloc.csv). Reproduce:

```sh
rustc --edition=2024 -O --test window.rs -o /tmp/window3d-tests
/tmp/window3d-tests
rustc --edition=2024 -O probe.rs -o /tmp/window3d-probe
taskset -c 5 /tmp/window3d-probe > host.csv
rustc --edition=2024 -O alloc-probe.rs -o /tmp/window3d-alloc
/tmp/window3d-alloc
rustc --edition=2024 -O --target aarch64-linux-android --crate-type lib --emit=obj window.rs -o /tmp/window3d-arm.o
```
