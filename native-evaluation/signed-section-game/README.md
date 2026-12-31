# Single original controller on a bounded signed section window

Source-only host prototype. No APK changes, disk loading, terrain generation,
Minecraft renderer/assets, Java/mod execution, inventory/survival, multilayer
streaming or compatibility/FPS claims. Directly reuses the existing checked
section-payload-owner Owner, resident planner and MCS2/MCC1 codecs. No second
controller/engine.

## Exact bounds and original approved policy

generate.py mechanically adapts immutable 0.13 Game source pin
88aafcaf662e1ccb3415d703f2184704fa6e6bd0. Default finite trait methods retain
original walls/sky, solid predicate, spawn, DDA stable order/outside semantics,
axis/substep/contact interval cache, actions, movement and view projection.
Generalized controller reads overridable collision wall, cell solidity and
ray cell state; provider still implements exact final remove/place. Original
fixed legacy/typed Game API stays unchanged in production.

Section access distinguishes loaded known air, approved original opaque cube,
missing, unsupported known storage state and outside active window. Explicit
registry-v2 original policy caches raw ID mapping/solid mask, not numeric
raw0; 7 original materials incl air plus explicitly approved fictional amber,
and a synthetic declared unsupported state for guard tests. No Minecraft
builtins/state approximation. Missing, unsupported and outside section window
are collision barriers and terminate ray immediately, neither hit/edit target
nor pass-through. Being supported registry storage does not grant shape.
Placement only into loaded exact known air and policy-bound supported solid;
removal only loaded approved solid. Uses current Owner stamp and canonical
edit_line (marks dirty/revision); no raw mutable payload, pointer or edit
validation bypass.

One Y layer only, local y0..16; unknown upper/lower spaces are closed, not
imaginary sky. X/Z signed global section indexes and aligned block anchor
support +/-30m origin domain; controller uses short local signed f32 frame
anchored to committed center. Radius at most31; local x/z interval
[-16r,16(r+1)), body within safe continuous bounds. Exact checked integer
anchor addition and div_euclid/rem_euclid map negative global cells to
section and x+16*z+256*y index; outside -> barrier. No global f32 coordinates
or floor near ±30m. Global f64 reconstructed for display/report only,
never spatial cell lookup. Keep-pose switch computes integer anchor delta;
checks exact forward f32 representability and reverse equality (including
tiny/subnormal fractions), refuses if precision lost rather than hidden drift.
Prospective body cell interval is same original floor/EPS helper.

## Explicit safe window transaction

Session owns one controller and one bounded Owner, no publicly mutable owner
or arbitrary pose. Initial/teleport position explicit known-air body,
no hidden spawn in unknown. Switch conservatively refuses any dirty resident
entry (even retained overlap), stronger than Owner's dirty leaving policy.
Owner pinned leaving rejects. No implicit load, discard, unpin or ack.
Incoming borrowed exact ordered Key/bytes list, shape/count bounded, validate
new pose from retained views or required incoming checked codec bytes BEFORE
Owner begin/stage/commit. Prospective read uses exact immutable borrowed
bytes; same input validated by actual stage. At most12 body probes, one
temporary parsed section at a time. MCC1 cold preflight charges max encoded
copy+8192B decode scratch; MCS2 one8192B scratch, compared with configured
owner count/byte cap; separate conservative peak record. Preflight occurs
before staging, not additive to simultaneous owner scratch. Owner stages
complete checked data, exact incoming list, then atomic commit under exclusive
mutable borrow. Invalid target/dirty/pin/budget/CRC/shape/origin/duplicate/
missing/unknown pose rejects without changing committed payloads/pose;
partial stages canceled on failure. No fallible operation after commit:
update frame/pose, preserve velocity for overlap keep-pose, reset vertical
velocity only explicit teleport, preserve yaw/pitch. No I/O or implied
durable store; exact caller-verified save/readback acknowledgement only.

## Correctness

100,000 legacy controller replay against actual immutable Game pin, rotating
existing materials: private vertical/position/yaw/pitch/matrix every voxel/
revision, 24,392 deliberate edits and 888 VXL snapshots bit-exact. Directed
section tests cross negative local/global-zero seam physically and by ray,
place/remove exact approved amber/raw/stamps, unsupported/missing block
movement and DDA, no hidden sky, bounded Y jump. Dirty refusal, wrong
ack/directed exact synthetic ack, pin leaving, missing/duplicate/CRC/wrong
origin/unsupported/NaN/budget target, nonrepresentable rebase all preserve
old visible state. Far explicit teleport near +/-30m valid with local
precision. Independent review additionally 150,000 signed Euclidean
coordinate/radius/extreme checks, exact rebase/refusal and late corrupted
NON-body final input after prior staging (both MCS2/MCC1) leave all9 old
entries/cells/stamps and pose intact, pending canceled; valid retry passed.
Final host outputs results/verify.txt and actual ARM64 Android relocatable
object compile with instantiated direct/cache controller; not linked into app
or executed on ARM. results/arm-object.txt.

## Bounded memory and matched host timings

Radius1 active window 3x3 x one layer =36,864 cells, exact 73,728B hot u16
backing, metadata584B, direct Session inline496B on host. Compare original
fixed 24,576 cells, legacy u8 backing24,576B or fixed typed u16 49,152B.
Larger coverage and semantics, not memory reduction. Directed old+new
teleport conservative owner peak155,708B, separate preflight90,172B, no
concurrent extra resident copy. Typical radius1 initial reservation81,980B,
caller synthetic compressed source5,184B outside owner. Registry, allocator
overhead, caller buffers, stack, OS/RSS and rendering additional. No phone PSS.

Paired real controller work in common 32x16x32 region using synthetic
original floor/internal walls/fence, all final pose/material digest/edit count
equal across fixed baseline, generalized finite and section-backed paths.
12,000 steps/sample, 16 alternating AB/BA pairs, host x86_64 thread CPU
and wall, setup/codec stage outside timed loop. Directional contact/idle,
mixed movement/jump fenced, exact place/remove alternating edit. Final
direct uses frozen Owner.view_cells exact hot-key read-only array (stamped
mutation unchanged). Previous exploratory stamped-view data retained separately
and not a controlled before/after speedup claim.

Final new direct paired median change versus immutable fixed baseline:

| Case | generalized finite CPU6 / CPU7 | section direct CPU6 / CPU7 |
|---|---:|---:|
| Idle | +0.7% / -23.8% | +14.0% / +36.7% |
| Contact | +8.7% / -3.5% | +14.3% / +17.8% |
| Mixed | +5.6% / -4.2% | +74.8% / +70.9% |
| Edits | +1.6% / -3.1% | +443.7% / +414.5% |

No robust finite regression in these noisy shared-host samples. Section direct
adds costs for exact Owner lookup, signed/access policy and canonical dirty
edit. CPU6/7 median section mixed ~1.441/1.487 us per step compared to fixed
~0.812/0.840 us; section edit ~0.293/0.283 us vs fixed ~0.050/0.050 us.
Semantic expansion, no whole-game speedup claim. P95 is repeated batch
averages, not individual frames.

## Optional exact epoch/key cell cache: REJECT default

Static zero-sized NoCache default; optional 16-entry direct-mapped exact
local Cell classification cache, compares immutable Owner epoch and stores
full signed key and Access, never raw pointer or unvalidated material.
Clear logical epoch on successful changed edit/commit/pin/verified ack.
Missing/unsupported/outside cached faithfully as barriers. New owner/cache
not shared. 25k shared cached/direct steps +300k random reads exact, actual
air→amber→air edit invalidation, epoch/readback, failed move and successful
teleport to different local-key content. Direct Session496B, candidate768B
(+272B), no duplicated cells.

Actual matched cache vs same final improved Owner direct, 16 AB/BA pairs
per CPU/scenario; controller step, actual edits, seam crossing, random
reads, ordered cold sweep, explicit teleport with complete codec stage+commit.
Final digest and edit count exact.

| Scenario | CPU6 paired | CPU7 paired |
|---|---:|---:|
| Idle | -22.7% | -13.6% |
| Contact | -4.2% | -3.8% |
| Mixed | +5.8% | -0.7% |
| Seam | -8.6% | -11.1% |
| Edits | +15.7% | +13.0% |
| Random reads | +39.4% | +30.3% |
| Cold sweep | +38.9% | +44.5% |
| Teleport | +8.4% | -0.8% |

Some repeated probes faster but mixed gain absent, random/cold/edit clearly
worse. Reject cache as default; keep direct read and exact optional experiment.
Example CPU6 direct/cached mixed1.727/1.867 us, edit0.287/0.351 us,
random0.011/0.016 us per op. Timing setup outside loops except teleport
explicit in-memory stage/commit (no I/O). No physical device or FPS claim.

Run with verified Rust1.97:
    python3 generate.py
    RUSTC=/path/to/rustc ./run.sh /tmp/signed-test
    RUSTC=/path/to/rustc CPU=6 ./run-bench.sh /tmp/signed-bench
    RUSTC=/path/to/rustc CPU=7 ./run-cache-bench.sh /tmp/signed-cache
    python3 summarize.py results/direct-cpu6.csv results/direct-cpu7.csv results/cache-cpu6.csv results/cache-cpu7.csv
    rustc --edition=2024 -O --target aarch64-linux-android --crate-type=lib --emit=obj arm.rs -o /tmp/signed-arm.o

No production source touched. Next gate actual section-local original cube
renderer with matching policy, relative anchor and immutable resident stamps.
