# opencore · Rust-Powered Android Minecraft Launcher Core

**A high-performance, Apache-2.0 clean-room, Rust-powered Minecraft: Java Edition launcher core for modern Android — build your own launcher in ~50 lines.**

面向现代 Android（`arm64-v8a`、`minSdk 29`、Minecraft `1.20.1+`）的 **Rust 高性能 MC Java 版启动器核心库**：下载、校验、并行解压、清单解析、CAS 运行库管理与启动计划编译全部由纯 Rust 实现，对外提供极薄 Kotlin API 壳（`< 1,500` 行）与可选 `:opencore-compose` 渲染画布组件。

```kotlin
val core = OpenCore.create(context)
core.runtimePacks.configureSources("https://your-mirror.example.com/runtime/manifest.json")
core.installer.install(InstallRequest(mcVersion = "1.20.1", loader = ModLoader.Fabric)).collect { /* progress */ }
val handle = core.launch(LaunchConfig(account = core.auth.offline("Steve"), versionId = "fabric-loader-0.20.1-1.20.1"))
MinecraftSurface(handle) // from optional :opencore-compose
```

## Highlights

- **Rust Core Engine (`rust/opencore-engine`)**: `tokio` + `reqwest`/`rustls` HTTP/2 async multi-source downloads, streaming single-pass SHA-1/SHA-256 verification, HTTP Range resume, atomic `0444` writes, native parallel `.tar.xz`/`.zip`/`.mrpack` extraction with path-traversal/symlink guards, `< 32 MB` peak download heap.
- **Modern Hard Cut**: Targets **Minecraft 1.20.1+** (Java 17/21/25, LWJGL 3.3/3.4, Fabric / Forge 1.20.1+ / NeoForge) and **Android 10+ `arm64-v8a`** only — zero legacy baggage.
- **Tiny AAR (`< 5 MB`, Zero Bundled Runtimes)**: External JREs, Android LWJGL, renderers (MobileGlues / GL4ES / ANGLE / Zink / Turnip), OpenAL, JNA, and `libjsound` are fetched on demand from host-configured manifests into a SHA-256 CAS store.
- **Ultra-Thin Pure Kotlin Shell**: `:opencore` contains zero Android UI (no Activity / Toast / Compose) and zero heavy JVM libraries (no OkHttp / Ktor / Room / KSP / Gson / Apache Commons).
- **Clean-Room Native Runtime Bridge (`native/`)**: In-process HotSpot launch via `JNI_CreateJavaVM` (Android 10+ SELinux compliant), thread-safe `ANativeWindow` + EGL ES3 bridge, input ring buffer, and clean-room `NarratorLinux` → Android `TextToSpeech` shim.
- **Apache-2.0 Clean-Room**: 100% original implementation with zero GPL / AGPL / LGPL source code or dependencies — friendly to both open-source and commercial hosts.

## Roadmap

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for architecture decisions, module boundaries, and local verification gates.

| Phase | Scope | Status |
|---|---|---|
| **R0** | Minimal `:opencore` shell, `rust/` workspace, `cargo-ndk`, purity & Apache-2.0 license gate | Done |
| **R1** | Rust engine: async downloader, parallel extractor, 1.20.1+ Mojang/Fabric/Forge/NeoForge/`.mrpack` resolution, CAS runtime packs, `LaunchPlan` compiler & benchmarks | Done |
| **R2** | JNI FFI orchestration, clean-room native JVM/EGL/input/TTS bridge, `:opencore-compose` `MinecraftSurface`, `:sample` E2E verification (MC 1.20.1 Fabric verified on MobileGlues & GL4ES) | In Progress |
| **R3** | Multi-renderer fallback matrix, Forge/NeoForge in-process Android processor runner, 1.0 API stabilization | Planned |

## Running the Sample App

Configure your runtime pack manifest URL in `local.properties` (gitignored):

```properties
opencore.runtimeManifestUrl=https://your-mirror.example.com/runtime/manifest.json
```

Then build and install:

```bash
(cd rust && cargo ndk -t arm64-v8a -P 29 -o ../opencore/src/main/jniLibs build --release -p opencore-ffi)
./gradlew :sample:assembleDebug
```

## License

[Apache License 2.0](LICENSE)
