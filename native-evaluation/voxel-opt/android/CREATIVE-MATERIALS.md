# Original-game creative material selection

The original finite Rust voxel demo now exposes a compact six-color material palette at the bottom of the game scene, in two rows. These are the original world's already-existing opaque block IDs and base RGB colors, not Minecraft's typed registry, textures, inventory, survival, or mod behavior:

| Original ID | Label | Base RGB |
|---|---|---|
| 1 (default) | 草地 | 89, 166, 71 |
| 2 | 泥土 | 122, 74, 41 |
| 3 | 石材 | 122, 130, 138 |
| 4 | 沙色 | 214, 194, 125 |
| 5 | 木材 | 135, 87, 46 |
| 6 | 叶片 | 48, 122, 64 |

Only a deliberate palette tap requests a native selected material change; it does not place or remove anything. Only the existing Place action may place the currently selected ID. Existing movement, collision/raycast, remove priority, action bit/coalescing semantics, save/load and VXL1 layout are unchanged. There is no automatic behavior/quality change or preference persistence; new process default remains 1, native Game preserves selection across GL/Activity recreation and VXL world load, and selecting a material is not saved in the VXL file.

## Confirmation and input ordering

- Same game MainActivity JNI, static nativeSetMaterial(int) boolean and nativeGetMaterial() int (0 unavailable), used only on the existing GL thread; native rejects IDs outside 1–6. Menu, typed viewer and mod inspectors cannot change selection.
- Initial context/resize, activity resume/pause and successful world load request a one-time getter synchronization. The GL callback services this after successful native frame work, not in the old timing-work section. A two-counter atomic epoch gate invalidates stale confirmations; there is no per-frame native getter or automatic setter.
- The UI shows current selection only from the native getter. Palette and Place remain disabled until the material is known; if getter fails, a label retry requests a read-only resync. During a deliberate pending selection, Place is disabled until native setter/getter return. A queued older Place pulse is explicitly checked before accepting a new selection; the user is asked to wait for it rather than reordering that placement onto a new material. If a frame already consumed the pulse, GL serial execution completes that frame before processing the later setter. Other action bits and movement remain unchanged. Failed/unavailable selections show the actual getter-confirmed state or unknown.
- A user can tap another material after confirmation and then separately Place using the existing reach/collision rules. Rapid same-action taps still follow old pulse coalescing behavior. No fake geometry or world write occurs merely because a swatch is selected.

## Verification

- CreativeMaterials.java: exact original color/ID labels, native-confirmation helper and concurrent epoch gate.
- MainActivity.java: user-controlled UI, confirmed GL state sync and pending placement ordering.
- tests/creative_material_contract.py: 173 host assertions plus 20,000 concurrent epoch operations (all six IDs/colors, invalid IDs, setter/getter confirmation, stale/reset/one-shot sync). input_contract.py includes the prior Place pending/consume ordering check; previous input/pacing/diagnostic contracts remain.
- Native agent separately exercises actual JDK -Xcheck:jni + EGL with every validated material, rejected invalid IDs, placement/save/reload/remove, packed/baseline and context recreation. No device GUI, touch layout, real-phone FPS or full Minecraft behavior parity is claimed. APK signer/save format unchanged.
