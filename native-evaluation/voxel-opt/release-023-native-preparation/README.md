# 0.23 candidate native build preparation (not applied)

This is an independently reviewed source-only integration patch for the
existing single DSO native build. It is not a new APK, Activity, installed
engine, change to the current released 0.22, or claim of compatibility with
Minecraft Java/modpacks. The current APK intentionally still has 74 JNI
methods. Apply the patch only together with a separately reviewed exact
26-method Android binder, exclusive shared mode/Activity lifecycle,
updated manifest and whole package gates.

The exact five base text pins are relative to the repository root. Run
`sha256sum -c native-evaluation/voxel-opt/release-023-native-preparation/base.sha256`
and `git apply --check` before applying in an isolated committed archive.
No prior implementation source, world file, or user data changes.
The exact reviewed already-frozen SWD2 generator and JNI source are
compiled in the same canonical Rust/C toolchain as old sources. The host
test build alone includes six extra host EGL/fault helper exports; Android
has 100 JNI exports, with no test helpers or second DSO.

Actual proof from independently verified local source
`f60630f37a7c7d652f69f408a245c700126563b6`, with only this five-file patch:

- ARM64 API29 A full source and B exact independent Core native closure
  extraction (272 bounded text entries; previous 247 + 25 exact source
  and generator pin files, no binaries or worlds), byte-identical output
  **1,456,488 bytes** SHA256
  `8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1`.
  Four 16 KiB PT_LOAD, nonexecutable stack, same six dynamic dependencies,
  exact old 74 plus new 26 = 100 JNI exports. Host exact 121 = 100 plus
  21 explicitly host-only helpers. File size increases 278,328 bytes
  (23.6%) relative to the signed 0.22 DSO; not a heap/RSS measurement.
- Actual complete production-shaped host test build, same one DSO:
  previous typed inspector, viewer, NMOD, creative palette, slot, signed
  streaming, SWD1 durable, read-only 3D 74,158 + 184, default EGL
  2,709 and same-JVM isolation, finite original phase1/phase2 all passed.
  New SWD2 actual 37,912 checks, 24 exact RGBA+D24 frames (460,800
  pixels), 20 accepted explicit pbuffer submissions, 384,000 exact
  default-color pixels, three edits and four subprocess cuts; independent
  three profiles 4,034 checks and 57,600 exact colors/depth; prior exact
  SWD1/read-only pixel/pose/legacy bytes kept in same JVM.
- Optional code-size experiment: local NDK r27c LLD `--icf=safe` versus
  explicit `--icf=none` with exactly the same canonical Rust archives,
  archive order, recompiled C JNI inputs/flags/remap and export map;
  baseline relink byte-equal above. Both stripped files
  1,456,488 bytes, same SHA256, **zero folded sections reported**.
  Repeated with the included `run-icf-study.sh`, exact same canonical
  result. No benefit and no linker flag changed. Do not use `--icf=all` to force
  address-equality changes. Same-source code duplication is a future
  shared-library refactor, not automatically a runtime allocation cost.

No physical ARM device, Android DEX/Activity runtime, display/GPU FPS,
temperature, power or process memory has been measured by this patch.
The existing signed 0.22 artifacts remain the release until the complete
candidate lifecycle and exact package hold all gates.

### Cross-language link-time optimization probe

The installed pinned Rust 1.97.0 uses LLVM 22.1.6, while NDK r27c uses
Clang/LLD LLVM 18.0.3. An original two-function Android ARM64 baseline
C→Rust static archive link succeeds. Merely enabling Rust
`-Clinker-plugin-lto` makes the same link fail with
`Invalid attribute group entry` and exact producer22.1.6 / reader18.0.3.
The included `run-lto-probe.sh` reproduces the isolated capability check
and distinguishes a successful normal link from a failed plugin link.
This disproves using that particular switch as a drop-in shared-code
optimization on the pinned pair; it is not proof about same-language
LTO, other versions or future shared Rust library refactors. No build
flag or production toolchain changed.
