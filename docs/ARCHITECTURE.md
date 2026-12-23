# opencore Architecture

`opencore` is an **Apache-2.0 clean-room, Rust-first Minecraft: Java Edition launcher core library** for modern Android (`arm64-v8a`, Android 10+ / API 29+, Minecraft 1.20.1+).

Downstream launchers bring their own UI and runtime pack mirrors, adding `:opencore` (and optionally `:opencore-compose`) to build a complete launcher in ~50 lines of Kotlin.

---

## Layer Boundaries

All heavy I/O, networking, hashing, archive extraction, manifest parsing, CAS storage, instance indexing, and launch-plan compilation live in pure Rust (`rust/opencore-engine`). Kotlin and C remain strictly minimal Android/JNI glue.

| Layer | Location | Responsibilities | Explicitly Forbidden |
|---|---|---|---|
| **Core Engine** | `rust/opencore-engine` | Multi-source async downloader (`tokio` + `reqwest`/`rustls` + HTTP/2 + Range resume + streaming SHA-1/SHA-256 + atomic `0444`), native parallel `.tar.xz`/`.zip`/`.mrpack` extraction with path-traversal/symlink guards, Mojang 1.20.1+ / Fabric / Forge 1.20.1+ / NeoForge / `.mrpack` resolution, CAS runtime pack manager, pure deterministic `LaunchPlan` compiler | Android SDK dependencies (must compile and pass `cargo test` natively on desktop hosts) |
| **FFI Layer** | `rust/opencore-ffi` | Thin JNI boundary exporting `libopencore.so` (`arm64-v8a`) | Business logic duplication |
| **Native Runtime Bridge** | `native/` | Clean-room C11 glue compiled via CMake: in-process JVM launch via public JNI Invocation API (`dlopen libjvm.so` → `JNI_CreateJavaVM`), thread-safe `ANativeWindow` + Khronos EGL 1.4/1.5 context/surface bridge, input ring buffer, clean-room 4-symbol `NarratorLinux` → Android `TextToSpeech` shim, and external Android LWJGL3 ABI compatibility entry | Any GPL/AGPL/LGPL source code; bundling external JRE/LWJGL/renderer binaries |
| **Android Kotlin Shell** | `:opencore` (`< 1,500` LOC) | Public `io.opencore.core` API (`Flow` / `suspend`), JNI forwarding, `Context` / `Surface` / `TextToSpeech` handoff | Any UI (`Activity`, `Toast`, `Compose` including `compose.runtime`), OkHttp, Ktor, Room, KSP, Gson, Apache Commons |
| **Optional Compose UI** | `:opencore-compose` | `MinecraftSurface` (`SurfaceView` + touch/key/gamepad input forwarding + edge-to-edge cutout fullscreen + navigation bar safe area) | Reverse coupling into `:opencore` |

---

## Performance & Size Gates

| Metric | Target |
|---|---|
| `:opencore` Release AAR size | **< 5 MB** (zero bundled JRE / LWJGL / renderer binaries) |
| Peak heap during 4,000+ asset downloads | **< 32 MB** (streaming Rust downloads + single-pass hashing) |
| `OpenCore.create()` + 64-instance scan | **< 50 ms** |
| Core unit test suite (`cargo test`) | **< 3 s** |
| `:opencore` Kotlin shell size | **< 1,500 lines** |

---

## Key Architectural Decisions (ADRs)

1. **Apache-2.0 Clean-Room & Hard Cut**: Zero GPL/AGPL/LGPL source code or copyleft-only crates (verified automatically via `scripts/gate_core_purity.sh`). Only modern Minecraft `1.20.1+` (Java 17/21/25, LWJGL 3.3/3.4, Fabric / Forge 1.20.1+ / NeoForge) and Android 10+ (`minSdk = 29`, `arm64-v8a`) are supported.
2. **Zero Bundled Runtime Binaries (CAS Runtime Packs)**: External JREs, Android LWJGL builds, OpenGL/Vulkan translators (MobileGlues, GL4ES, ANGLE, Zink, Turnip), OpenAL, JNA, and `libjsound` are downloaded on demand into a read-only (`0444`) SHA-256 content-addressed store (`runtime/blobs/<sha256>`). Hosts configure their own manifest URLs via `RuntimePacks.configureSources(...)`.
3. **In-Process JVM Launch (No `execv`)**: On Android 10+ (API 29+), SELinux blocks executing binaries from app-writable directories (`execute_no_trans`). `native/jvm_launcher.c` starts HotSpot strictly in-process using the public JNI Invocation API (`JNI_CreateJavaVM`) on a dedicated 4 MB `pthread`, preloading JRE/runtime shared libraries in dependency order for Bionic linker namespaces, and streams `stdout`/`stderr` back to `LaunchHandle.logs`.
4. **Render-Thread EGL Ownership**: `surface_bridge.c` holds only a mutex-protected `ANativeWindow*` reference; `egl_glfw_bridge.c` creates and swaps the `EGLSurface` exclusively on the game render thread to avoid `EGL_BAD_NATIVE_WINDOW`.
5. **First-Class Clean-Room Android TTS Bridge**: Exports the four C symbols expected by Minecraft's `NarratorLinux` JNA binding (`flite_init`, `register_cmu_us_kal16`, `flite_text_to_speech`, `delete_wave`) across `libflite.so`, `libfliteWrapper.so`, and `libflite_cmu_us_kal16.so`, forwarding spoken text through `FliteTts` to Android's system `TextToSpeech` with zero third-party Flite source.
6. **Zero Embedded Secrets or Hardcoded Private Mirrors**: No OAuth client IDs, API keys, tokens, or private CDN URLs are hardcoded in the repository; all mirrors and credentials are injected by the host application at runtime.
7. **Local Purity Gate**: `scripts/gate_core_purity.sh` enforces Kotlin shell purity, line budget, `minSdk = 29` / `arm64-v8a`, Apache-2.0 license compliance across the entire `cargo metadata --locked` dependency graph, `cargo fmt`, `cargo clippy -D warnings`, and `cargo test`.

---

## Local Verification Commands

```bash
# Rust checks & unit tests (host-native, < 3s)
cargo fmt --manifest-path rust/Cargo.toml --all --check
cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml

# Cross-compile libopencore.so for arm64-v8a (API 29+)
(cd rust && cargo ndk -t arm64-v8a -P 29 -o ../opencore/src/main/jniLibs build --release -p opencore-ffi)

# Purity & license gate + Android builds
bash scripts/gate_core_purity.sh
./gradlew :opencore:assembleRelease :opencore:test :opencore-compose:assembleRelease :sample:assembleDebug
```
