# Local MCSR v1 typed-section inspector

The launcher now offers **检查类型化区块（MCSR v1）**. The user explicitly selects one document; the app reads at most 4,120 bytes plus an oversize check, requires the fixed length, and invokes the actual linked Rust typed-section inspector on a dedicated lazy background worker. At most one inspection is in-flight; cancel/stale picker results do nothing. A slow user-selected provider can still delay its own operation (byte cap, no universal provider wall-time guarantee), not the GL or exit-marker worker.

The native method is the dedicated TypedSectionInspector.nativeInspectTypedSection(byte[]) → int[92]. It loads the already packaged voxelpreview library and uses an isolated one-section typed core with no GL/game-world access, no retained FFI handle and no writing of private saves. Existing VXL1 world backup/inspection and gameplay remain independent. This does not read a raw Minecraft .mca region, load Minecraft or a modpack, generate complete world meshes, or implement gameplay/light/redstone behavior.

## Result semantics

The Java UI verifies the exact report length/schema/registry, origin alignment/domain, header/CRC and 72-state payload histogram, typed section density and logical dense payload, and conservative UNIT face/deferred counts on the selected bytes before displaying a successful native result. This small count-only cross-check does not construct render geometry. The actual result is the native Rust report. Native import failure yields no reported cell/storage/mesh counts. No mesh is generated from unsupported states; their native state ID and local coordinates are checked against the input and reported without replacing them with opaque blocks. Other mesh errors likewise do not display geometry.

MCSR registry v1 has 72 exact storage identities, not all Minecraft blocks or state behavior. The UNIT mesh supports only air IDs 0–2 and the exact full-cube subset 3–6, 9–11; grass/leaves/lever/snow states remain typed data but are unsupported by this mesh mechanism. The isolated inspector has only one section, so all exterior neighbors are unknown: it reports deferred boundary faces separately rather than treating unknown neighbors as air or drawing those faces. Known UNIT face/quad counts are not GPU draws, presentation FPS or a complete multi-section world. Logical dense backing bytes are not total memory, PSS or GPU memory.

The raw selected file and result stay in memory; no automatic export, persistence, account lookup or network communication. The UI optionally lets the user select/copy its displayed details, but does not send them. The selected document provider may have its own sync behavior.

## Testing and limitations

- TypedSectionInspector.java contains the JNI declaration and exact fail-closed report validator/formatter.
- LauncherActivity.java and VoxelApplication.java implement the explicit picker, bounded read and one-in-flight worker.
- tests/typed_inspector_contract.py compiles the actual native typed_core_safe and typed_inspector modules on host using RUSTC, runs 80 real report fixtures (all 72 uniform IDs, mixed/checker/random/unsupported sparse and malformed exact inputs), and runs 360 Java report consistency/rejection assertions including mutations to all 92 returned fields.
- Tests use synthetic original MCSR fixtures. No private save or actual player region read. No measured ARM64 phone performance, Android document-provider/foreground execution, GPU display or full-game compatibility is established. The native agent separately verifies JNI/ARM64 packaging.
