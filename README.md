# opencore · Rust-Powered Android Minecraft Launcher Core

**A high-performance, Apache-2.0 clean-room, Rust-powered Minecraft: Java Edition launcher core for modern Android — build your own launcher in ~50 lines.**

面向现代 Android（`arm64-v8a`、`minSdk 29`、Minecraft `1.20.1+`）的 **Rust 高性能 MC Java 版启动器核心库**：下载、校验、并行解压、清单解析、CAS 运行库管理与启动计划编译全部由纯 Rust 实现，对外提供极薄 Kotlin API 壳（`< 1,500` 行）与可选 `:opencore-compose` 渲染画布组件。

```kotlin
val core = OpenCore.create(context)
core.runtimePacks.configureSources("https://your-mirror.example.com/runtime/manifest.json")
core.installer.install(InstallRequest(mcVersion = "1.20.1", loader = ModLoader.Fabric)).collect { /* progress */ }
val handle = core.launch(
    LaunchConfig(
        account = core.auth.offline("Steve"),
        versionId = "fabric-loader-0.20.1-1.20.1",
        renderer = Renderer.MobileGlues,
    )
)
MinecraftSurface(handle) // from optional :opencore-compose
```

## Highlights

- **Rust Core Engine (`rust/opencore-engine`)**: `tokio` + `reqwest`/`rustls` HTTP/2 async multi-source downloads, streaming single-pass SHA-1/SHA-256 verification, HTTP Range resume, atomic `0444` writes, native parallel `.tar.xz`/`.zip`/`.mrpack` extraction with path-traversal and intra-root symlink guards, and full `.mrpack` installation (base game + Fabric/Forge/NeoForge loader + pack files/overrides).
- **Modern Hard Cut**: Targets **Minecraft 1.20.1+** (Java 17/21/25, LWJGL 3.3/3.4, Fabric / Forge 1.20.1+ / NeoForge) and **Android 10+** — release artifacts stay **`arm64-v8a`** only, with an opt-in local dev build adding native `x86_64` for faster emulator testing (`-PopencoreDevX64=true`).
- **Tiny AAR (`1.63 MiB`, Target `< 5 MB`)**: External JREs, Android LWJGL, renderers (MobileGlues / GL4ES / ANGLE / Zink / Turnip), OpenAL, JNA, and `libjsound` are downloaded on demand from host-configured manifests into a read-only SHA-256 CAS store. Requested renderers are switched on demand and fall back through the built-in matrix (`MobileGlues -> GL4ES -> ANGLE -> Zink -> Turnip`) when a pack is unavailable. A 24-hour manifest cache plus a blob `(size, mtime)` verification cache keep warm launches off the network and avoid re-hashing tens of megabytes on every launch; `RuntimePacks.prefetchAll` loads the manifest once and downloads unique missing blobs concurrently, and the JNI layer shares one Tokio runtime and HTTP client across calls.
- **Dynamic Mobile Bridge (`:openbridge`)**: A 97 KB host runtime plus a 41 KB pure-Java mod API jar exposes Android capabilities to Minecraft mods; modules are SHA-256 verified, cached read-only and loaded on demand with `DexClassLoader`. First-party dynamic modules stay tiny (`display` 1.9 KB, `sensors` 4.0 KB, `input` 2.0 KB, `audio` 3.8 KB, `camera` 5.3 KB) and were verified end-to-end from a Fabric 1.21.8 mod on an R8-minified host, including runtime `RECORD_AUDIO`/`CAMERA` permission dialogs, live microphone PCM, and Camera2 JPEG capture. Hosts can enable R8 shrinking plus compressed dex/native packaging to cut a Compose launcher release APK from ~27.5 MB to ~3.0 MB (4.66 MB -> 3.10 MB from dex compression alone). All APK-bundled arm64 native libraries are ELF 16 KB-page aligned; external runtime packs still need their 4 KB-aligned binaries rebuilt (see ADR 10).
- **Stable 1.0 API (`docs/API.md`)**: Public `io.opencore.core` / `io.opencore.compose` surface is frozen for 1.x semver; hosts configure runtime-pack mirrors at runtime.
- **Ultra-Thin Pure Kotlin Shell (`1,124` LOC)**: `:opencore` contains zero Android UI (no Activity / Toast / Compose) and zero heavy JVM libraries (no OkHttp / Ktor / Room / KSP / Gson / Apache Commons).
- **Clean-Room Native Runtime Bridge (`native/`)**: In-process HotSpot launch via public JNI Invocation API (`dlopen libjvm.so` → `JNI_CreateJavaVM`, Android 10+ SELinux compliant), isolated `:opencore_processor` process for Forge/NeoForge installer processors (zero `execv()`), Java 17+ JPMS module option forwarding, Bionic dependency preloading, thread-safe `ANativeWindow` + Khronos EGL ES3/GLFW bridge, input ring buffer, and clean-room `NarratorLinux` → Android `TextToSpeech` shim.
- **Apache-2.0 Clean-Room**: 100% original implementation with zero GPL / AGPL / LGPL source code or dependencies — friendly to both open-source and commercial hosts.

## Measured Baselines

| Metric | Gate Target | Current Measured |
|---|---|---|
| `:opencore` Release AAR (`arm64-v8a`) | `< 5 MB` | **`1.63 MiB`** (`1,710,997` bytes) |
| `:opencore` Kotlin shell size | `< 1,500` LOC | **`1,124`** LOC |
| Peak heap during 36 MB concurrent download | `< 32 MB` | **`~7.1 MB`** |
| Cold 64-instance scan | `< 50 ms` | **`~2.9 ms`** |
| Core Rust test suite (`cargo test`) | `< 3 s` | **`83` tests passing in `~0.2 s`** |
| Warm store launch prep (tap -> GameActivity) | faster cold/warm launch | **`~0.25 s` on Houdini emulator (was `~14.2 s`; first cache write `~0.45 s`)** |
| MC 1.21.8 Fabric JVM startup (Houdini emulator, `-Xint`) | faster game startup | **`-XX:-BytecodeVerificationRemote` saves ~3–5 s (`Environment` +59–60 s -> +55–57 s, `OpenAL` +75 s -> +70–72 s)** |
| Live MC 1.20.1 + Fabric 0.20.1 E2E (`arm64-v8a`) | `1080p`, 90s no FATAL | **Verified on MobileGlues & GL4ES (`1920x1080`, `60 FPS`, `>108s` zero FATAL)** |
| Live MC 1.20.1 + Forge 47.4.32 E2E (`arm64-v8a`) | `1080p`, 90s no FATAL | **Verified on MobileGlues (`1920x1080`, in-process `:opencore_processor` zero `execv()`, `>118s` zero FATAL)** |
| Live MC 1.21.1 + NeoForge 21.1.268 E2E (`arm64-v8a`) | `1080p`, 90s no FATAL | **Verified on MobileGlues + JRE 21 + JNA 5.14 (`1920x1080`, 6/6 processors, Narrator load OK, `>2min` zero FATAL)** |
| OpenLauncher arm64 store launch (`Fabric 0.20.1`, MC 1.21.8) | 1080p title, touch OK | **Verified on Houdini emulator (`1920x1080` title screen, options opened by touch, ASM dedupe, `-Xint`, Narrator new ABI OK)** |

## Modules

| Module | Artifact Role |
|---|---|
| `rust/opencore-engine` | Host-testable pure Rust core engine (zero Android SDK dependency) |
| `rust/opencore-ffi` | Thin JNI layer compiled to `libopencore.so` (`arm64-v8a` release, opt-in dev `x86_64`) |
| `native/` | Clean-room C11 runtime bridge (`libopencore_bridge.so`, TTS shim, external LWJGL3 ABI shim) |
| `:opencore` | Pure Kotlin public API (`io.opencore.core`), `Flow`/`suspend` bindings, `FliteTts` |
| `:opencore-compose` | Optional `MinecraftSurface` composable & edge-to-edge cutout fullscreen helper |
| `:opencore-controls` | Optional on-screen touch controls + IME bar library (`io.opencore.controls.GameControlsOverlay`) |
| `:openbridge` | Optional dynamic Android capability runtime (`io.opencore.openbridge`, `libopenbridge.so`, agent jar asset) |
| `:openbridge-api` | Pure-Java mod API jar (`io.opencore:openbridge-api`) injected into the game JVM as a Java agent |
| `:openbridge-display` | Source of the dynamically downloaded `display` dex module |
| `:openbridge-sensors` | Source of the dynamically downloaded `sensors` dex module |
| `:openbridge-input` | Source of the dynamically downloaded `input` + haptics dex module |
| `:openbridge-audio` | Source of the dynamically downloaded `audio` microphone dex module |
| `:openbridge-camera` | Source of the dynamically downloaded `camera` JPEG capture dex module |
| `:sample` | Minimal end-to-end sample launcher app |

## Roadmap

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for architecture decisions, module boundaries, and local verification gates.

| Phase | Scope | Status |
|---|---|---|
| **R0** | Minimal `:opencore` shell, `rust/` workspace, `cargo-ndk`, purity & Apache-2.0 license gate | Done |
| **R1** | Rust engine: async downloader, parallel extractor, 1.20.1+ Mojang/Fabric/Forge/NeoForge/`.mrpack` resolution, CAS runtime packs, `LaunchPlan` compiler & benchmarks | Done |
| **R2** | JNI FFI orchestration, clean-room `JNI_CreateJavaVM` / EGL ES3 / input / TTS bridge, isolated `:opencore_processor` Forge/NeoForge processor runner (zero `execv()`), `:opencore-compose` `MinecraftSurface`, live MC 1.20.1 Fabric (MobileGlues & GL4ES) & Forge 47.4.32 E2E verified (`1080p`, `>90s` zero FATAL) | Done |
| **R3** | Multi-renderer fallback matrix, touch/keyboard polish, MC 1.21.1 + NeoForge 21.1.268 E2E and 1.0 API lock done; remaining: standard runtime manifest publication and downstream launcher integration | In Progress |
| **Future** | Custom renderer manifest metadata + self-developed renderer library exploration; MC-specific Java optimization mod/agent; 26.3+ LWJGL 3.4.3/SDL3 runtime; Maven Central publication (`cn.songxukeji`) | Deferred |

## Running the Sample App

Configure your runtime pack manifest URL in `local.properties` (gitignored):

```properties
opencore.runtimeManifestUrl=https://your-mirror.example.com/runtime/manifest.json
```

Then cross-compile Rust and build `:sample`:

```bash
(cd rust && cargo ndk -t arm64-v8a -P 29 -o ../opencore/src/main/jniLibs build --release -p opencore-ffi)
./gradlew :sample:assembleDebug
```

For local x86_64 emulator development (release publication stays arm64-only by
default; do not publish this dev AAR):

```bash
rustup target add x86_64-linux-android
(cd rust && cargo ndk -t arm64-v8a -t x86_64 -P 29 -o ../opencore/src/main/jniLibs build --release -p opencore-ffi)
./gradlew -PopencoreDevX64=true :opencore:assembleRelease :opencore:publishReleasePublicationToMavenLocal
```

You can also pass a manifest URL and renderer at launch via `adb`:

```bash
adb shell am start -n io.opencore.sample/.MainActivity \
  --es auto e2e \
  --es loader forge \
  --es renderer mobileglues \
  --es manifestUrl https://your-mirror.example.com/runtime/manifest.json
```

## License

[Apache License 2.0](LICENSE)
