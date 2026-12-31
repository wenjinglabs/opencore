# Finite original crafting demo (0.15 candidate)

The app now offers one **separate finite inventory / crafting test** using the
same original Rust Game controller and original GLES3 float renderer. No
second engine, Java/JVM, Minecraft assets/Forge/Fabric, arbitrary NMOD execution,
Minecraft survival or modpack parity. The original VXL1 world and all three
creative VXS2 worlds retain their independent infinite-material behavior and
existing save/backup formats. The new demo is logical slot4, fixed internal
NWP1 pair slot1 in a separate private native directory; Java never writes or
splits the pair snapshot.

## How to test

1. From the launcher, find **有限库存 / 合成测试（原创）**. If the separate native
   slot is actually empty, explicitly confirm **新建有限合成演示**. The native
   store must confirm no-clobber creation of a new original finite scene; the
   launcher refreshes status rather than assuming successful creation. No
   copy/migrate from old worlds, no reset/delete/refill, no automatic entry.
   Open ready or same currently active in-process scene (status6 can resume
   dirty state; it never claims durable save). Blocked/unknown/busy/incompatible
   slots cannot be created or opened and preserve candidate data. Original and
   typed creative slots remain usable when this separate status is unavailable.
2. In the finite scene use the same movement, aim, crosshair and reach/overlap
   gates. Initial original **板岩 ×4 / 琥珀瓦 ×0**, default selected amber
   even when empty. Native-confirmed inventory always visible; tap either
   material to select. Empty selection disables placement (native independently
   rejects all invalid stock/actions). Press **合成 2 板岩 → 1 琥珀瓦** to consume
   two and get one; deliberate successful place consumes exactly one selected
   item. Native selection and recipe pre/post checks determine actual UI
   confirmation. **销毁·无掉落** removes an eligible block, never drops/refunds or
   replenishes stock. Once stock is depleted it remains depleted; this is not
   mining/survival. No Java-side stock calculation used as authority, no generic
   crafting inventory or external mod input.
3. **保存** explicitly commits the same world's **complete NWP1 world+inventory
   pair** in Rust. **保存并返回** (including Back) returns only after actual
   confirmed same-slot native save and consistent inventory result. No finite
   background autosave, no overwrite of original/typed slots, no blind retry
   after uncertain save. Native state dirty/needs-reopen blocks switching away;
   keep scene with clear error. If pair save unconfirmed, **读取** asks explicit
   confirmation that successful same-primary validation discards unsaved world
   and inventory/crafting edits, resets camera and default amber selection.
   Failed/blocked/incompatible reload leaves current scene, never refills or
   falls back to another slot or backup. Needs-reopen allows moving/viewing,
   durable edits/craft/save blocked; UI asks explicit reload and fresh sync.
4. The experimental packed mesh toggle and VXL1/VXS2 backup controls are not
   available in finite mode. Existing typed/legacy controls remain unchanged.
   Valid finite scope can use ordinary local callback performance window or
   explicit sustained measurement and manual export (see schema below).

## JNI and UI safety

Actual launcher worker `nativeFiniteStatus(String filesDir)` status0 empty,
1 durable-ready, 2 recovery-required, 3 invalid/corrupt, 4 unavailable, 5
incompatible, 6 same currently active finite scene, 7 other store busy.
`nativeCreateFiniteDemo(String,int seed)` no-clobber new only; combined list
retains separate checked typed/finite status handling. Exact `nativeActivateSlot(dir,4)`
and `nativeActiveSlot()==4` gate before any game frame/input/save. Existing
legacy `nativeSave/Load` and typed slot save/reload are not used for finite.
`nativeFiniteInfo()` returns exact six integers `[slate,amber,selected,dirty,
needsReopen,lastAction]` or null; counts slate0..4 amber0..2 weighted≤4, selected
1 slate/2 amber, dirty/reopen0/1 (reopen implies dirty), lastAction 0 unchanged,
1 changed, 2 no stock, 3 blocked. Native independently validates actual whole
world/stock conservation on load. Only actual confirmed snapshot, never
invented zero inventory. GL `nativeFiniteSelect(int)`, `nativeCraftFinite()`,
`nativeSaveFiniteDemo()`, `nativeReloadFiniteDemo(boolean confirmedDiscard)`;
0 confirmed success, codes1..10 old meanings plus 11 incompatible, 12
indeterminate, 13 insufficient, 14 needs reopen. Explicit reload sends true
only following confirmation; no periodic reload. Native frame expected no-stock
or blocked action reports frame success with action marker (not a fatal GL
error); actual renderer errors retain existing failure behavior.

Finite command generation and immutable publication sequence prevent stale or
cross-instance UI results. Selection/craft cannot overtake a pending place or
remove pulse; commands disabled while pending, actual snapshot rechecked
before/after. A focus/lifecycle change before queued mutation prevents starting
it; an already authorized in-progress operation may finish, but stale result
does not grant any later action and foreground sync reads actual state. Native
remains authoritative for every action. Inventory query only after initial or
explicit/lifecycle sync, actual edit pulse, selection/craft/save/reload; no idle
per-frame JNI getter, no periodic file read. Menu save/load queue failure
restores UI without falsely returning on save. Save/reload and edit/recipe
prechecks never alter a different world or reconstruct old file data in Java.

## Diagnostics schema 0.15

Both current app0.15 manual JSON kinds `voxel_gl_callback_diagnostics` and
`voxel_sustained_callback_session` use **report_schema_version 2**. Exact field
sets and measurement/resource/invalid semantics are unchanged from 0.14 v1;
only scope enum addition `world_storage=finite_nwp1` requires corresponding
`renderer_path=finite_baseline` when a timing window exists. Legacy `legacy_vxl1`
with original_baseline/packed_experimental and typed `typed_vxs2` with
`typed_baseline` remain unchanged. Ordinary timing_window may be null; finite
export requires actual native finite activation. Sustained Start uses exact
active slot4 and real renderer path; no fall back to old storage labels.
Existing 0.14 v1 exported records retain original schema; separate triage
must explicitly accept v2/current app version. Reports never include slot
number, stock, pair data, selected item or world identity. Current schema
continues existing optional ordinary manual device/feedback choices and
sustained no unique/raw device identifiers. No automatic upload, network
permission, clock/quality/pacing changes. File chooser provider may sync.

Sustained scope and focus invalidation unchanged; explicit craft/placement are
user workload, not automated quality changes. Finite craft GL command runs
outside measured per-callback work; resulting scheduling delay can be reflected
in adjacent callback intervals, not claimed as per-action timing or presentation
FPS. Whole-device power, actual peak memory, FPS and physical ARM behavior have
not been established by host tests. The same 30/60/120s manual measurement and
optional sparse PSS/thermal remain default off until user starts.

## Verification

`tests/finite_demo_production_contract.py` compiles actual production inventory
parser/gate and verbatim extracted GameRenderer finite select/craft/observe/
onDrawFrame/save/reload/menu methods with Android/JNI boundary stubs.
14,207 exact stock/status/command/epoch assertions +39 route assertions, idle
100 callback test zero finite getters after initial sync, no-stock expected
frame, finite-only routing, no fallback, uncertain-save and confirmed same-slot
reload, stale and failed menu queue. Existing typed save/slot, sustained scope
and other Android regressions remain required. Actual Rust/JNI/JDK EGL and
separate JVM pair persistence tests are in native `../finite-qa/`; they test
the real controller/store, not simulated Java stock. Host JNI/EGL/cross-build
and source reviews are not a physical Android UI/GL lifecycle/power test; use
the signed preview on a phone to verify visual controls, real storage and
manual reports.
