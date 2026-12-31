# Original multi-height preview: release source gate

This is a local source-integrity gate, not a physical phone test or a
replacement for signed APK/Core audit. It reconstructs the previously
independently approved Java Info132 and typed route sources, the exact combined
22-JNI binder (only the host-fixture explanatory comment changes), and
compares exact copied owner, glue and manual Activity/session/handoff
sources. The gate pins the **entire** 74-export map (old 52 + new 22),
not merely a count, and rejects duplicate, renamed or wildcard exports.
The shared process-wide streaming entry gate must match the exact approved
SCENE3D addition. It also checks the fixed version, nonexported new internal
Activity, single launcher, no added Android component/permissions, and
the explicit WorldSlotGate launcher reservation preceding both new-open
and parked-resume calls. These are structural wiring checks; the actual
route, gate and EGL owner host tests remain necessary.

```sh
python -B check.py /path/to/staged/native-evaluation/voxel-opt --phase release
SCENE3D_STAGE=/path/to/staged/native-evaluation/voxel-opt \
  SCENE3D_PHASE=release python -B -m unittest -v test_gate
```

For the private 0.20-manifest pre-entry staging point (ten exact bridge
copies/no Activity) only, run with `--phase pre-entry` and
`SCENE3D_PHASE=pre-entry`. The 0.21 release phase additionally checks the
three exact manual classes and exact shared gate. Both phases were exercised
against disposable source snapshots. The pre-entry nine source/map/manifest
mutations and final thirteen mutations were all rejected; no APK was
installed by these tests. The mutation test modifies only a temporary copy.

Separate actual host tests exercise EGL/SWD1/3D routes, native receipts,
manual session controls and stale lifecycle handling; Android SDK
compilation only establishes source/ABI linkage. Device EGL configuration,
real Surface transaction timing, hung-driver/ANR risk, physical presentation,
FPS, power and real-world mod compatibility are not asserted by this gate.

## 0.22 opt-in interactive release gate

The separately approved interactive coordinator and Android ticker/touch
adapter are reconstructed from their exact pinned source generators.
The gate compares all 16 exact bridge/entry/interactive source copies:
old 10 bridge copies, the three manual entry classes including the two
generated interactive-patched classes (Activity and Session), plus the
three new coordinator/ticker/touch classes. It additionally pins the
unchanged exact 0.21 Launcher handoff source, full 74 JNI export map and
shared exclusive entry gate. No new Android permission, export, Activity
or native library is expected.

```sh
python -B check.py /path/to/interactive/private-stage/voxel-opt --phase interactive-stage
SCENE3D_STAGE=/path/to/interactive/private-stage/voxel-opt \
  SCENE3D_PHASE=interactive-stage python -B -m unittest -v test_gate
python -B check.py /path/to/final-022/voxel-opt --phase interactive-release
SCENE3D_STAGE=/path/to/final-022/voxel-opt \
  SCENE3D_PHASE=interactive-release python -B -m unittest -v test_gate
```

The first phase deliberately requires the previous v21 manifest during
private interactive-only preparation; the second requires v22. Both
retain the same seven Activity policies. Actual private candidate source
snapshots passed exact comparison and 17 hostile map/source/manifest/
launcher mutations. This verifies source identity, not the Android
device's actual Handler, touch screen, display, energy or sustained FPS.
