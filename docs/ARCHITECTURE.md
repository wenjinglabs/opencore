# opencore Architecture

`opencore` is an **Apache-2.0 clean-room, Rust-first Minecraft: Java Edition launcher core library** for modern Android (`arm64-v8a` release baseline, Android 10+ / API 29+, Minecraft 1.20.1+; opt-in local x86_64 dev builds for emulator testing).

Downstream launchers bring their own UI and runtime pack mirrors, adding `:opencore` (and optionally `:opencore-compose`) to build a complete launcher in ~50 lines of Kotlin. The public API is locked for 1.x semver; see [API.md](API.md).

---

## Layer Boundaries

All heavy I/O, networking, hashing, archive extraction, manifest parsing, CAS storage, instance indexing, and launch-plan compilation live in pure Rust (`rust/opencore-engine`). Kotlin and C remain strictly minimal Android/JNI glue.

| Layer | Location | Responsibilities | Explicitly Forbidden |
|---|---|---|---|
| **Core Engine** | `rust/opencore-engine` | Multi-source async downloader (`tokio` + `reqwest`/`rustls` + HTTP/2 + Range resume + streaming SHA-1/SHA-256 + atomic `0444`), native parallel `.tar.xz`/`.zip`/`.mrpack` extraction with path-traversal and intra-root symlink guards, Mojang 1.20.1+ / Fabric / Forge 1.20.1+ / NeoForge / full `.mrpack` resolution (base game + loader + pack files), CAS runtime pack manager (`packs.json` + flat `manifest.json`), pure deterministic `LaunchPlan` compiler & Android runtime overlay | Android SDK dependencies (must compile and pass `cargo test` natively on desktop hosts) |
| **FFI Layer** | `rust/opencore-ffi` | Thin JNI boundary exporting `libopencore.so` (`arm64-v8a`) | Business logic duplication |
| **Native Runtime Bridge** | `native/` | Clean-room C11 glue compiled via CMake (`-Wall -Wextra -Werror`): in-process JVM launch via public JNI Invocation API (`dlopen libjvm.so` → `JNI_CreateJavaVM`) with Java 17+ JPMS flag translation, sequential `URLClassLoader`-isolated Forge/NeoForge processor batch runner (`nativeRunProcessors`), Bionic dependency preloading, thread-safe `ANativeWindow` + Khronos EGL 1.4/1.5 ES3 context/surface bridge, input ring buffer, clean-room 4-symbol `NarratorLinux` → Android `TextToSpeech` shim, and external Android LWJGL3 ABI compatibility entry | Any GPL/AGPL/LGPL source code; bundling external JRE/LWJGL/renderer binaries |
| **Android Kotlin Shell** | `:opencore` (`1,049` LOC, target `< 1,500`) | Public `io.opencore.core` API (`Flow` / `suspend`), JNI forwarding, internal `:opencore_processor` Binder service, `Context` / `Surface` / `TextToSpeech` handoff | Any UI (`Activity`, `Toast`, `Compose` including `compose.runtime`), OkHttp, Ktor, Room, KSP, Gson, Apache Commons |
| **Optional Compose UI** | `:opencore-compose` | `MinecraftSurface` (`SurfaceView` + touch/key/gamepad input forwarding + edge-to-edge cutout fullscreen + navigation bar safe area); deprecated `GameControlsOverlay` forwarding alias | Reverse coupling into `:opencore` |
| **Optional Controls UI** | `:opencore-controls` | `io.opencore.controls.GameControlsOverlay` (on-screen WASD/action buttons, mouse buttons, inventory/Escape/chat, IME text bar); depends on `:opencore` + Compose Foundation/UI, independent from `:opencore-compose` | Reverse coupling into `:opencore`; host-specific Miuix/Material components |
| **Optional Mobile Bridge** | `:openbridge` + `:openbridge-api` | Small Android host runtime + native `libopenbridge.so` relay (`DexClassLoader` dynamic modules, SHA-256 read-only artifact cache, manifest mirror with 24 h cache, permission broker, HotSpot/ART dual-JVM relay) and pure-Java mod API (`OpenBridge`, display/sensor handles); dynamic modules are downloaded on demand | Any Android types in `openbridge-api`; large capability SDKs inside the APK |
| **Dynamic Bridge Modules** | `:openbridge-display`, `:openbridge-sensors`, `:openbridge-input`, `:openbridge-audio`, `:openbridge-camera` | Source modules built into tiny dex-jars (`display` 1.9 KB, `sensors` 4.0 KB, `input` 2.0 KB, `audio` 3.8 KB, `camera` 5.3 KB) providing display, sensors, input + haptics, microphone PCM capture, and Camera2 JPEG capture; downloaded/loaded at runtime, never bundled in the base AAR | Being a compile/runtime dependency of `:openbridge` or the host APK |

---

## Performance & Size Gates

| Metric | Target | Verified Baseline |
|---|---|---|
| `:opencore` Release AAR size | **< 5 MB** | **`1.63 MiB`** (`1,710,997` bytes, `arm64-v8a` only) |
| Peak heap during concurrent downloads | **< 32 MB** | **`~7.1 MB`** (36 MB benchmark in `r1d_bench.rs`) |
| `OpenCore.create()` + 64-instance scan | **< 50 ms** | **`~2.9 ms`** |
| Core unit test suite (`cargo test`) | **< 3 s** | **`83` tests in `~0.2 s`** |
| `:opencore` Kotlin shell size | **< 1,500 lines** | **`1,124` lines** |
| `:openbridge` Release AAR (`arm64-v8a`) | tiny host runtime, modules downloaded on demand | **`97,352` bytes** |
| `:openbridge-api` agent/API jar | pure Java, no Android imports | **`40,901` bytes** |
| First-party dynamic modules (`display` + `sensors` + `input` + `audio` + `camera`) | downloaded at runtime, not in APK | **`17,111` bytes total** |

---

## Key Architectural Decisions (ADRs)

1. **Apache-2.0 Clean-Room & Hard Cut**: Zero GPL/AGPL/LGPL source code or copyleft-only crates (verified automatically via `scripts/gate_core_purity.sh`). Only modern Minecraft `1.20.1+` (Java 17/21/25, LWJGL 3.3/3.4, Fabric / Forge 1.20.1+ / NeoForge, including MC 1.21.1 + NeoForge 21.1.x) and Android 10+ (`minSdk = 29`) are supported. Release artifacts are **`arm64-v8a` only**; `-PopencoreDevX64=true` optionally adds native `x86_64` (Rust + C bridge + target JRE `bin-x86_64` / LWJGL `natives/x86_64` overlay + native x86_64 runtime manifest) for development emulators, while release packaging excludes x86_64 and the JVM ABI-translation guard (`-Xint` for Houdini arm64 processes) is compiled only for aarch64 builds.
2. **Zero Bundled Runtime Binaries (CAS Runtime Packs)**: External JREs, Android LWJGL builds, OpenGL/Vulkan translators (MobileGlues, GL4ES, ANGLE, Zink, Turnip), OpenAL, JNA, and `libjsound` are downloaded on demand into a read-only (`0444`) SHA-256 content-addressed store (`runtime/blobs/<sha256>`) and extracted with magic-byte sniffing and stamp caching (`runtime/extracted/<pack>/`). Flat manifests may ship multiple JNA versions; they are extracted into `extracted/jna/<version>/` and the launch overlay selects the one matching the instance's `jna-<version>.jar`. Hosts configure their own manifest URLs via `RuntimePacks.configureSources(...)`. Warm launch preparation stays offline for 24 hours via `manifest-cache.json/.base/.url` (source-URL aware, atomic writes, stale fallback) and avoids re-hashing unchanged read-only blobs via `verify-cache/<sha256>` `(size, mtime)` stamps; `RuntimePacks.prefetchAll` loads the manifest once, downloads each unique missing blob once via bounded-concurrency `download_many`, and extracts packs independently so one bad pack does not block the rest. The JNI layer reuses one Tokio runtime and one reqwest client across runtime-pack/installer calls.
3. **In-Process JVM Launch & Isolated Processor Runner (No `execv`)**: On Android 10+ (API 29+), SELinux blocks executing binaries from app-writable directories (`execute_no_trans`). `native/jvm_launcher.c` starts HotSpot strictly in-process using the public JNI Invocation API (`JNI_CreateJavaVM`) on a dedicated 4 MB `pthread`, translates two-token JPMS flags (`-p`/`--module-path`, `--add-modules`, `--add-opens`, `--add-exports`, `--add-reads`, `--patch-module`) to single-token HotSpot 17+ options, falls back to `ClassLoader.getSystemClassLoader().loadClass` for modular entrypoints (`BootstrapLauncher`), preloads JRE/runtime shared libraries in dependency order for Bionic linker namespaces, protects ART's cached `JavaVM*` from being clobbered by embedded HotSpot `JNI_OnLoad` re-entry, and streams `stdout`/`stderr` back to `LaunchHandle.logs`. For Forge/NeoForge client processors, internal `ProcessorService` (`android:process=":opencore_processor"`, `exported="false"`) runs all pending processors sequentially in a single throwaway HotSpot instance with per-processor isolated `URLClassLoader`s, detaches without blocking on rogue non-daemon worker threads, and terminates after returning the exit code so Rust (`finalize_forge_processors`) can verify output SHA-1 checksums and atomically publish `instance.json` without consuming the main process's HotSpot JVM slot.
4. **Render-Thread EGL Ownership & Input Coordinate Sync**: `surface_bridge.c` holds only a mutex-protected `ANativeWindow*` reference with a generation counter; `egl_glfw_bridge.c` creates, resizes, and swaps the `EGLSurface` (preferring OpenGL ES 3 with fallback to ES 2) exclusively on the game render thread to avoid `EGL_BAD_NATIVE_WINDOW`. Because patched Android LWJGL seeds `WindowProperties` with surface pixels while Minecraft keeps its requested logical window size, `glfw_compat.c` calls `GLFW.internalWindowSizeChanged(...)` when the surface size changes so mouse normalization, GUI hit-testing, and rotations stay aligned. The GLFW pump maps Android keycodes to GLFW keys, forwards key repeat and Unicode char callbacks for text input, and `MinecraftSurface` tracks the primary pointer while forwarding single-touch down/move/up/cancel events.
5. **Android Runtime Overlay in `LaunchPlan`**: `launch.rs` / `orchestrator.rs` replaces desktop `org.lwjgl` jars with extracted Android LWJGL jars (excluding legacy `lwjgl-lwjglx.jar` to prevent JPMS split packages under Forge `BootstrapLauncher`), deduplicates Forge runtime libraries by Maven `(group/artifact, classifier)` while excluding processor-only jars and obfuscated vanilla client jars, consolidates `-Djava.library.path=` / `-Djna.library.path=` / `-Dorg.lwjgl.librarypath=`, sets `-Djna.boot.library.path=` + `-Djna.nounpack=true` so JNA loads Android Bionic `libjnidispatch.so` instead of desktop glibc binaries, and injects renderer-specific environment variables. Renderer selection validates that the extracted pack contains at least one `.so` and, unless `allowRendererFallback` is disabled, falls back through the built-in matrix (`MobileGlues -> GL4ES -> ANGLE -> Zink -> Turnip`), recording the resolved id in `OPENCORE_RENDERER`/`LIBGL_NAME`; `RuntimePacks.prefetchRenderer(...)` mirrors the same fallback order when fetching packs on demand.
6. **First-Class Clean-Room Android TTS Bridge**: Exports the four C symbols expected by Minecraft's `NarratorLinux` JNA binding (`int flite_init()`, `register_cmu_us_kal16`, `flite_text_to_speech`, `delete_wave`) across `libflite.so`, `libfliteWrapper.so`, and `libflite_cmu_us_kal16.so`, forwarding spoken text through `FliteTts` to Android's system `TextToSpeech` with zero third-party Flite source.
7. **Zero Embedded Secrets or Hardcoded Private Mirrors**: No OAuth client IDs, API keys, tokens, or private CDN URLs are hardcoded in the repository; all mirrors and credentials are injected by the host application at runtime.
8. **Dynamic Mobile Capability Bridge (openbridge)**: `:openbridge` keeps only a small host runtime, `libopenbridge.so`, and the pure-Java `openbridge-api` agent jar in the APK; Android capabilities are separate dex-jar modules resolved from a host-configured manifest mirror, verified by SHA-256/size, cached as read-only `0444` files, and loaded with `DexClassLoader`. The game JVM talks to the ART-side host through `libopenbridge.so` without sharing JNI environments: cross-VM calls attach the current thread to the target VM, and the mod-class-loader API copy (Fabric/Forge isolation) reaches the system-loader provider through JDK-only types (`SystemBridge`/reflection) so native libraries and API classes are never loaded into a second class loader. Each capability (`display`, `sensors`, `input` + haptics, `audio` microphone, `camera` JPEG capture) is a separate 1.9–5.3 KB dynamically downloaded module; the host AAR carries a consumer R8 keep rule for the stable bridge class names (`io.opencore.openbridge.**`) so host minification cannot break module interface identity or JNI lookup. The permission broker relays `ModuleHost.requestPermissions` through the same dual-VM bridge so mods can request `RECORD_AUDIO`/`CAMERA`/future dangerous permissions via the host Activity. Consumer host release builds use R8 (`isMinifyEnabled = true`, `isShrinkResources = true`), compressed dex (`packaging.dex.useLegacyPackaging = true`), and compressed legacy native packaging; the downstream clean shell dropped from 27.5 MB to 3.10 MB unsigned arm64 release APK with this setup (4.66 MB before dex compression), while `opencore-engine` release code uses `opt-level = "z"` (hot compression/hash/JSON crates stay at `opt-level = 3`) to trim the Rust `.so`. Release APK composition at 3.10 MB is dominated by compressed `libopencore.so` (~1.55 MB), compressed `classes.dex` (~1.35 MB), and `resources.arsc` (~64 KB); further major reductions require splitting installer/network/extractor Rust code into an on-demand native pack and/or slimming the host UI stack.
9. **Local Purity Gate**: `scripts/gate_core_purity.sh` enforces Kotlin shell purity, line budget, `minSdk = 29` / `arm64-v8a`, Apache-2.0 license compliance across the entire `cargo metadata --locked` dependency graph, `cargo fmt`, `cargo clippy -D warnings`, and `cargo test`.

---

## Local Verification Commands

```bash
# Rust checks & unit tests (host-native, < 3s)
cargo fmt --manifest-path rust/Cargo.toml --all --check
cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml

# Cross-compile libopencore.so for arm64-v8a (API 29+)
(cd rust && cargo ndk -t arm64-v8a -P 29 -o ../opencore/src/main/jniLibs build --release -p opencore-ffi)

# Optional local x86_64 dev AAR (release publication remains arm64-only)
(cd rust && cargo ndk -t arm64-v8a -t x86_64 -P 29 -o ../opencore/src/main/jniLibs build --release -p opencore-ffi)
./gradlew -PopencoreDevX64=true :opencore:assembleRelease :opencore:publishReleasePublicationToMavenLocal

# Purity & license gate + Android builds
bash scripts/gate_core_purity.sh
./gradlew :opencore:assembleRelease :opencore:test :opencore-compose:assembleRelease :opencore-controls:assembleRelease :openbridge-api:test :openbridge:assembleRelease :openbridge-display:buildDynamicModule :openbridge-sensors:buildDynamicModule :openbridge-input:buildDynamicModule :openbridge-audio:buildDynamicModule :openbridge-camera:buildDynamicModule :sample:assembleDebug
python scripts/package_openbridge.py
```
