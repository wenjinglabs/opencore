# Finite original native-pack controller vertical slice (isolated)

**One original gameplay/controller algorithm, source prototype only.**
This module compiles the existing committed `voxel-opt/native/game.rs`
directly via #[path], using its identical generic `Game<W:PlayWorld>`,
DDA ray, reach, movement, jump, collisions and overlap gate. Does not
modify that source, existing creative APK/JNI/UI/world save, or create a
second game/controller. Only the storage/transaction adapter differs from
the current creative typed mode. No imported assets, Java mods, full
survival, modpack compatibility, rendering/FPS or on-device claim.

## Explicit test pack and finite stock

A fixed ORIGINAL declarative NMOD sample (native_demo) assigns full opaque
cube approval and original RGB for two exact states, amber_tile finish=matte
and slate_chunk grade=rough. Native engine's approved catalog remains exact,
not Minecraft grass/leaves or a foreign mod loader. Fixed four-slot starter
inventory slate4, amber0. Explicit `craft_amber` runs the actual existing
manifest recipe slate2 -> amber1, no implicit craft/free stock. Two crafts
consume all slate4, grant exactly two amber units. `select` only these
approved exact item names, no automatic fallback or zero-stock fabrication.
Selection may be empty: actual successful controller placement consumes
one unit; if stock absent no change. This is a tiny **finite placement**
prototype (not a full inventory UI or survival resource economy).

Game action pulses unchanged from shared controller: 1 remove, 2 place,
4 jump. **Removal is deliberate destruction, NO drop, refund or item grant**,
including previously placed cube. Label it explicitly in any future UI,
not survival mining. It uses the same actual controller hit/reach and
checked world edit to original air; increments paired generation on a
changed cell, leaves inventory exactly unchanged. Empty/noop/rejected
action leaves both and generation unchanged. Recipe is inventory-only
transaction gen+1, world unchanged. Additive pair.rs APIs in isolated
native-inventory-world-pair prototype only; existing NWP1 format unchanged.

## Immutable selected-item optimization

Initial unbound path re-resolved exact canonical item→approved material
on every valid controller placement. Selected `PlacementToken` now binds
actual private-field BoundItem + BoundMaterial once via Session catalog
at selection. Both immutable and pack/policy scoped; no exposed raw
setter, no user mixing item with different state. This is **not reservation
or permission to bypass inventory**. On each action:
1. actual Game controller checks reach ray, empty target, player overlap;
2. Session rechecks exact pack, checked generation, live bounds/target;
3. validate token material against current catalog policy and solid
   classification;
4. clone finite inventory and actually remove BoundItem one count; pack/
   item validity checked again, insufficient stock aborts; remaining count
   determined before commit;
5. existing world edit validates exact policy, live cell and checked
   revision; on success move inventory and increment paired generation.

Tokens from foreign pack or same numeric/material code with differently
approved policy reject before persistent mutation; stale selection after
depletion still rejects against live inventory/target. Same deterministic
outputs and revisions as prior canonical binding on each placement. One
token per active selection, not per block or inventory stack; no heap
allocation per placement. World, inventory and catalog mutable references
do not escape FiniteGame public read-only session view.

## Explicit pair save/reopen

FiniteGame owns exactly one original native Game<FiniteWorld>, one PairStore
for dedicated 0700 child `native-inventory-world-pairs-v1`, one boxed prior
exact NWP1 bytes CAS. Create is explicit new independent slot1..3 and
original terrain builder; same underlying World seed, migration copy into
typed owner; no slot0 path. Test-only fixture can prepare a synthetic
legacy flat world plus designated target supports, not access real saves.

`create_demo(store,slot,seed)`: fixed approved pack, finite initial slate4,
empty stock of amber, durable no-clobber new NWP1 generation1, then actual
controller. `step`: existing static generic Game algorithm, result Changed/
Unchanged/NoStock; expected no-stock doesn't panic. `craft_amber` explicit
declared recipe; `select` explicit approved item. `save` explicit exact-old
whole NWP1 CAS with existing checked PairStore, previous pair backup/atomic
rename/fsync; not independent world/inventory writes or per-frame I/O.
On any persistence error keep current in-memory pair but mark needs_reopen
and block further durable-state actions/save, no blind retry or automatic
fallback. Caller can inspect/recover/export by separate reviewed Store
workflow before explicit reopen. `reopen_demo` requires clean valid primary
and same exact pack/catalog, no restoration from backup without explicit
choice. Player/camera/view matrix, selected tool, motion remain process-local
and reset to original safe spawn/default amber on reopen; only the pair
generation/world/stock persisted. No player-position survival save claim.

All filesystem effects in host tests only under isolated private temporary
directories; original VXL1 and live VXS2 files and engine unchanged.
Actual mobile integration would need explicit separate UI mode/stock display/
recipe/destroy-no-drop label and error states, existing controller renderer
hook, practical on-device persistence/permissions/crash tests. This source
does not ship such UI or install anything.

## Performance and memory

Host Linux x86_64 CPU4, Rust 1.97 optimized codegen-units=1. Same original
Game source and equivalent typed dense world for every arm:
A current typed creative trait adapter methods (infinite placement),
B exact finite Session.place canonical binding on every valid placement,
C finite selected token route. Original 2-arm preliminary baseline
retained host-unbound.csv/no-stock-unbound.csv; final host.csv uses all
six A/B/C permutations ×4 =24 balanced groups, thread CPU+wall. Each
valid sample 150 distinct aimed targets with identical geometric supports,
stock enough (160 total) and explicit pose before each action. Invalid
overlap/sky samples 2048 actual controller action pulses. Setup asset-free
fixture, pack/catalog and world/inventory outside timed region. Full
world cell equality A/B/C, finite inventory and entire NWP1 exact equality
B/C each pair. No creation/save/fsync in action timing.

| Actual action | Creative A ns | Finite unbound B ns | Finite token C ns | C vs B paired CPU |
|---|---:|---:|---:|---:|
| Valid place | 43.6 | 342.0 | 112.2 | **-66.4%**, 23/24 wins |
| Invalid overlap | 24.2 | 26.0 | 26.2 | +1.4%, 8/24 wins |
| No hit / sky | 52.5 | 54.2 | 54.2 | ~0%, 12/24 wins |

Token valid finite path still +155.7% paired CPU vs creative (absolute
~69 ns extra per deliberate action at these host median values), not
a universal speed win over creative. Invalid overlap token ~2 ns extra
vs creative, sky noisy near-flat. No-stock finite-only separate 24 AB/BA
pairs, 2048 legitimate reachable pulses but empty inventory, identical
unchanged pair; unbound 354.0 ns → token 84.1 ns, paired -76.8%, 24/24 wins.
Creative has no comparable stock error; no fake comparison. No phone
throughput, FPS, battery, thermal/device performance claim from sub-us
host action microbenchmarks.

Exactly one resident typed world backing 49,152 B plus actual inline
Inventory304 B and one generation8 B, Pack/Catalog registry objects.
No duplicate legacy world retained; same original builder temporary only
on explicit create/migrate. Game has one typed selected token (two bound
IDs carrying fingerprints, not per-world-cell data). Valid placement
uses 304B inventory clone + existing 256B slot removal plan, no cloned
dense world or hot I/O; removal no inventory allocation. One retained
complete prior pair ticket <=49,716 B in boxed slice, and bounded existing
save/Store temp buffers (documented separately in pair STORE.md).
No hard allocator/RSS/OOM claim; benchmark arms coexist outside timing,
not representing multiple resident production worlds.

## Verification

23/23 host tests (6 new finite adapter, 5 inherited actual Game controller,
12 inherited original world/state-registry/SHA), exact prior NWP1 pair
regression 18/18. Actual valid ray placement of last crafted unit, no-stock
geometry gate/reach/player overlap/no-hit, defensive direct occupied/
bounds identity, same numeric cross-pack/policy token no mutation, alternate
finite approved selection, explicit destroy-no-drop, insufficient recipe
rollback, durable pair save/noop/reopen and post-publication uncertainty
guard. Original VXL1 generation all 24,576 cells exact and existing original
file untouched. ARM64 Android API29 relocatable and link-only cdylib
probe retaining actual controller/Session/PairStore references, 16 KiB
PT_LOAD alignment; no ARM/device execution. No physical crash/power proof
beyond earlier reviewed store tests.

Run `RUSTC=<rustc> CPU=4 ARM64=1 LINKER=<NDK aarch64-linux-android29-clang> ./run.sh`.

## Narrow production integration after 0.14.0

The subsequent production bridge uses this same controller/storage module
for explicit external slot4, internal NWP1 slot1 only, separate private
parent under trusted framework filesDir. Actual user UI and save paths
remain separate from all VXL1 and VXS2 slots. FiniteGame now checks fixed
4-slot demo stock on create/reopen: slate + 2×amber across both remaining
inventory and placed custom world cubes ≤4. This rejects otherwise
codec-valid overstock, no automatic stock refill. Explicit confirmed
same-primary reload is the only discard path; old in-memory state retained
on bad/recovery/foreign/invalid stock. Dirty/uncertain must save or confirmed
reload before switching; in-process same active slot resumes existing
state rather than reload. See ../voxel-opt/finite-qa/README.md for actual
JDK/EGL regression and ARM build evidence; API29 crossbuild only, no
physical phone test. Synchronous explicit native save/craft/reload on GL
owner queue, timing excluded/reset, never per-frame I/O.

Movement-only benchmark (movement.rs, movement.csv), 10,000 input steps
each idle/continuous wall-contact/mixed seed route (30,000 exact pose,
yaw, pitch and all16 matrix floats bit-identical across creative/finite
before timing; exact cells and stock/generation unchanged), 24 alternating
paired CPU/wall measurements per route. Median creative→finite idle
59.7→60.0 ns (paired +2.1%), contact164.6→168.4ns (paired -3.1%, noisy),
mixed767.7→824.9ns (paired +6.2%,2/24 wins, absolute +57 ns/step).
No claim faster movement; same static generic Game occupancy directly
uses dense cells, no per-frame inventory getter. Bench covers no GL,
file operations, JNI or real phone. Current reference float renderer and
extra finite EGL ownership checks are not claimed optimized by this result.
