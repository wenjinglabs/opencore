# Exact selective 3D proof rows across committed epochs (source-only)

Isolated candidate against canonical .23/.24 separate original read-only
and D224 modules. No production change, APK, default policy, external
deployment, second engine, F256, new save data/schema, or changed graphics
quality. Existing prior code-layout and unretained R/C/X negative
experiments remain rejected; see PREVIOUS-UNRETAINED.md for clearly
scoped observed history.

Presenter::prove already stores a complete fixed18-row exact
(signature, byte count) proof. On a changed owner epoch, original code
rebuilds every section's exact CPU geometry even if only one cell or a
metadata stamp changed, then discards the float scratch. This trial
recomputes every live committed full signature including actual six
neighbors/presence and exact material policy. Only if an immutable
complete previous proof has the same unique owner, strictly earlier
epoch and exact equal current row signature does it reuse that row's
previous proven byte count. Current Frame/epoch/actual first owner
guard, same-frame ordered index+key check, bounded18 lookup on shift.
Misses still run the exact original checked float builder. Old proof
remains untouched until the entire new proof succeeds. Warm same-key
return unchanged. Scratch capacity reservation, named peak telemetry,
renderer admission and actual rendering/upload/cache/GL/fault/receipt
are unchanged: no allocation savings claimed merely from this patch.
All edits/metadata ACK/pin/commit increment guarded owner epoch; stages
and cancellation never mutate committed cells. Full signature includes
metadata revision, generation, dirty/pinned and all neighbor presence;
not a hash, pointer, collision or scene revision shortcut.

Exact canonical source generator pins all272 native leaves; only
generated presenter.rs differs, no old actual repo source changed.
Code/proof checkpoint first; actual host correctness and CPU/latency
measurements pending, no default recommendation.
