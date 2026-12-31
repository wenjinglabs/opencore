# Original typed world slots (0.12 candidate)

This release adds actual original finite creative worlds to the existing Rust
preview. It does not run Java Minecraft, Forge/Fabric/JAR mods, arbitrary NMOD1
manifests or Minecraft resource packs. The scene, collision, movement, editing,
geometry and file format are Rust-owned; Android Java coordinates lifecycle,
controls and explicit local operations. No network permission or automatic
upload is added.

## Player flow

- Keep the original VXL1 entry, its existing `voxel-world.bin`, and six material
  IDs. The three fixed typed VXS2 slots each have separate world state, a
  fixed approved amber cube (material 7) in addition to the six originals, and
  the same original finite-world creative controls. No finite inventory or
  Minecraft-specific block behavior. Typed rendering is the native original
  float path; packed experimental mode and VXL1 backup are unavailable there.
- The launcher inspects the three native slot states on a bounded single
  process-wide worker, displays verified empty/ready/recovery/invalid/unknown,
  and shows separate open/new/copy actions. Unknown, invalid/incompatible and
  interrupted-recovery states cannot authorize create/open. A typed metadata
  failure cannot be interpreted as an empty slot. A legacy read is separately
  validated before showing copy eligible.
- New typed scene or copy from the committed original VXL1 requires a confirmed
  named empty target slot. Copy reads the then-current committed snapshot again
  on the worker, validates it and passes those exact bytes to Rust. No import,
  source write, overwrite, deletion, reset or automatic recovery is provided.
  Native creation must return success; then the launcher refreshes actual
  storage instead of marking an optimistic slot ready or auto-entering.
- Opening is synchronous launcher authorization followed by an internal Activity
  launch; no prelaunch asynchronous callback may call the side effect. On GL
  initialization, native activation result 0 and actual active-slot getter must
  match the requested immutable slot before a game frame/input/save is enabled.
  Failed activation never defaults to legacy or another typed slot. A new EGL
  context reactivates the **same** slot, with no auto reload of typed live edits.
  The legacy VXL1 startup restore still happens only on first confirmed legacy
  activation of the process.
- In a typed scene, explicitly tap Save or Save and Return (including Android
  Back). No typed background autosave. Save status must be native 0 before
  returning; failure keeps the current scene available, with visible reason.
  A successful native save updates only the exact typed slot and has native
  transaction/CAS protection. An indeterminate result is shown as unconfirmed;
  re-inspection is required, not a claim of rollback or success. If a dirty
  typed world cannot be switched away from, reopen that same ready slot and
  resolve its save. Unsaved typed edits are process memory only and may be
  lost on process death. Reload requires explicit confirmation that successful
  reload discards unsaved edits and resets view; failed reload retains the
  current scene. Unconfirmed scene can return after warning, without writing.
- Legacy valid background autosave is retained. No automatic overwrite of an
  invalid or incomplete legacy snapshot; a manual overwrite of an invalid
  original requires separate confirmation. Save-and-return does not overwrite
  invalid originals; it offers returning without changing the old file.
- Existing VXL1 backup export/check, typed MCSR read-only inspection/preview,
  and NMOD1 read-only declaration check/sample export remain separate. A typed
  world is never exported as VXL1. No typed backup/restore action yet.

## JNI and status boundary

Launcher (worker) `nativeListTypedSlots(String) -> int[3]` in slot order 1..3;
0 empty, 1 ready, 2 recovery required, 3 invalid/incompatible, 4 unavailable.
Malformed/unknown arrays fail closed. `nativeCreateTypedSlot(String,int,int)`
and `nativeCopyLegacySlot(String,int,byte[])` do not activate worlds. All native
file path arguments are the framework private files directory, never arbitrary
user paths. GL-thread `nativeActiveSlot()`, `nativeActivateSlot(String,int)`,
`nativeSaveTypedSlot(String,int)` and `nativeReloadTypedSlot(String,int)` use
exact IDs and the current native context. The old VXL methods only apply to
slot zero. Result codes: 0 success, 1 argument, 2 inactive/wrong context, 3
missing, 4 occupied, 5 recovery, 6 invalid/incompatible, 7 busy, 8 conflict/
stale/dirty, 9 IO/indeterminate, 10 internal. Unknown results are failures.

The per-launcher `WorldSlotGate` protects UI confirmation and stale visits;
`WorldSlotContract` adapts real native statuses and active-slot confirmation.
Neither replaces Rust file validation, isolation, transaction or owner checks.
The application worker allows at most one inspection/mutation and has no task
backlog. A previously authorized mutation may complete after Activity pause;
its stale result does not launch or present success in a new foreground visit.
Native durability guarantees and compatibility limits are documented with the
store implementation. Host JVM/EGL, cross-build and package policy validation
are not a physical Android lifecycle, driver, throughput, power or FPS test.

The manual performance report adds `world_storage` (`legacy_vxl1` or
`typed_vxs2`) and `renderer_path=typed_baseline` when relevant; no user slot ID
or save contents are exported. Other performance measurement scope is unchanged.
