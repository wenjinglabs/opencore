# Independent compact-mesh correctness and host diagnostics

Run `voxel-opt/qa/run.sh` with the verified host Rust toolchain.

`baseline_world.rs` is the exact original voxel-slice world source
(SHA-256 5783954541e9d70444a7a50213bb24db410e3f265984d0156d2aa9dc30794174).
The new world and mesh implementations are included directly by path.
No upstream assets or executable dependencies are involved.

The two independent large test groups plus 12 module tests verify:
- triangle orientation and exact area/corners/shared diagonal for every
  packed merged rectangle; expand rectangles to individual oriented unit
  faces and compare complete material-labelled sets against both an
  independent solid-air neighbor oracle and the original mesh;
- original palette precision for all six materials and directions;
- world boundary, empty/solid/checkerboard worlds, multiple seeds,
  multimaterial shapes, and adjacent blocks across chunk seams/corners;
- 56 targeted/random edits: independently calculate which chunk revisions
  should change, rebuild those caches only, then prove every expanded
  cached face still matches the edited world; invalid/no-op edits don't
  dirty any chunk, and previous save format is readable in both directions.
  Load resets revisions so the live rendering cache must explicitly invalidate
  all four chunks (implemented in native/lib.rs).
- Actual aggregate freshly allocated host Vec capacities, not RSS or GPU
  resources. For five generated seeds, 786,432 B old vs 30,720–36,864 B
  packed scratch. Checkerboard: both 442,368 vertices; 24 B vs 4 B each,
  logical payload 10,616,832 vs 1,769,472 B and measured capacities
  12,582,912 vs 3,145,728 B.

An optional release-like host CPU-time probe:
```sh
voxel-tools/rust/bin/rustc --edition=2024 -Copt-level=3 -Ccodegen-units=1 \
  voxel-opt/qa/host_edit_probe.rs -o voxel-opt/qa/edit-probe
voxel-opt/qa/edit-probe
```

For one fixed generated world and edit positions (32 alternating add/remove
actions per arm per sample), eight matched AB/BA groups report thread CPU
nanoseconds (not wall) measured over edits plus all necessary rebuilds.
The observed sample round in edit-probe.csv had paired median candidate
deltas −62.7% interior, −35.6% seam, and −1.7% corner (corner was only 4/8
wins, no reliable improvement). No GPU calls or game frames are measured.
The oracle proves surface coverage and palette equality, not rasterized T-junction
pixel equivalence; native GL offscreen/device tests are separate.
