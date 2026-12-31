# Exact two-lane block-dominance experiment

A and B use the pinned native phone-bench source from the adjacent launcher-core checkout.
Two new candidates keep exactly k confirmed winners and collect k challengers below their maximum.
A full challenger block whose maximum is no bigger than the minimum retained key replaces the
old block whole (equal-cutoff interchangeable because the provided full tuple totally defines the key).
Otherwise, join the blocks, partition at k-1, retain k. A final partial block is always partitioned.
Sorting only the final k gives the same full ordered multiset as the original unrestricted sort.

- `batch.rs`: two physical Vecs swap on dominance; mixed batches may grow one Vec above k; both capacities counted.
- `lanes.rs`: one Vec, two logical k-slot lanes; dominant block swaps lane role without a copy. A pending partial prefix
  plus winners in the high lane is compacted before partition; full mixed batches partition contiguously.
- No per-device learning, runtime tuning, extra threads, shrinking, unsafe code, key transformation or privilege.
- Streaming memory scales with min(n,k), geometric Vec capacity included; reported numbers are backing allocation, **not RSS**.
- `check.rs`: exact multiset oracle checks both candidates, boundary k including zero, MAX and MAX/2, ties and mixed
  stream patterns. Some traces call finish repeatedly before further insertion; same-capacity reset also checked.
- `run.sh`: optimized Rust, 8192 24-byte original keys, room=64, 24 operations/sample. 12 order patterns including early and
  late inversions and groups of shuffled rows within otherwise descending value ranges. Six interleaved permutations × three.
  Thread CPU time, never Android performance. Pinned shuffle uses original seed and original four-field rows.
  Reuse follows phone runner; fresh reconstructs between repetitions as a sensitivity check (last collection drop outside timing).
  No APK or device measurements implied. `arm.rs` cross-compiles concrete full tuple instantiations.

## Minimal alternative recommended for a *bench candidate*, not production

`compact.rs` (SHA256 41ef7b5c70716f41e2883b05b147da6ea1d65bb59e5bc964f2acb8bdff5ff28e) keeps the original B
admit/reject/flush threshold; only compaction changes. Exact k-row suffix that dominates the k-row prefix replaces old
winners by one contiguous copy, while sorted boundary and known min are refreshed. All other cases go to the original
k-1 partition. Min is known after a successful dominance check; after partition it is unknown, and only calculated/
validated lazily when the quick gate passes. No mandatory extra scan for mixed inputs and no extra vector capacity.
For the original n8192/k64 24-byte key fixture the A/B/compact capacities are 196608/3072/3072 each.

CPU4, Xeon Platinum 8573C, rustc 1.97.0, thread CPU clock. Raw per-permutation observations are intentionally provided:
shared cloud results are noisy. In the original shuffle, compact is **not** shown no-regression versus B (8/18 wins on
reuse and 7/18 fresh); B vs compact comparator counts 10704/11080. Reverse: 18/18 reuse wins and 17/18 fresh,
B vs compact comparisons 47425/16445. Among ordered tiers scrambled internally, 18/18 each, 55084/24338.
No phone result or FPS, RSS, frame time, power or thermal prediction is justified. Full reference oracle 19780 edge traces.

Extra reproduction from this dir, `R=../../apk-tools/rust/bin/rustc`:
```
for f in check_compact compact_probe comparisons long_probe; do "$R" --edition=2024 -Copt-level=3 -Ccodegen-units=1 "$f.rs" -o "$f"; done
./check_compact && ./comparisons
taskset -c 4 ./compact_probe > compact-reuse.csv
taskset -c 4 ./compact_probe fresh > compact-fresh.csv
taskset -c 4 ./long_probe > compact-long.csv   # 192 repeats / 12 samples; four cases only
python3 summary.py compact-{reuse,fresh,long}.csv
"$R" --edition=2024 --crate-type=lib --emit=obj -Copt-level=3 -Ccodegen-units=1 -Cpanic=abort --target aarch64-linux-android arm_compact.rs -o compact.aarch64.o
```
