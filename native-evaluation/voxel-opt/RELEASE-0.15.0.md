# 0.15.0 native preview / finite demo

Source: [exact commit 03fc0dac](https://github.com/wenjinglabs/opencore/commit/03fc0dacca7bf66405596bdd9d00c655d27abcb0), tree bb90eff7774d7ded6727b031ad3d925f9d9ad3ae. Candidate branch only; no main merge.

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| OpenCoreVoxelPreview-0.15.0-arm64.apk | 819815 | da7be8967e7af06e8a9e7cea15380ef66055aaaf350dcea488c44b8f4bea76c4 |
| OpenCoreNativeCore-0.15.0-arm64.zip | 939582 | 7f6dde520fa671aa82652ccb614f85dc34141b9556201a1c84935969f920cdb5 |
| Shipped JNI preview .so | 678704 | b92b4a9a3d676518b184d4003abace4a5da89976885f6bc6e18e1d71cb2958ae |

Android arm64-v8a, minimum API 29, version code 15, same test signing
certificate as 0.14; v3 signature, 16 KiB ZIP / ELF four LOAD segments,
29 JNI functions, zero permissions and only LauncherActivity exported.
No automatic network upload. Exact APK/native independently audited.
Core contains 168 exact source files, original demo pack only, reused
typed-control ABI plus native preview (one project, not two game engines).
Two separate extracted-source canonical builds matched **the shipped
native .so byte for byte**. APK signing / full APK reproducibility and
physical phone execution were not tested.

## New finite original demo

- Independent explicit logical slot 4 (internal guarded pair slot 1).
  Original creative slot 0 and typed slots 1–3 are unchanged: no
  automatic conversion, reset or migration.
- Starter stock four slate, fixed recipe two slate → one amber. Select
  slate or amber, placement consumes one stock; removing a block does
  not yield an item. Weighted remaining inventory plus placed custom
  blocks cannot exceed four. This is an intentionally limited original
  crafting demonstration, not survival gameplay or Minecraft mod support.
- Exact pair persistence, old/new CAS, checked previous information,
  explicit confirmation for dirty reload; no implicit fallback. Same
  in-process active slot vs another process lock distinguished.
- Sustained diagnostics schema 2 records exact finite_nwp1 /
  finite_baseline scope; versioned triage accepts previous verified schema
  only for original versions. No mixing finite vs typed/default reports.

## Tests and limits

36 existing native host tests, all existing Java/JNI/EGL routes, exact
two-JVM finite gameplay and reopen tests, independent 82 native checks,
14,207 UI inventory and stale-generation assertions plus 39 actual
finite route assertions, 29,081 slot and 7,137 typed slot assertions,
2,632,967 sustained histogram assertions and 7,026 gate assertions
(1,000 races) plus 30 actual routes. Offline triage 20 test groups pass.
Native finite controller movement-only replay 30,000 steps exact across
creative and finite path: median idle +2.1%, contact −3.1% (noisy), mixed
+6.2% (about +57 ns/step). Finite mode currently uses reference meshing.
These are scoped host/ARM64 build results, not sustained phone FPS,
power, memory RSS, actual Java modpack compatibility, or complete Minecraft.

No proprietary game binary, music, texture, world, user data or signing
key included. The preview hosts original small worlds and diagnostic
inspection only. All performance claims must preserve equal behavior
and quality and state the actual measurement scope.
