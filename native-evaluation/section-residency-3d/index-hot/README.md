# Exact cached signed residues for hot 3D residency lookup

Source-only follow-up to the exact metadata-only 3D planner. Existing
approved planner SHA256
53d7ea6a14fc7f449e6cdbd551af8c57ebe0f1d736ad32254a26fd6d913d2f27
pinned by prepare.py. No production payload owner, renderer, Android
execution or frozen source changes.

Borrow immutable Window as a short-lived HotLookup (56 B on host).
Precompute frame min/max and signed Euclidean residues once. After
same exact frame bounds check, coordinates differ from minima by
small nonnegative ranges <side/height, so add precomputed residue
and subtract dimension once if >=dimension. Same toroidal slot as
signed dynamic remainder, including negative/far coordinates. Exact
owner ID/key check retained; borrowed Window cannot be moved or
mutated while view alive. No global raw pointer, hash or unverified
slot, no heap allocation or new cache; rebuild view after explicit
committed move. Only lookup path studied, not active payload.

5 Rust groups (original3 + all32 shapes/extreme signed invalid/key
parity and100 actual metadata moves/recreated view). Exact positions,
owner/stamp data and misses. ARM64 Android object compile-only,
[disassembly](results/arm-disassembly.txt) from same pinned source
trivial return wrappers: old inline-equivalent dynamic index has
**three sdiv** instructions, new bounded hot view none in function
bodies. Initial wrapper old emitted an external call instead; final
comparison explicitly gives same inline opportunity and uses
codegen-units=1, no general instruction-count or physical speed claim.
Residue calculation still occurs once at view creation.

100,000 exact metadata lookup queries/sample with same Entry digest;
12 alternating AB/BA pairs per case over two host CPU affinities.
Initial A original Window.get vs B hot view; retained raw trial.
Final A exact copied original get body with inline opportunity,
B hot view; 288 final pairs, setup/view creation excluded. Signed
random, sequential hits and every-third out-of-window mixed miss.
No actual world data, renderer, or ARM performance measurement.
Final paired thread CPU median B/A:

| Shape / entries | CPU5/8 sequential | random | mixed |
|---|---:|---:|---:|
| r1 h1 /9 | −41.41 / −44.00% | −36.81 / −45.74% | −50.48 / +2.51% |
| r1 h8 /72 | −38.92 / −44.87% | −47.64 / −44.31% | −42.13 / −51.61% |
| r3 h4 /196 | −44.23 / −44.08% | −44.59 / −49.12% | −44.88 / −41.13% |
| r3 h8 /392 | −48.84 / −44.75% | −13.10 / −52.25% | −41.08 / −46.32% |

Meaningful isolated repeated-lookups candidate; short or mixed
workloads can regress. No universal default or device/FPS/power
claim; actual payload-owner integration later must retain exact
frame/generation and measure appropriately. Raw prior288+final288
pairs in results, no data beyond synthetic timing/memory.

Reproduce in new scratch directory:

```sh
python3 -B prepare.py /tmp/unique/window.rs
rustc --edition=2024 -O --test /tmp/unique/window.rs -o /tmp/unique/tests
/tmp/unique/tests
cat /tmp/unique/window.rs probe.rs > /tmp/unique/probe.rs
rustc --edition=2024 -O -Ccodegen-units=1 /tmp/unique/probe.rs -o /tmp/unique/probe
taskset -c 5 /tmp/unique/probe > host.csv
cat /tmp/unique/window.rs arm-probe.rs > /tmp/unique/arm-probe.rs
rustc --edition=2024 -O -Ccodegen-units=1 --target aarch64-linux-android --crate-type lib --emit=obj /tmp/unique/arm-probe.rs -o /tmp/unique/arm.o
```
