<div align="center">

[简体中文](README.md) ｜ **English**

# opencore

**Apache-2.0 clean-room Minecraft: Java Edition launcher core for Android**

Rust engine · thin JNI bridge · pure Kotlin API · Compose-ready

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Android](https://img.shields.io/badge/Android-10%2B%20%28API%2029%29-3ddc84?logo=android&logoColor=white)](#compatibility)
[![ABI](https://img.shields.io/badge/ABI-arm64--v8a%20release-orange)](#compatibility)
[![AAR](https://img.shields.io/badge/AAR-1.71%20MiB-success)](#performance--size)
[![Tests](https://img.shields.io/badge/tests-90%20passing-brightgreen)](#build--test)

</div>

opencore is a reusable launcher **core**, not a launcher UI. It handles everything heavy — downloads, verification, extraction, manifest resolution, runtime-pack management and launch-plan compilation — in a pure Rust workspace, then exposes a small `io.opencore.core` API to Android hosts. Build a complete Minecraft: Java Edition launcher on top of it with your own UI.

```kotlin
val core = OpenCore.create(context)
core.runtimePacks.configureSources("https://your-mirror.example.com/runtime/manifest.json")

core.installer.install(InstallRequest(mcVersion = "1.20.1", loader = ModLoader.Fabric))
    .collect { /* progress */ }

val handle = core.launch(
    LaunchConfig(
        account = core.auth.offline("Steve"),
        versionId = "fabric-loader-0.20.1-1.20.1",
        renderer = Renderer.MobileGlues,
    )
)
MinecraftSurface(handle) // from optional :opencore-compose
```

---

## Features

| Area | What you get |
|---|---|
| **Rust engine** | Async multi-source downloads (`tokio` + `reqwest`/`rustls`, HTTP/2, Range resume), streaming SHA-1/SHA-256/SHA-512 verification, atomic `0444` writes, parallel `.tar.xz`/`.zip`/`.mrpack` extraction with path-traversal and symlink guards. |
| **Minecraft + loaders** | Vanilla, Fabric, Forge 1.20.1+ and NeoForge installers; Modrinth `.mrpack` install with base game + loader resolution, Modrinth CDN allowlist, size/SHA checks and valid-file skip on reinstall. |
| **Runtime packs** | No JREs, renderers or LWJGL binaries in the AAR. JRE 17/21/25, LWJGL 3.3/3.4/3.4.3 + `lwjgl-sdl`, renderers, OpenAL, SDL3, JNA and `libjsound` are downloaded on demand into a read-only SHA-256 CAS store with a 24-hour manifest cache and blob verification cache. |
| **Renderers** | MobileGlues, Krypton GL4ES (NG-GL4ES 0.4.5), ANGLE, Zink and Turnip with automatic fallback (`MobileGlues → GL4ES → ANGLE → Zink → Turnip`). |
| **Custom renderers** | `Renderer.Custom(id, metadata)` and runtime-manifest metadata declare the OpenGL library name, environment flags, supported ABIs, Android API range and LWJGL version range; incompatible packs are skipped before launch. |
| **JVM optimizer** | Optional bundled `:opencore-optimizer` Java agent (`LaunchConfig.optimizer`) applies safe startup/render/thread-pool defaults — LWJGL checks off, headless AWT, CPU-aware `ForkJoinPool` parallelism — without overriding host `-D` properties. |
| **Native runtime bridge** | Clean-room C11: in-process HotSpot launch via the public JNI Invocation API (`dlopen libjvm.so → JNI_CreateJavaVM`), isolated Forge/NeoForge processor process, EGL ES3 surface bridge, standard GLFW 3.4 C API on Android (`libopencore_glfw.so`), clean-room SDL3 compatibility layer for Minecraft 26.3+ (`libopencore_sdl.so`), input ring buffer and `NarratorLinux` → Android `TextToSpeech` shim. |
| **Optional modules** | `:opencore-compose` (`MinecraftSurface`), `:opencore-controls` (touch controls + IME bar), `:opencore-optimizer` (Java agent), `:openbridge` + dynamic dex modules (display, sensors, input/haptics, microphone, Camera2). |
| **Clean licensing** | Apache-2.0 core with zero GPL/AGPL/LGPL source or crates. External runtime binaries are downloaded separately and keep their own licenses. |

---

## Compatibility

| Component | Supported |
|---|---|
| **Minecraft** | 1.20.1+ · verified on 1.20.1–1.21.8, 26.1/26.2 and 26.4.1 (26.4.1 on x86_64 emulator); real ARM64 device verification pending |
| **Java** | JRE 17 / 21 / 25, selected from version metadata or Minecraft version |
| **LWJGL** | 3.3.3 · 3.4.1 · 3.4.3 + `lwjgl-sdl` (Minecraft 26.3+) |
| **Loaders** | Vanilla · Fabric · Forge 1.20.1+ · NeoForge · Modrinth `.mrpack` |
| **Android** | Android 10+ (`minSdk 29`) |
| **ABI** | `arm64-v8a` release; `x86_64` opt-in for local emulator dev (`-PopencoreDevX64=true`) |
| **Architecture** | `arm64-v8a` release AAR ships 16 KB-page-aligned ELF libraries |

---

## Architecture

```text
:opencore (Kotlin API shell, 1,314 LOC)
  ├── opencore-ffi (JNI) ───────────────► libopencore.so        (Rust)
  ├── native C11 bridge ────────────────► libopencore_bridge.so
  │                                        libopencore_glfw.so
  │                                        libopencore_sdl.so (26.3+)
  │                                        libflite*.so (TTS aliases)
  └── bundled assets ───────────────────► opencore-optimizer.jar

rust/  (18-crate workspace)
  download · extract · mojang · loaders · mrpack · instance · launch · java
  overlay · runtime · runtime-packs · processors · install · launch-prepare
  orchestrator-types · orchestrator · engine (façade) · ffi (JNI boundary)

Optional Android modules
  :opencore-compose · :opencore-controls · :opencore-optimizer
  :openbridge · :openbridge-api · :openbridge-{display,sensors,input,audio,camera}
```

| Directory | Role |
|---|---|
| `rust/` | Host-testable pure Rust workspace; `opencore-engine` re-exports the stable engine API |
| `native/` | Clean-room C11 JNI, JVM launcher, EGL/GLFW, 26.3+ SDL3 compatibility layer, input and TTS bridge |
| `opencore/` | `:opencore` Kotlin API shell |
| `opencore-compose/` | Optional `MinecraftSurface` composable and cutout fullscreen helper |
| `opencore-controls/` | Optional on-screen touch controls and IME bar |
| `opencore-optimizer/` | Pure-Java game-JVM optimization agent |
| `openbridge*/` | Optional dynamic Android capability bridge and mod API |
| `sample/` | Minimal end-to-end sample launcher |

Detailed module map, ADRs, dependency graph and future roadmap: **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)** · Public API reference: **[docs/API.md](docs/API.md)**.

---

## Performance & Size

| Metric | Value |
|---|---|
| `:opencore` release AAR (`arm64-v8a`) | **1.75 MiB** (`1,830,879` bytes) |
| `:opencore` Kotlin shell | **1,314** lines (budget `< 1,500`) |
| Rust core tests | **90** passing in `~0.2 s` |
| Peak heap, 36 MB concurrent download | **~7.1 MB** (budget `< 32 MB`) |
| Cold 64-instance scan | **~2.9 ms** (budget `< 50 ms`) |
| Warm launch prep (Houdini emulator) | **~0.25 s** (down from `~14.2 s`) |
| Clean sample APK (`arm64-v8a`, R8) | **3.12 MB** unsigned; 8/8 bundled ELF 16 KB aligned |

---

## Verification Snapshot

| Scenario | Result |
|---|---|
| MC 1.20.1 Fabric + Sodium Plus / Forge 47.4.32 | Title screen + rendering on MobileGlues and Krypton GL4ES |
| MC 1.21.8 Fabric 0.20.1 / 1.21.1 NeoForge 21.1.268 | Title screen + sound engine on MobileGlues / Krypton |
| MC 1.20.2 / 1.20.4 / 26.1 / 26.2 vanilla | Title screen on JRE 17/25 + LWJGL 3.3.3/3.4.1 |
| `.mrpack` + runtime pack download | Full install and launch from a clean runtime directory |
| `:openbridge` Fabric mod integration | Display, sensors, input/haptics, microphone PCM and Camera2 JPEG capture |
| MC 26.4.1 (`lwjgl-sdl` + LWJGL 3.4.3) | Reached title screen on x86_64 emulator via clean-room `libopencore_sdl.so` (`Sound engine started`, `swap#60`); real device pending |
| Opt-in EGL frame pacing stats | With `OPENCORE_EGL_STATS=1`, logs 300-frame avg/p95/min/max/FPS; x86_64 emulator steady 60 fps cap on 1.20.1 Fabric + GL4ES and 26.1 + MobileGlues |
| Render scale `renderScale` | 0.75x -> 810x1440 buffer on a 1080x1920 surface, viewport 810x1440, 60 fps; 0.5x 540x960 and default 1.0x 1080x1920 render normally; clean shell landscape 0.75x -> 1440x810 |
| Real ARM64 16 KB-page device | Pending |

The arm64 runtime manifests are statically audit-clean for 16 KB alignment; no physical 16 KB-page device matrix has been run yet.

---

## Build & Test

**Prerequisites:** Rust 1.97+ with `aarch64-linux-android` target, Android NDK 27 (`27.0.12077973`), CMake `3.22.1`, JDK 17/21, Android SDK 37.

```bash
# Rust checks and tests (host-native)
cd rust
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Cross-compile libopencore.so for arm64-v8a (API 29+)
cargo ndk -t arm64-v8a -P 29 -o ../opencore/src/main/jniLibs build --release -p opencore-ffi
```

```bash
# Purity gate (Kotlin budget, ABI/sdk checks, license audit, fmt/clippy/test)
bash scripts/gate_core_purity.sh

# Build the sample app and release AAR
./gradlew :sample:assembleDebug :opencore:assembleRelease
```

Local `x86_64` emulator builds (release stays `arm64-v8a` only):

```bash
rustup target add x86_64-linux-android
(cd rust && cargo ndk -t arm64-v8a -t x86_64 -P 29 -o ../opencore/src/main/jniLibs build --release -p opencore-ffi)
./gradlew -PopencoreDevX64=true :sample:assembleDebug :opencore:assembleRelease
```

### Running the sample

Configure a runtime mirror in `local.properties` (gitignored):

```properties
opencore.runtimeManifestUrl=https://your-mirror.example.com/runtime/manifest.json
```

The sample can also be driven over `adb`:

```bash
adb shell am start -n io.opencore.sample/.MainActivity \
  --es auto e2e \
  --es loader forge \
  --es renderer mobileglues \
  --es manifestUrl https://your-mirror.example.com/runtime/manifest.json
```

---

## Runtime Pack Licenses

The AAR itself bundles no JRE, LWJGL, renderer or native-game binaries. Optional runtime packs downloaded by hosts retain their own licenses, including MobileGlues (LGPL-2.1), GL4ES/NG-GL4ES (MIT), ANGLE (BSD-3-Clause), Mesa/Zink/Turnip (MIT), SDL3 (zlib), OpenAL and JNA (LGPL), and OpenJDK (GPLv2 with Classpath Exception). The LWJGL 3.4.3 runtime bundle also ships official LWJGL jars (BSD-3-Clause), SPIRV-Cross (Apache-2.0) and libffi (MIT).

## License

[Apache License 2.0](LICENSE)

## Acknowledgements

Thanks to Cloudflare, Inc. for the credits we received through [Cloudflare for Startups](https://www.cloudflare.com/startups/). We use Cloudflare to protect our web tools.

<a href="https://www.cloudflare.com/startups/"><img src="./docs/assets/cloudflare-web-badge.png" width="160" alt="Our web tools are protected by Cloudflare"></a>
