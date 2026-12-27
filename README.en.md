<div align="center">

[简体中文](README.md) ｜ **English**

# opencore

**Apache-2.0 clean-room Minecraft: Java Edition launcher core for Android**

Rust engine · thin JNI bridge · pure Kotlin API · Compose-ready

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Android](https://img.shields.io/badge/Android-10%2B%20%28API%2029%29-3ddc84?logo=android&logoColor=white)](#compatibility)
[![ABI](https://img.shields.io/badge/ABI-arm64--v8a%20release-orange)](#compatibility)
[![AAR](https://img.shields.io/badge/AAR%20%28x86__64%29-2.30%20MiB-success)](#performance--size)
[![Tests](https://img.shields.io/badge/tests-177%20passing-brightgreen)](#build--test)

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
// Optional. Ask Android for the highest rate at the current resolution.
// MinecraftSurface(handle, preferHighRefreshRate = true)
```

Launch checks Java, game files and mods. Core can restore verified base files and warns about mod conflicts while preserving mods, settings and saves. Hosts can use [GameHealth](docs/API.md#game-health) for a read-only check or to diagnose a previous game-process failure from local logs.

---

## Android launcher benchmarks

### One pack, three launchers

On a 2 GB x86_64 emulator, OpenLauncher with OpenCore joined the same save **11.82 s sooner** than FCL in this run. During the camera pan, the display presented **206.8 vs 173.8 FPS**. Median total app memory was **216.5 MiB lower**. Both recorded an 8.33 ms P95 frame time.

![OpenLauncher and FCL reached the world. Android stopped Zalith for low memory before it entered.](docs/benchmarks/modpack.en.svg)

Android stopped Zalith during startup and FCL after the world was saved and the title screen returned. Each app ran once. The OpenLauncher result comes from an earlier run. Host load, renderer builds and display layers differed. [Run details](docs/benchmarks/README.md#launcher-game) · [Measurements](docs/benchmarks/game-launchers-x64.json)

### APK size and first open

OpenCore lets a host app download Java and graphics runtimes when a game needs them. **OpenLauncher**, the host tested here, ships a **14.04 MiB** x86_64 debug APK. Its initial download was **91.5% smaller** than [FCL 1.3.5.4](https://github.com/FCL-Team/FoldCraftLauncher/releases/tag/1.3.5.4) and **92.2% smaller** than [Zalith Launcher 2.9.3](https://github.com/ZalithLauncher/ZalithLauncher2/releases/tag/2.9.3). Both release APKs include Java 8, 17, 21 and 25. A player who only needs Java 21 can skip the other three runtimes. First play still requires runtime downloads.

![Three x86_64 APKs compared by download size, time to first frame and first-screen PSS](docs/benchmarks/first-open.en.svg)

Zalith reached its first frame fastest and used the least memory on its welcome screen. The apps display different screens. These timing and memory measurements cover the launcher only. See also [the two OpenLauncher builds](#pack-benchmark).

[Results and method](docs/benchmarks/README.md#first-open) · [Raw measurements](docs/benchmarks/android-x64.json)

---

## Features

| Area | What you get |
|---|---|
| **Rust engine** | Async multi-source downloads (`tokio` + `reqwest`/`rustls`, HTTP/2, Range resume, throughput-aware batch concurrency, adaptive 1–4 ranges per file from 8 MiB), streaming SHA-1/SHA-256/SHA-512 verification, atomic `0444` writes, parallel `.tar.xz`/`.zip`/`.mrpack` extraction with path-traversal and symlink guards. |
| **Minecraft + loaders** | Vanilla, Fabric, Forge 1.20.1+ and NeoForge installers; Modrinth `.mrpack` install with base game + loader resolution, Modrinth CDN allowlist, size/SHA checks and valid-file skip on reinstall. |
| **Mod settings** | [`ModConfigs`](docs/API.md#mod-settings-and-publisher-presets) edits JSON, common JSON5, TOML and simple properties files. Export selected settings and preview or merge versioned store presets while preserving player changes by default. |
| **Providers and keys** | [Host policy](docs/API.md#trusted-text-fields-and-provider-profiles) limits text and approves complete provider, model and HTTPS endpoint combinations. `ModProvider` isolates credentials by player, instance and profile. Presets omit credentials. |
| **Runtime packs** | No JREs, renderers or LWJGL binaries in the AAR. JRE 17/21/25, LWJGL 3.3/3.4/3.4.3 + `lwjgl-sdl`, renderers, OpenAL, SDL3, JNA and `libjsound` are downloaded on demand into a read-only SHA-256 CAS store with a 24-hour manifest cache and blob verification cache. |
| **Renderers** | MobileGlues, Krypton GL4ES (NG-GL4ES 0.4.5), ANGLE, Zink and Turnip with automatic fallback (`MobileGlues → GL4ES → ANGLE → Zink → Turnip`). |
| **Custom renderers** | `Renderer.Custom(id, metadata)` and runtime-manifest metadata declare the OpenGL library name, environment flags, supported ABIs, Android API range and LWJGL version range; incompatible packs are skipped before launch. |
| **JVM optimizer** | Optional bundled `:opencore-optimizer` Java agent (`LaunchConfig.optimizer`) applies safe startup/render/thread-pool defaults — LWJGL checks off, headless AWT, CPU-aware `ForkJoinPool` parallelism — without overriding host `-D` properties. |
| **Startup profiling** | The optional [startup profiler](docs/API.md#startup-profiler) times Fabric entry points and Mixin calls alongside sampled client stacks. [See the x86_64 results](docs/benchmarks/startup-profile-x64.json). |
| **Native runtime bridge** | Clean-room C11: in-process HotSpot launch via the public JNI Invocation API (`dlopen libjvm.so → JNI_CreateJavaVM`), isolated Forge/NeoForge processor process, EGL ES3 surface bridge, standard GLFW 3.4 C API on Android (`libopencore_glfw.so`), clean-room SDL3 compatibility layer for Minecraft 26.3+ (`libopencore_sdl.so`), input ring buffer and `NarratorLinux` → Android `TextToSpeech` shim. |
| **Adaptive rendering** | [`GameControl`](docs/API.md#game-feedback-and-adaptive-rendering) reports frame times, heap use and mode acknowledgements. The adapter adjusts background rebuilds, distant transparency sorting, ambient effects and shadows. First target is Minecraft 1.21.8 on Fabric Loader 0.16.14 and x86_64. |
| **Optional modules** | `:opencore-compose` (`MinecraftSurface`), `:opencore-controls` (touch controls + IME bar), `:opencore-optimizer` (Java agent), `:openbridge` + dynamic dex modules (display, sensors, input/haptics, microphone, Camera2). |
| **Dependency review** | Apache-2.0 core. The build checks locked Cargo license expressions and packages reviewed notices. Hosts select runtime packs separately. |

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
:opencore (Kotlin API shell, 1,497 LOC)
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
  :openbridge · :openbridge-api · :openbridge-game · :openbridge-{display,sensors,input,audio,camera}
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
| `:opencore` single-ABI test AAR (`x86_64`) | **2.30 MiB** (`2,409,519` bytes) |
| `:opencore` Kotlin shell | **1,497** lines (budget `< 1,500`) |
| Rust core tests | **177** passing, 2 opt-in benchmarks |
| Peak heap, 36 MB concurrent download | **~7.1 MB** (budget `< 32 MB`) |
| Cold 64-instance scan | **~2.9 ms** (budget `< 50 ms`) |
| Warm launch prep (Houdini emulator) | **~0.25 s** (down from `~14.2 s`) |
| Sample APK (`arm64-v8a`, R8 disabled by default) | **28.23 MB** unsigned, 11/11 bundled ELF 16 KB aligned |

---

<a id="pack-benchmark"></a>

### A 152-mod pack in OpenLauncher

![Only OpenLauncher builds, camera pan 110.0 to 206.8 FPS and game PSS 1023.5 to 1000.9 MiB](docs/benchmarks/game.en.svg)

In [The Vanilla Experience 7.28](https://modrinth.com/modpack/the-vanilla-experience/version/s0dIxtYD), the updated build selected Krypton GL4ES and adjusted the JVM heap policy. P95 frame time during camera movement fell from **16.67 to 8.33 ms**. Combined peak PSS barely changed (1,133.6 to 1,131.7 MiB). Each build ran once on the same x86_64 emulator. [Test conditions and limitations](docs/benchmarks/README.md#in-game)

---

## Verification Snapshot

| Scenario | Result |
|---|---|
| MC 1.20.1 Fabric + Sodium Plus / Forge 47.4.32 | Title screen + rendering on MobileGlues and Krypton GL4ES |
| MC 1.21.8 Fabric 0.20.1 / 1.21.1 NeoForge 21.1.268 | Title screen + sound engine on MobileGlues / Krypton |
| MC 1.20.2 / 1.20.4 / 26.1 / 26.2 vanilla | Title screen on JRE 17/25 + LWJGL 3.3.3/3.4.1 |
| `.mrpack` + runtime pack download | Full install and launch from a clean runtime directory |
| [Adaptive rendering (152 mods, x86_64)](docs/benchmarks/README.md#adaptive-x64) | One run per build. Join took 37.21 → 35.93 s. Pan 1% low went from 90.00 to 93.41 FPS, mean from 219.59 to 217.89 FPS, and median combined PSS rose 21.1 MiB. The last pan used reduced effects. |
| Mod settings (x86_64, snapshot from a 152-mod pack) | Changed 473 values across 102 files. A second instance matched the edited files byte for byte. Replaying made zero changes. Restoring the original values passed. |
| Forge 1.20.1 mod settings (Android 16 x86_64, offline) | Three sanitized configs from Verity JE 6.0.0 and MVBA 1.0.0. All 13 preset values changed, replayed and restored. Android Keystore isolation passed. No game launch or AI request. |
| `:openbridge` Fabric mod integration | Display, sensors, input/haptics, microphone PCM and Camera2 JPEG capture |
| MC 26.4.1 (`lwjgl-sdl` + LWJGL 3.4.3) | Reached title screen on x86_64 emulator via clean-room `libopencore_sdl.so` (`Sound engine started`, `swap#60`); real device pending |
| Opt-in EGL frame pacing stats | Set `OPENCORE_EGL_STATS=1` for 300-frame avg/p95/min/max/FPS. [Sample SurfaceFlinger](docs/ARCHITECTURE.md#x86_64-performance-checks) to check actual presentation on high refresh rate displays. |
| Render scale `renderScale` | 0.75x -> 810x1440 buffer on a 1080x1920 surface, viewport 810x1440, 60 fps; 0.5x 540x960 and default 1.0x 1080x1920 render normally; clean shell landscape 0.75x -> 1440x810 |
| Real ARM64 16 KB-page device | Pending |

The arm64 runtime manifests are statically audit-clean for 16 KB alignment; no physical 16 KB-page device matrix has been run yet.

---

## Plugin development

Import the [tested action and script example](opencore-plugins/src/test/resources/instance-check.json) directly into a compatible launcher. Read the [host integration guide](docs/PLUGINS.md) or the [Songxu tool list and engine requirements in Chinese](docs/PLUGIN_DEVELOPMENT.zh-CN.md).

For Android hosts, `python3 scripts/publish_android.py` builds and checks seven local Maven modules including [opencore-plugins](opencore-plugins) and [opencore-agent](opencore-agent). The plugin API runs actions registered by the host. Game engines and native code require separate host integration.

## Build & Test

The optional [Agent module](docs/AGENT.md) supports custom tools, scoped approvals, auditing, JSON Schema, MCP tools, simulated instances and offline replay.

Run `python -B scripts/headless.py` for offline Rust, JVM and Python checks without a device.
See [headless checks and JSON output](docs/HEADLESS.md) for local JAR verification and the opt-in x64 game smoke test.

**Prerequisites:** Python 3.11+, `cargo-ndk`, Rust 1.97+ with `aarch64-linux-android` target, Android NDK 27 (`27.0.12077973`), CMake `3.22.1`, JDK 17/21, Android SDK 37.

```bash
# Rust checks and tests (host-native)
cd rust
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

cd ..
# Gradle cross-compiles Rust into the build directory via cargo-ndk.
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
./gradlew -PopencoreDevX64Only=true :sample:assembleDebug :opencore:assembleRelease
```

For local dual-ABI builds, use `-PopencoreDevX64=true`. See the [transfer and native checks](docs/ARCHITECTURE.md#x86_64-performance-checks).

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

The AAR contains the Android bridge, the Rust engine and the optimizer agent. Hosts obtain game runtimes separately. Release builds and `:opencore:check` run `python scripts/audit_licenses.py` in the Git checkout to check the lockfile metadata and `assets/opencore/THIRD_PARTY_NOTICES.txt`. After reviewing a dependency change, regenerate the asset with `python scripts/audit_licenses.py --write`. The source marker check cannot establish the provenance of every line.

A runtime can include OpenJDK (GPLv2 with the Classpath Exception where designated), MobileGlues (LGPL-2.1), OpenAL Soft (LGPL), JNA (Apache-2.0 or LGPL), LWJGL (BSD-3-Clause) and other native libraries. An Android pack may modify the desktop Java bindings. Check the actual build, license files, source availability and replacement mechanism before distributing it. The host controls its mirrors and local catalog.

## License

[Apache License 2.0](LICENSE)

## Acknowledgements

Thanks to Cloudflare, Inc. for the credits we received through [Cloudflare for Startups](https://www.cloudflare.com/startups/). We use Cloudflare to protect our web tools.

<a href="https://www.cloudflare.com/startups/"><img src="./docs/assets/cloudflare-web-badge.png" width="160" alt="Our web tools are protected by Cloudflare"></a>
