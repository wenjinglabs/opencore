# Original NMOD1 declarations (read-only)

The launcher now offers **检查 NMOD1 声明（只读）**. The user selects one local text declaration (at most 64 KiB; filenames/extensions not trusted). A dedicated lazy background document worker permits only one operation at a time, reads at most the maximum plus an oversize check, and invokes the actual linked Rust NMOD1 strict parser. The app never loads Java/JAR, scripts, native plugins, Minecraft/Fabric/Forge mods, resources, or external dependencies; there is no installation, apply, execution, crafting, gameplay mutation, save copy, or network operation. Missing dependencies are explicitly rejected rather than discovered/fetched. Cancel/stale picker results do nothing. Byte bounds cannot guarantee a selected provider's wall-time responsiveness; its own sync is outside this app.

## NMI1 report contract

Dedicated JNI method NativeModInspector.nativeInspectNativeMod(byte[]) returns a bounded 94–863 byte binary report: ASCII NMI1, an 84-byte little-endian header (status, v2 registry, 115 built-ins, extension-state/item/recipe/package counts, reserved zero, 32-byte raw registry SHA-256 and 32-byte raw pack SHA-256), then five length-prefixed ASCII fields (package namespace, canonical version, first state, first item and first recipe; tabs permitted only in canonical state). Native error codes 1–30 have zero counts/hashes and empty text; the UI displays the specific reason without pretend metrics or fingerprints. Successful reports have package count one and coherent counts/samples. The Java wrapper independently validates report length/schema/status/bounds/ASCII/error sentinels, the reported owner/version, counts, and first canonical sample names against the selected bytes. Rust remains the authoritative declaration parser; Java does not implement or execute a mod.

The UI shows package namespace and version, registry version and built-in/new state counts, item and shapeless recipe counts, two SHA-256 fingerprints as 64 lowercase hexadecimal characters, and bounded first sample names. These fingerprints describe content identity, not any signing, trust, compatibility or gameplay guarantee. Storage-only states/items and recipe metadata are not game behavior.

## Manual example export

**导出原创 NMOD1 示例（手动）** offers the exact 448-byte original synthetic native-demo.nmod from native-evaluation/native-mod-manifest/samples/native-demo.nmod. It declares two fictional storage states, two items and one shapeless recipe; no code or game assets. This button writes only the destination explicitly chosen through the Android document picker. It does not copy a mod into the app, touch a private save, trigger inspection automatically, or load it into a registry/world. The example can be separately selected for inspection. The chosen document provider may sync; the app has no network permission or automatic upload.

## Verification

- NativeModInspector.java: real JNI declaration, strict bounded NMI1 response decoder/metadata display and original sample bytes.
- VoxelApplication.java: one-in-flight dedicated worker, bounded content stream and selected-document sample export.
- LauncherActivity.java: explicit picker, manual export and selectable local result. Existing MCSR viewer, original engine and VXL1 storage paths untouched.
- tests/native_mod_inspector_contract.py: run with HOST_JNI_DIR set to the native team's actual host libvoxelpreview.so directory. JDK -Xcheck:jni verifies 2,668 assertions: exact sample content and pinned registry/pack fingerprints, exact canonical key order and namespace/version bounds, missing dependency, unsupported record/behavior, ASCII and reserved namespace rejection, exact 65,536-byte/600-item acceptance and oversize rejection, malformed/trailing/truncated NMI1 fields, sentinels and 2,500 bounded random reports.

No actual Android picker/provider, physical phone or full-game compatibility test is claimed. Native agent separately validates ARM64 linkage and JNI exports. No APK signer changes or runtime game mutation are part of this UI patch.
