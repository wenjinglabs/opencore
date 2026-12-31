# WIP: original column-plan materialization (isolated candidate)
Separate A (exact selected .25 original) versus C, **not** an extension of
the rejected direct-gap default. Baseline actual plain scalar materialization
loop calls generator::base for each of 4096 cells, including repeated
X/Z hash, corridor and height derivation across 16 layers. Prior actual
selected F256 operation CPU/alloc profile in finite-materialize-direct.
Candidate mechanically factors the exact pinned scalar generator into one
shared column calculation and unchanged material-height rule, uses 256 small
column plans once per validated section (no heap), preserves all relevant
authored-base checks before output, and uses exact provably uniform lower
and upper whole planes. Independent literal old scalar oracle is test-only.
No production/default, save or owner changes. Actual tests/timing/ABI pending.
