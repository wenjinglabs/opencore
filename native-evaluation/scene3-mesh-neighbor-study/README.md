# Actual 3D Indexed CPU mesh neighbor study (WIP)
Source-only separate selected `.25` F256/D224 clone, no default, APK or native ABI changes. Profiling actual selected F256 cold/cache/craft/paid edit/diagnostic/signed shifts, measuring indexed mesh build and emit thread CPU clocks separately from subsequent counting/reporting. Actual complete private RGBA+D24 and default preswap bytes / call trace equal to prior exact baseline. Profile source instruments only generated `mesh3.rs`; not timing evidence for whole draw. Candidate pending measured actual geometry profile and independent correctness review. Existing frozen original scene/cache/owner/registry/renderer sources unchanged.

Actual caller-separated profile (exact pre-existing GL trace byte-for-byte):
238 renderer Indexed builds and 144 separate pre-existing presenter proof
builds. Proof logic unchanged; only profile `#[track_caller]` classifies
sites. For steady diagnostic: 18 rebuilt sections, 33,025 known opaque,
23,291 interior (70.5%); 15,994 all-six-same raw (68.7% of interior,
48.4% of all opaque); 21,241 fully opaque (91.2% interior). 187,014 of
198,150 neighbor tests occluded (94.4%), 6,106 visible, 5,030 deferred.
Paid edit on cache: four rebuilt sections, 7,764 interior/5,342 all-six-same.
Cache steady, camera and craft hits incur zero mesh builds. Profile mesh
CPU varies substantially (steady diagnostic ~1.1–4.5 ms); not a frame
speed measurement. No change to existing proof rows or proof policy.

Candidate C (`interior.rs`) checks one fully-interior condition per known
opaque center, obtains exact six raw same-section neighbors. If all six
are equal to the already-classified opaque raw center, no exposed or
deferred faces; safe skip before six neighbor classifications. Otherwise
classify six exact raw values, then use the unchanged y,z,x and face
order, same color/position bits and `reserve6` sequence. Outside interior,
use original validated opposite neighbor lookups; unknown not air.
Control B omits same-raw skip, retaining direct interior offsets. A is
frozen actual Indexed build. No extra retained owner, array, cache,
quantization, greedy geometry or raw ID assumption. Local six-value
array only. Tests/bench use exact original generator and checked 3D
payload owner; synthetic adverse cases separately labeled. Actual
Android renderer proof pending.
