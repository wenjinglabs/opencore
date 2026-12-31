# Manual original-world backup and inspect-only import

This release adds two explicitly non-destructive backup tools. It does not restore a file into live Rust state or the committed slot; no Minecraft world, resource pack, modpack, arbitrary binary or nested archive is accepted as an original world. Restore remains disabled until a separate verified transaction/recovery design and actual Android interruption tests are available.

## User workflow

- In the lightweight launcher, **导出已保存世界** reads the last logical committed private slot, validates it and lets the user choose a document destination for an exact VXL1 backup. It does not create a new save, start the native engine, copy it into the app, or migrate/delete legacy AtomicFile files. A legacy .bak is the old logical committed version, and a .new-only file is uncommitted. A corrupt committed file (up to 64 KiB) can be exported only via the clearly labeled raw-corrupt .bin action; the original file remains untouched. Oversized/unreadable files are rejected, not truncated. A symlink masquerading as the private committed file is rejected.
- In the initialized game, **世界备份 → 导出当前世界** explicitly takes the native in-memory VXL1 snapshot on the GL thread and verifies it, then offers a document destination. This includes current block edits without saving or replacing the private slot. The snapshot does not contain camera position/rotation. If the app later dies before export is complete, the in-memory export may expire; manually save important edits if desired, first backing up a damaged old save.
- Both launcher and game can **检查 VXL1 备份（仅检查）**. Android's document chooser grants temporary access to a selected file, read on a worker with a fixed length limit. The app displays its seed, dimensions, count of non-air blocks and validation outcome. It never calls nativeLoad or writes private files from this path. File names/extensions are not trusted.
- World export and inspection document chooser handoffs do **not** run the game's normal onPause autosave. A bounded main-thread picker gate matches result type, clears pending export data on cancel/failure/finish, rejects mismatched/stale results, and restores ordinary autosave behavior afterward. The in-memory preparation interval is also protected. This prevents picking/canceling a backup from implicitly overwriting a corrupt or older committed save. Foreground input/pacing are still paused normally. App death before the external export returns loses the pending in-memory snapshot, not the old committed private file.
- All writes here target only a user-selected document provider; the app confirms successful writing/close (not a provider-side cloud backup guarantee). The app has no network permission and does not automatically transmit/sync. The user-selected provider can itself sync or upload the exported file. Provider reads/writes are byte-bounded and use a dedicated lazy worker separate from exit-marker I/O, off the UI/GL threads, but no universal provider wall-time guarantee or cancellation is provided; a stalled provider may delay the operation.

## Strict VXL1 contract

The Java validator matches the existing native world module: fixed 12,304 bytes, 12-byte header VXL1, version 1, dimensions 32×24×32, little-endian unsigned seed; 12,288 packed bytes (two IDs per byte, each nibble must be 0–6); final 4-byte little-endian CRC-32/ISO-HDLC over the preceding bytes. Extra/trailing/truncated data, invalid IDs even with recomputed CRC, or incorrect version/dimensions are rejected. CRC detects accidental corruption, not authorship/authentication.

No save-format or native/JNI changes. Original game slot remains voxel-world.bin. No hidden deletion or backup rotation. No restore button or application of inspected files. A future restore must first durably preserve both the old live world and old logical disk bytes, handle interruption across native/disk commits and rollbacks, then undergo independent Android runtime validation before enabling mutation.

## Verification

- src/io/opencore/voxelpreview/WorldBackup.java: pure exact validator, bounded stream read and read-only logical committed-file selection.
- WorldDocumentGate.java: pure game picker and cancellation protection.
- LauncherActivity.java, MainActivity.java, VoxelApplication.java: explicit user dialogs, GL native snapshot, bounded document worker.
- tests/world_backup_contract.py: 72 assertions with actual native Rust-generated fixture when RUSTC points to the restored compiler. Checks strict format/CRC/nibble IDs, oversize/nonprogress, legacy committed migration selection without touching disk, raw corruption/empty/oversized data, symlink rejection and matching/cancelled chooser gate. The existing frame/pacing/input/stats/exit tests are also retained.

No physical Android UI/document-provider or process-kill behavior was run in this cloud. The manual save/restore/storage pipeline itself is unchanged. These host tests do not prove that OEM document providers honor output durability or Android lifecycle task restoration.
