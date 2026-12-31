# WIP exact F256 collision study checkpoint (not final performance result)

Pinned finite pack production-equivalent original engine source, no APK,
no change to production, SWD2 generator/persistence, user worlds or remote.
A original; B single exact aligned-section collision box borrow; C
bounded grouped section intersections when seam spans ≤2 sections per axis.
Both preserve pure collision OR and missing/unknown barrier (ray and
physics untouched); C may reorder pure boolean checks across sections,
not ray tie/order. Scalar fallback for other worlds, B seams and C larger
seam boxes. No retained raw pointer/occupancy cache. P separate baseline
instrumentation only.

Complete actual P counts for seven finite routes ×10k controls, two
affinities, same work and digest. Source/checkpoint manifest includes
only completed P reports and source. Candidate tests and normal balanced
A/B/C timing/ARM still underway; do not interpret profiling time as
candidate speed or claim any phone/production result.
