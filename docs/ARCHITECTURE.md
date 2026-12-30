# opencore Architecture

`opencore` is an **Apache-2.0 clean-room, Rust-first Minecraft: Java Edition launcher core library** for modern Android (`arm64-v8a` release baseline, Android 10+ / API 29+, Minecraft 1.20.1+; opt-in local x86_64 dev builds for emulator testing).

Downstream launchers bring their own UI and runtime pack mirrors, adding `:opencore` (and optionally `:opencore-compose`) to build a complete launcher in ~50 lines of Kotlin. The public API is locked for 1.x semver; see [API.md](API.md).

---

## Layer Boundaries

All heavy I/O, networking, hashing, archive extraction, manifest parsing, CAS storage, instance indexing, and launch-plan compilation live in pure Rust (workspace crates under `rust/`). Kotlin and C remain strictly minimal Android/JNI glue.

| Layer | Location | Responsibilities | Explicitly Forbidden |
|---|---|---|---|
| **Core Engine** | `rust/opencore-{download,extract,mojang,loaders,mrpack,instance,mod-config,launch,java,overlay,runtime,runtime-packs,orchestrator-types,processors,install,launch-prepare,orchestrator}` + `opencore-engine` façade | Layered Rust workspace crates: multi-source async downloader (`tokio` + `reqwest`/`rustls` + HTTP/2 + Range resume + streaming SHA-1/SHA-256/SHA-512 + atomic `0444`), native parallel `.tar.xz`/`.zip`/`.mrpack` extraction with path-traversal and intra-root symlink guards, Mojang 1.20.1+ / Fabric / Forge 1.20.1+ / NeoForge / full `.mrpack` resolution (base game + loader + pack files; Modrinth CDN download URL allowlist, SHA-1 + SHA-512 + size checks and valid-file skip on reinstall), CAS runtime pack manager (`packs.json` + flat `manifest.json`), pure deterministic `LaunchPlan` compiler & Android runtime overlay; `opencore-engine` re-exports the stable single-crate API | Android SDK dependencies (must compile and pass `cargo test` natively on desktop hosts) |
| **FFI Layer** | `rust/opencore-ffi` | Thin JNI boundary split into `encode` / `launch` / `install` / `runtime` / `health` / `mod_config` / `jni_util` modules, exporting `libopencore.so` (`arm64-v8a`) | Business logic duplication |
| **Native Runtime Bridge** | `native/` | Clean-room C11 glue compiled via CMake OBJECT modules (`opencore_jni`/`opencore_jvm`/`opencore_surface`/`opencore_egl`/`opencore_input`, `-Wall -Wextra -Werror`): in-process JVM launch via public JNI Invocation API (`dlopen libjvm.so` → `JNI_CreateJavaVM`) with Java 17+ JPMS flag translation, sequential `URLClassLoader`-isolated Forge/NeoForge processor batch runner (`nativeRunProcessors`), Bionic dependency preloading, thread-safe `ANativeWindow` + Khronos EGL 1.4/1.5 ES3 context/surface bridge, input ring buffer, clean-room 4-symbol `NarratorLinux` → Android `TextToSpeech` shim, and clean-room standard GLFW 3.4 C API layer (`libopencore_glfw.so`) for unmodified official LWJGL jars, and a clean-room SDL3 C API compatibility layer (`libopencore_sdl.so`, `opencore_sdl` target + weak stubs) for Minecraft 26.3+ `lwjgl-sdl` | Any GPL/AGPL/LGPL source code; bundling external JRE/LWJGL/renderer binaries |
| **Android Kotlin Shell** | `:opencore` (target `< 1,500` LOC) | Public `io.opencore.core` API (`Flow` / `suspend`), JNI forwarding, internal `:opencore_processor` Binder service, `Context` / `Surface` / `TextToSpeech` handoff | Any UI (`Activity`, `Toast`, `Compose` including `compose.runtime`), OkHttp, Ktor, Room, KSP, Gson, Apache Commons |
| **Optional Compose UI** | `:opencore-compose` | `MinecraftSurface` (`SurfaceView` + touch/key/gamepad input forwarding + edge-to-edge cutout fullscreen + navigation bar safe area); deprecated `GameControlsOverlay` forwarding alias | Reverse coupling into `:opencore` |
| **Optional Controls UI** | `:opencore-controls` | `io.opencore.controls.GameControlsOverlay` (on-screen WASD/action buttons, mouse buttons, inventory/Escape/chat, IME text bar); depends on `:opencore` + Compose Foundation/UI, independent from `:opencore-compose` | Reverse coupling into `:opencore`; host-specific Miuix/Material components |
| **Optional JVM Optimization Agent** | `:opencore-optimizer` | Pure-Java 17 `-javaagent` jar bundled as a `:opencore` asset and extracted on demand: sets `org.lwjgl.util.NoChecks` / headless AWT defaults and tunes `ForkJoinPool.commonPool` parallelism without overriding host `-D` properties or transforming game bytecode | Android imports; GPL/AGPL/LGPL dependencies; overriding explicit host system properties |
| **Optional Mobile Bridge** | `:openbridge` + `:openbridge-api` + `:openbridge-game` | Small Android host runtime + native `libopenbridge.so` relay (`DexClassLoader` dynamic modules, SHA-256 read-only artifact cache, manifest mirror with 24 h cache, permission broker, HotSpot/ART dual-JVM relay) and pure-Java mod API (`OpenBridge`, display/sensor handles). Includes a client adapter for adaptive rendering. Dynamic capability modules download on demand. | Any Android types in `openbridge-api`; large capability SDKs inside the APK |
| **Game adapter** | `:openbridge-game` | Client-only Fabric game JAR shipped inside the OpenBridge AAR, scoped to one compatible target, bounded frame measurements and temporary rendering budgets | Game libraries embedded in the artifact, server-side tick changes, persistent changes to player settings |
| **Dynamic Bridge Modules** | `:openbridge-display`, `:openbridge-sensors`, `:openbridge-input`, `:openbridge-audio`, `:openbridge-camera` | Source modules built into tiny dex-jars (`display` 1.9 KB, `sensors` 4.0 KB, `input` 2.0 KB, `audio` 3.8 KB, `camera` 5.3 KB) providing display, sensors, input + haptics, microphone PCM capture, and Camera2 JPEG capture; downloaded/loaded at runtime, never bundled in the base AAR | Being a compile/runtime dependency of `:openbridge` or the host APK |

---

## Optional agent integration

`:opencore-agent` depends on `:opencore`. Its Kotlin registry routes direct calls,
function calls and MCP tools through one session policy. The host supplies identity,
transport, approvals, instance scope and any model integration. A real adapter forwards
to the public installer, config editor, diagnostics and launch APIs. An in-memory
adapter implements the same tool contract. Replay operates only on captured responses.
The game JVM optimization agent remains independent. See [Agent integration](AGENT.md).

## Community plugins

The optional `:opencore-plugins` library depends on `:opencore-agent`. The host
selects the origin, tools, persistence directory, approval policy and refresh
schedule. Declarative steps and bounded scripts both call scoped Agent sessions.
Each revision switch commits one state file before replacing the session and
publishing the new cards. Community content has no OpenBridge class loader
entry point. [Plugin lifecycle and format](PLUGINS.md) documents the boundaries.

## Rust Workspace Crates

The engine is split into single-responsibility crates with a strict dependency DAG; `opencore-engine` is a thin façade that re-exports them so existing `opencore_engine::*` imports and the FFI layer stay unchanged.

```text
opencore-orchestrator-types ──► download / extract / instance / launch / loaders / mojang / mrpack / runtime
        ▲
opencore-orchestrator (façade)
  ├── opencore-install
  │     ├── download / extract / instance / java / mojang
  │     ├── loaders ──► mojang
  │     ├── mrpack ──► download / extract / mojang
  │     └── processors ──► loaders / mrpack / orchestrator-types
  ├── opencore-launch-prepare
  │     ├── java / instance / launch
  │     ├── overlay ──► launch
  │     └── runtime-packs ──► runtime ──► download / extract
  └── orchestrator-types
        ▲
opencore-engine (façade) ◄── opencore-ffi
  └── opencore-mod-config ──► instance
```

| Crate | Responsibility | Dependencies |
|---|---|---|
| `opencore-download` | Downloader, retries, Range resume, streaming hashes, atomic readonly commit | tokio, reqwest, sha1, sha2, futures-util, thiserror |
| `opencore-extract` | Streaming runtime tar.xz, parallel archives, path safety, overrides | zip, tar, lzma-rust2, thiserror |
| `opencore-mojang` | Version/asset/library manifest parsing and install planning | serde, serde_json, thiserror |
| `opencore-loaders` | Fabric/Forge/NeoForge metadata, processor resolution | opencore-mojang |
| `opencore-mrpack` | `.mrpack` parsing, allowlist/hash/size policy, download planning | opencore-download, opencore-extract, opencore-mojang |
| `opencore-instance` | Instance metadata scanner and layout helpers | serde, serde_json, thiserror |
| `opencore-mod-config` | Typed edits, text rules, profile selection, preset export and merge | instance, serde, serde_json, sha2, toml_edit, url, nix (Android) |
| `opencore-launch` | LaunchPlan compiler, placeholders, `RendererMetadata` validation/merge, Android runtime overlay application | serde, serde_json, thiserror |
| `opencore-java` | Minecraft Java major selection and extracted JRE discovery | std |
| `opencore-overlay` | Runtime overlay discovery (LWJGL 3.3/3.4/3.4.3, renderer matrix + metadata/sidecar validation, native dirs, JNA) | opencore-launch, serde_json |
| `opencore-runtime` | CAS runtime catalog (built-in + custom `renderer-<id>` packs), renderer metadata sidecar, blob verification, prefetch, extraction | opencore-download, opencore-extract, opencore-launch |
| `opencore-runtime-packs` | Single/batch runtime pack acquisition and manifest cache | opencore-download, opencore-extract, opencore-runtime, opencore-orchestrator-types |
| `opencore-orchestrator-types` | Shared `OrchestratorError`, `LaunchProfileFile` and default URLs | engine error crates, serde, serde_json, thiserror |
| `opencore-processors` | Processor runner trait, command runner, output verification, finalization | opencore-loaders, opencore-mrpack, opencore-orchestrator-types, serde_json |
| `opencore-install` | Install plans, loader and pack resolution, preflight, verified repair and local crash diagnosis | download/extract/instance/java/loaders/mojang/mrpack/processors/runtime-packs/types |
| `opencore-launch-prepare` | Launch preparation from installed instance metadata | java/instance/launch/overlay/runtime-packs/types |
| `opencore-orchestrator` | Compatibility façade re-exporting install and launch-preparation crates | install, launch-prepare, types |
| `opencore-engine` | Façade re-exports + engine info; zero Android dependencies | all engine crates |
| `opencore-ffi` | JNI boundary (`encode`/`launch`/`install`/`runtime`/`mod_config`/`health`/`jni_util`) exporting `libopencore.so` | opencore-engine, jni, serde, serde_json, tokio |

### Mod configuration

`opencore-mod-config` edits only scalar spans in existing local documents
or templates explicitly supplied by the host. Rust discovers fields and
performs type checks. The Android bridge returns field metadata and delegates
all edits, publisher selections and merge decisions to the same Rust API.

A host can opt into bounded text fields and named provider profiles for a
specific mod version. Only the outer trusted request supplies this policy.
Rust validates a complete provider, model and HTTPS endpoint together and
preserves the whole profile when the player has customized a member. Legacy
credential fields stay hidden. A switch requires an empty credential field.

Rust derives an opaque storage scope from the installation, local player
and complete profile. Kotlin keeps encrypted entries in the app's no-backup
directory with an Android Keystore master key, an authenticated scope and
a fresh IV per write. Only the host's short-lived callback receives the
decrypted bytes. Game files, JNI operations and publisher metadata never
receive key material from this API. The host chooses a trusted service
adapter. Verifying the running mod's effective configuration requires its
cooperation. See [provider profiles](API.md#trusted-text-fields-and-provider-profiles).

Configuration input is rooted in the selected game's `config/` folder.
The instance's private `.opencore-config/` directory stores a lock and the
last publisher snapshot per game directory and pack ID. A user edit uses
a content revision. A publisher update uses a separate monotonic release
number and compares the last publisher value to the current local one.
A first sync protects existing settings when their provenance is unknown.

Writers use an instance lock across processes, with an owned `flock` guard
on Android. The engine stages new files and originals beside each target,
compares the old content before each rename and publishes the snapshot last.
An ordinary failure triggers reverse-order rollback. A concurrent edit that
prevents rollback retains the recovery copy and reports `CONFIG_RECOVERY`.
See [the host contract](API.md#mod-settings-and-publisher-presets).

### In-game feedback

The host extracts a separate 1.21.8 client adapter from OpenBridge's
assets. The Rust launch planner accepts the adapter marker only from
host JVM arguments, checks the exact loader, loader version, entry point,
Minecraft version and ABI, then extends the existing Fabric mod path.
The loader supplies Mixin. The adapter uses production intermediary names
and contains no game classes. Mixin hooks are optional. A missing hook can
therefore leave individual optimizations inactive. Check the counters on
the actual pack when adding support for another target.

A single render-thread callback accumulates a fixed 201-bucket histogram of
frame intervals. Once per half-second of client renders it resolves a stage
and passes 16 integers through the system class loader and a JNI relay. The
relay copies the values into ART and returns four integers. No JNI references
cross VM boundaries. The Android host samples memory asynchronously at most
once every two seconds. Replies carry protocol version, command revision,
mode and pressure. A subsequent report acknowledges the command. The client
falls back to vanilla budgets if the exchange fails. No render-loop sleeps,
explicit collections or repeated per-frame IPC are involved.

In automatic mode, two stressed windows trigger load reduction. A P95 of
10 ms, 72% heap use or a narrow OS memory margin can select level 1. A P95
of 25 ms or 84% heap use can select level 2. An Android low-memory signal
or 92% heap use selects level 2 immediately. Eight recovery windows relax
one level. Entering a menu resets the budget. These thresholds leave the game FPS uncapped.

Only the staging list copied into the uniform array may be reused, with one
empty list per thread and a retention cutoff of 4,096 entries. Draw-command
lists belong to the submitted render pass. Background rebuild candidates are
limited to 20 or 8 per scan under pressure. Unscheduled sections stay dirty
and every eighth scan has no limit. Synchronous rebuilds and uploads retain
their original behavior. Distant transparency sorts use divisors 16 and 24
instead of 8, retaining the near pass and minimum batch. Level 2 trades some
ambient effects and shadow distance for less work. See [the control contract](API.md#game-feedback-and-adaptive-rendering).

#### Offline hook verification

`scripts/CheckGameHooks.java` checks twelve calls in eight target
classes using Fabric's Mixin transformer. Run it with JDK 21 and a locally
prepared 1.21.8 **intermediary** client JAR. Point `LOADER_LIBS` at a flat
folder containing Fabric Loader 0.16.14, Sponge Mixin 0.15.5+mixin.0.8.7
and ASM 9.8 (core, analysis, commons, tree and util). Windows uses `;`
between classpath entries. The game archive stays off the classpath.

```bash
./gradlew :openbridge-game:jar :openbridge-game:test
java -cp "$LOADER_LIBS/*:openbridge-game/build/libs/openbridge-game-1.0.0.jar" scripts/CheckGameHooks.java "$CLIENT_INTERMEDIARY"
```

The check transforms each class in memory and confirms which game method
calls each handler. It skips game startup, writes no game files and does
not exercise runtime interactions with other mods. The normal build and
unit tests need no game archive.

### Launch preflight and recovery

The installer binds `opencore/repair/<id>.json` under the app files directory
to the launch profile digest before publishing the instance. A record includes
only size- and digest-backed base libraries, client JARs, asset indexes and
content-addressed assets. Pack downloads and overrides take precedence and
are excluded. Deleting an instance also removes its record.

The Rust engine checks relative paths and refuses symlink destinations.
Shared asset-pool resolution in both preflight and launch-plan preparation
checks that the private and shared index have exactly the same bytes
(maximum 16 MiB per index). It compares validated open files in at most two
64 KiB buffers instead of reading both complete indexes into heap memory.
The pool marker is a bounded, exact 64-byte read; growth, truncation, unequal
contents and I/O failures cannot establish a match. Local asset objects
still take precedence. See the [asset-pool host allocation and timing
benchmark](benchmarks/asset-pool-streaming-host.md).

Actual launch verification hashes all managed files again, including
when the advisory mod graph and runtime-pack caches are warm. It groups checks
into batches of at most 256 receipt entries and uses at most four participants
(the caller plus up to three scoped workers with bounded stacks) when there
are at least 64 entries and multiple available CPUs. Workers only read files;
each still checks the original relative path, file type, length and entire
hash. Reports and repairs stay in receipt order. Small batches, one CPU and
duplicate paths use the serial path. After any repair attempt, subsequent
entries in that batch are checked again serially so an aliased destination
observes the previous repair. No digest bypass or persistent verification
shortcut is introduced. See the [host receipt preflight benchmark](benchmarks/receipt-preflight-host.md) for the scope, A/B results and limitations.

It stages a replacement next to the destination, verifies its size and hash
and renames it into place. For missing JREs the existing manifest and verified
runtime store handle recovery. The Kotlin bridge serializes this work with
install preparation and runtime pack acquisition in the same process.
The JNI boundary returns bounded level, code and detail triples without
receiving account data or launch arguments.

For the default directory, the home process can parse the launch profile,
check classpath JARs and the asset index, discover Java and inspect mod
metadata before the user taps Play. When prewarm or a launch without an
applicable receipt-managed index entry only needs asset-index JSON schema
validation, each original key/value is decoded and discarded rather than
retaining the full download map. The existing bounded input read, schema
acceptance, path checks and managed receipt verification are unchanged;
installation still builds the complete map. See the [host asset-index
validation benchmark](benchmarks/asset-index-validation-host.md) for dense
index allocation and timing measurements. The warmer publishes an atomic,
disposable index under `opencore/startup/<id>.json` (up to 8 MiB). On Android each entry
matches a relative path, device, inode, size and nanosecond modification and
change times. Non-Unix hosts compare content digests. Reusing a dependency
result also requires a complete clean scan, the same full mod set, game and
loader versions and Java major. The warm graph check moves each cached metadata
entry into the next in-memory index without deep-copying its dependency maps or
nested metadata. On a changed or incomplete graph, the resolver borrows metadata
from the index and uncached entries in the original sorted mod path order.
Missing, invalid or stale entries trigger fresh checks. Mod changes invalidate
the graph. Managed receipt verification,
repair, the active runtime manifest and extraction checks still run at launch.
Account credentials, save data and final JVM arguments stay out of this index.
Deleting an instance removes both the receipt and the index.

For a supported x86_64 default instance, installation and prewarm also
attempt a local Fabric remap. A separate non-exported Android service uses
its own HotSpot slot and Fabric's deobfuscation helper. SHA-256 pins cover
the official client, loader, mappings and ASM libraries. No mods are on this
tool class path. The tool writes under app cache. Core validates the output
and links it into Fabric's normal remappedJars directory without replacing
existing output. Concurrent launches can wait for the per-instance lock for
up to 45 seconds. A failed or unsupported preparation leaves Fabric in charge.

The optimizer checks loader and Mixin class fingerprints before applying
call-site adapters. The processor still selects targets and runs plugins on
each launch. An unchanged-input hit delays ASM tree parsing until a consumer
needs the node. Changed classes reuse frame-computed output only on a digest
match of the freshly transformed tree with normalized session IDs. The
current session ID is restored in constant-pool strings. Scope includes
profile, Java version, class path and mod file metadata. A mismatch or a
damaged index is a miss. The private `opencore/startup/<id>.mix` file is
bounded to 12 MiB and 24,000 records, replaced atomically on a worker at
first game status exchange, and deleted with the instance. The checksum
detects corruption. It does not authenticate the file against code already
running with the app's privileges. Keep the cache out of modpack exports.

Core maps known events to [startup progress](API.md#startup-progress) in
the game process. Detailed counters are emitted independently of profiling.
The optional Compose artifact owns localized text and the phase indicator.
The optimizer observes Fabric container metadata before initializer invocation
and reports elapsed microseconds after a successful return. Java FML
construction and setup and Quilt consumer invocations use paired tokens.
Their probes preserve exception propagation. The session aggregates overlapping
callbacks by token and bounds the running, slowest and failed lists separately.
The x64 observation-only mode leaves optimizer flags and caches untouched. The game
adapter samples pack reads and sound registration and paths, then stops
sampling on splash dismissal. The Core session keeps the visible stage
monotone while exposing parallel tasks on a separate stream. It distinguishes
current initializer work from recent samples. A per-session worker refreshes
the clock and writes bounded atomic checkpoints about every 250 ms and at
phase or alert transitions. The timer ends on PLAYING or exit. No disk IO
runs inside the native log callback.

A separate mapping worker runs independently from both startup sampling
and the game VM. Rust validates the instance, bounds provider downloads,
verifies the digest and reads Tiny v2 or ProGuard class rows. Forge-family
instances use readable runtime IDs directly. No mapping archive joins the classpath.
The sorted index under `opencore/mappings/<provider>-<mcVersion>.v1` has a SHA-256
checksum for corruption detection and is replaced via a same-directory-tree
rename. It is shared by instances with the same provider and Minecraft version. AUTO
reuses a valid index until an explicit refresh. The Android view holds a
byte array and an offset per class for binary search. Missing mappings
never block launch. Host labels, runtime IDs and exact names are separate
fields. See [automatic class names](API.md#automatic-class-names).

The private startup directory contains optional `<id>.last` snapshots and
`<id>.eta` timing history. Both are removed with the instance. ETA compares
game directory, mod list, profile and file metadata plus a host-supplied
revision. It takes the median historical time from the current phase to
splash dismissal and subtracts phase age. The two storage switches are
independent of launch and bytecode caches. Snapshot file contents and
game signals are diagnostic only.
See the [two-run x64 detail test](benchmarks/startup-details-x64.json).
See the [single-pair x64 measurement](benchmarks/fabric-cache-x64.json).

After publishing the index, a local warm-up can verify up to 64 installed
runtime blobs (256 MiB) through the existing CAS. It never contacts a mirror
or extracts content. The Android game process can immediately fall back to
normal preflight when warm-up has not finished. In a game batch OpenBridge
starts display and input first and defers host-selected device modules.
See [the module API](API.md#openbridge-dynamic-capability-modules) for the
explicit eager path and the behavior of first-use calls.

Fabric inspection reads metadata without loading classes or extracting mods.
The scan covers up to 4,096 directory entries, 16 MiB of metadata and 32 MiB
of declared nested JARs. Incomplete scans suppress uncertain missing-dependency
claims. The loader makes the final compatibility decision. See the
[GameHealth API](API.md#game-health) for error handling and post-exit diagnosis.

### Native CMake Modules

`native/CMakeLists.txt` keeps a single runtime `libopencore_bridge.so` (plus `libopencore_glfw.so`, the clean-room `libopencore_sdl.so` SDL3 compatibility layer and the three `flite*` symbol-alias shims) while compiling its sources as independent OBJECT libraries: `opencore_jni` (`jni_bridge.c`), `opencore_jvm` (`jvm_launcher.c`), `opencore_surface` (`surface_bridge.c`), `opencore_egl` (`egl_glfw_bridge.c`), and `opencore_input` (`input_bridge.c`). This enforces compile-time module boundaries without adding extra runtime shared libraries or Android JNI load-order dependencies.

---

## Performance & Size Gates

| Metric | Target | Verified Baseline |
|---|---|---|
| `:opencore` Release AAR size | **< 5 MB** | **`2.30 MiB`** (`2,409,519` bytes, `x86_64` test build) |
| Peak heap during concurrent downloads | **< 32 MB** | **`~7.1 MB`** (36 MB benchmark in `r1d_bench.rs`) |
| `OpenCore.create()` + 64-instance scan | **< 50 ms** | **`~2.9 ms`** |
| Core unit test suite (`cargo test`) | **< 3 s** | **177 passed**, 2 opt-in benchmarks |
| EGL frame pacing telemetry | opt-in timings, one relaxed counter per successful main swap | `OPENCORE_EGL_STATS=1` emits 300-frame avg/p95/min/max/FPS; use SurfaceFlinger to check presentation at 60 Hz and above |
| Render resolution scale (`OPENCORE_RENDER_SCALE`) | opt-in `0.5..1.0` | `0.75` -> 810x1440 buffer on a 1080x1920 surface, matching viewport, 60 fps on emulator |
| `:opencore` Kotlin shell size | **< 1,500 lines** | **`1,497` lines** |
| `:openbridge` Release AAR (`x86_64`) | host runtime, agent and client adapter | **`135,342` bytes** |
| `:openbridge-api` agent/API jar | pure Java, no Android imports | **`41,820` bytes** |
| `:openbridge-game` bundled Fabric adapter | compile-only Mixin dependency | **`11,015` bytes** |
| First-party dynamic modules (`display` + `sensors` + `input` + `audio` + `camera`) | downloaded at runtime, not in APK | **`17,111` bytes total** |

---

### Runtime memory

Runtime TAR.XZ archives use a single streaming reader, which does not queue
whole decompressed blocks. The extractor consumes the XZ footer before
reporting success. Existing staging, safe relative JRE symlinks and cache
publication rules still apply. Other TAR.XZ calls with multiple workers keep
their parallel reader. ZIP workers and adaptive download concurrency are
independent. The optional optimizer heap reports use the existing game log
channel. Core stores no game history.

For x86_64 BALANCED launches, Kotlin sends Android's memory snapshot to the
Rust launch planner. The planner reads up to 4,096 entries in the active
game directory's `mods` folder and counts visible regular JARs without
opening them. A larger count or total size raises the target ceiling.
The target starts at 1 GiB for vanilla, then 1.5 GiB for mods, 2 GiB at
60 JARs or 64 MiB, 3 GiB at 150 JARs or 192 MiB, and 4 GiB at 300 JARs
or 512 MiB. These are heuristics. Growth above 1 GiB is bounded by half
of physical RAM and available memory after reserving the larger of
768 MiB and the OS threshold plus 512 MiB, rounded down to 256 MiB steps.
A low-memory signal keeps the existing 1 GiB ceiling. Explicit host limits
take priority. [Compact heap behavior and overrides](API.md) describe how
the JVM can adapt within that ceiling without an explicit GC request.

## Key Architectural Decisions (ADRs)

1. **Apache-2.0 source boundary**. The purity gate checks reviewed Cargo license expressions, local source markers and packaged notices. Audit downloaded runtimes separately. Only modern Minecraft `1.20.1+` (Java 17/21/25, LWJGL 3.3/3.4, Fabric / Forge 1.20.1+ / NeoForge, verified from MC 1.20.1 through 26.2 on the x86_64 emulator) and Android 10+ (`minSdk = 29`) are supported. Release artifacts are **`arm64-v8a` only**; `-PopencoreDevX64=true` optionally adds native `x86_64` (Rust + C bridge + target JRE `bin-x86_64` / LWJGL `natives/x86_64` overlay + native x86_64 runtime manifest) for development emulators, while release packaging excludes x86_64 and the JVM ABI-translation guard (`-Xint` for Houdini arm64 processes) is compiled only for aarch64 builds.
2. **Zero Bundled Runtime Binaries (CAS Runtime Packs)**: External JREs (17/21/25), official Maven Central LWJGL jars plus the clean-room Android GLFW layer, OpenGL/Vulkan translators (MobileGlues, NG-GL4ES/Krypton Wrapper, ANGLE, Zink, Turnip), OpenAL, JNA, SDL3, and `libjsound` are downloaded on demand into a read-only (`0444`) SHA-256 content-addressed store (`runtime/blobs/<sha256>`) and extracted with magic-byte sniffing and stamp caching (`runtime/extracted/<pack>/`). Flat manifests may ship multiple JNA versions; they are extracted into `extracted/jna/<version>/` and the launch overlay selects the one matching the instance's `jna-<version>.jar`. Hosts configure their own manifest URLs via `RuntimePacks.configureSources(...)`. Warm launch preparation stays offline for 24 hours via one atomically published, versioned `manifest-cache.json` (manifest text, ordered effective source URLs, winning URL; relative base derived from the winning URL). Stale fallback requires the identical ordered source list. An obsolete three-file cache is ignored until a fresh remote fetch succeeds, without removing any installed pack or local offline `packs.json`. Warm preparation also avoids re-hashing unchanged read-only blobs via `verify-cache/<sha256>` `(size, mtime)` stamps; `RuntimePacks.prefetchAll` loads the manifest once, downloads each unique missing blob once via bounded-concurrency `download_many`, and extracts packs independently so one bad pack does not block the rest. The JNI layer reuses one Tokio runtime and one reqwest client across runtime-pack/installer calls.
3. **In-Process JVM Launch & Isolated Processor Runner (No `execv`)**: On Android 10+ (API 29+), SELinux blocks executing binaries from app-writable directories (`execute_no_trans`). `native/jvm_launcher.c` starts HotSpot strictly in-process using the public JNI Invocation API (`JNI_CreateJavaVM`) on a dedicated 4 MB `pthread`, translates two-token JPMS flags (`-p`/`--module-path`, `--add-modules`, `--add-opens`, `--add-exports`, `--add-reads`, `--patch-module`) to single-token HotSpot 17+ options, falls back to `ClassLoader.getSystemClassLoader().loadClass` for modular entrypoints (`BootstrapLauncher`), preloads JRE/runtime shared libraries in dependency order for Bionic linker namespaces (including preloading `libc++_shared.so` before `dlopen(libjvm.so)` for JRE 25), protects ART's cached `JavaVM*` from being clobbered by embedded HotSpot `JNI_OnLoad` re-entry, and streams `stdout`/`stderr` back to `LaunchHandle.logs`. For Forge/NeoForge client processors, internal `ProcessorService` (`android:process=":opencore_processor"`, `exported="false"`) runs all pending processors sequentially in a single throwaway HotSpot instance with per-processor isolated `URLClassLoader`s, detaches without blocking on rogue non-daemon worker threads, and terminates after returning the exit code so Rust (`finalize_forge_processors`) can verify output SHA-1 checksums and atomically publish `instance.json` without consuming the main process's HotSpot JVM slot.
4. **Render-Thread EGL Ownership & Input Coordinate Sync**: `surface_bridge.c` holds only a mutex-protected `ANativeWindow*` reference with a generation counter; `egl_glfw_bridge.c` creates, resizes, and swaps the `EGLSurface` (preferring OpenGL ES 3 with fallback to ES 2) exclusively on the game render thread to avoid `EGL_BAD_NATIVE_WINDOW`. `opencore_glfw.c` implements the standard GLFW 3.4 C API over those bridge primitives: it keeps window/context state in sync with the `ANativeWindow` surface size (`opencore_surface_width/height`), pumps Android keycodes into GLFW key/char callbacks, and exposes the standard `glfwGetProcAddress`/window/framebuffer APIs consumed by unmodified official LWJGL jars via `-Dorg.lwjgl.glfw.libname=opencore_glfw`. `MinecraftSurface` tracks the primary pointer while forwarding single-touch down/move/up/cancel events. The optional `OPENCORE_RENDER_SCALE` (`0.5..1.0`, exposed as `LaunchConfig.renderScale`) scales the EGL buffer through `ANativeWindow_setBuffersGeometry` while SurfaceFlinger upscales it to the physical surface, and pointer coordinates are mapped into the scaled render space.
5. **Android Runtime Overlay in `LaunchPlan`**: `launch.rs` / `orchestrator.rs` replaces desktop `org.lwjgl` jars with the extracted clean LWJGL runtime jars (official Maven Central LWJGL jars plus an `OpenCoreGl4es` GL.java hook and merged `glfw`/`opengl` module jar; legacy `lwjgl-lwjglx.jar` is excluded to prevent JPMS split packages under Forge `BootstrapLauncher`), selects the LWJGL 3.3, 3.4 or 3.4.3 (Minecraft 26.3+, including `lwjgl-sdl` and `-Dorg.lwjgl.sdl.libname=opencore_sdl` (bundled clean-room SDL3 compatibility layer)) pack to match the instance's Minecraft version, deduplicates Forge runtime libraries by Maven `(group/artifact, classifier)` while excluding processor-only jars and obfuscated vanilla client jars, consolidates `-Djava.library.path=` / `-Djna.library.path=` / `-Dorg.lwjgl.librarypath=`, sets `-Djna.boot.library.path=` + `-Djna.nounpack=true` so JNA loads Android Bionic `libjnidispatch.so` instead of desktop glibc binaries, sets `-Dorg.lwjgl.glfw.libname=opencore_glfw`, and injects renderer-specific environment variables. Renderer selection validates that the extracted pack contains at least one `.so` and, unless `allowRendererFallback` is disabled, falls back through the built-in matrix (`MobileGlues -> GL4ES -> ANGLE -> Zink -> Turnip`), recording the resolved id in `OPENCORE_RENDERER`/`LIBGL_NAME`; the GL4ES pack ships the NG-GL4ES/Krypton Wrapper implementation with `LIBGL_ES=3`, `LIBGL_GL=31`, `LIBGL_USE_MC_COLOR=1`, `LIBGL_NORMALIZE=1`, `LIBGL_NOERROR=1`, and `RuntimePacks.prefetchRenderer(...)` mirrors the same fallback order when fetching packs on demand.
6. **First-Class Clean-Room Android TTS Bridge**: Exports the four C symbols expected by Minecraft's `NarratorLinux` JNA binding (`int flite_init()`, `register_cmu_us_kal16`, `flite_text_to_speech`, `delete_wave`) across `libflite.so`, `libfliteWrapper.so`, and `libflite_cmu_us_kal16.so`, forwarding spoken text through `FliteTts` to Android's system `TextToSpeech` with zero third-party Flite source.
7. **Zero Embedded Secrets or Hardcoded Private Mirrors**: No OAuth client IDs, API keys, tokens, or private CDN URLs are hardcoded in the repository; all mirrors and credentials are injected by the host application at runtime.
8. **Dynamic Mobile Capability Bridge (openbridge)**: `:openbridge` bundles a small host runtime, `libopenbridge.so`, the pure-Java `openbridge-api` agent jar and an optional `openbridge-game` adapter. Android capabilities are separate dex-jar modules resolved from a host-configured manifest mirror, verified by SHA-256/size, cached as read-only `0444` files, and loaded with `DexClassLoader`. The game JVM talks to the ART-side host through `libopenbridge.so` without sharing JNI environments: cross-VM calls attach the current thread to the target VM, and the mod-class-loader API copy (Fabric/Forge isolation) reaches the system-loader provider through JDK-only types (`SystemBridge`/reflection) so native libraries and API classes are never loaded into a second class loader. Each capability (`display`, `sensors`, `input` + haptics, `audio` microphone, `camera` JPEG capture) is a separate 1.9–5.3 KB dynamically downloaded module; the host AAR carries a consumer R8 keep rule for the stable bridge class names (`io.opencore.openbridge.**`) so host minification cannot break module interface identity or JNI lookup. The permission broker relays `ModuleHost.requestPermissions` through the same dual-VM bridge so mods can request `RECORD_AUDIO`/`CAMERA`/future dangerous permissions via the host Activity. Consumer host release builds use R8 (`isMinifyEnabled = true`, `isShrinkResources = true`), compressed dex (`packaging.dex.useLegacyPackaging = true`), and compressed legacy native packaging; the downstream clean shell dropped from 27.5 MB to 3.12 MB (3,123,876 bytes) unsigned arm64 release APK with this setup (4.66 MB before dex compression), while `opencore-engine` release code uses `opt-level = "z"` (hot compression/hash/JSON crates stay at `opt-level = 3`) to trim the Rust `.so`. Release APK composition at 3.12 MB is dominated by compressed `libopencore.so` (~1.55 MB), compressed `classes.dex` (~1.35 MB), and `resources.arsc` (~64 KB); further major reductions require splitting installer/network/extractor Rust code into an on-demand native pack and/or slimming the host UI stack.
9. **Local Purity Gate**: `scripts/gate_core_purity.sh` enforces Kotlin shell purity, line budget, `minSdk = 29` / `arm64-v8a`, Apache-2.0 license compliance across the entire `cargo metadata --locked` dependency graph, `cargo fmt`, `cargo clippy -D warnings`, and `cargo test`.
10. **16 KB Page-Size Readiness**: Every arm64 native library shipped inside the APK is ELF 16 KB-aligned (`PT_LOAD` `p_align >= 0x4000`): Rust `libopencore.so` via the NDK 27/cargo-ndk toolchain, and all CMake targets (`libopencore_bridge.so`, `libopencore_glfw.so`, `libopencore_sdl.so`, `libflite*.so`, `libopenbridge.so`) via `-Wl,-z,max-page-size=16384`. AndroidX's `libandroidx.graphics.path.so` in the release APK also passes. Downloaded runtime packs are external inputs: after checking the arm64 manifest, `libopenal.so`, ANGLE (`libGLESv2_angle.so`/`libEGL_angle.so`), JNA `libjnidispatch.so`, and `libc++_shared.so` are 16 KB-ready. Rebuilt binaries with `-Wl,-z,max-page-size=16384` were produced, audited, and published to the host mirror for `libjsound.so` (58,808 B arm64 / 56,208 B x86_64), MobileGlues 2.0.1 (6,376,960 B / 6,721,512 B), and GL4ES/Krypton Wrapper `libgl4es_114.so` (NG-GL4ES 0.4.5, arm64 6,193,216 B 16 KB-aligned / x86_64 7,177,544 B); `manifest-x86_64.json` now points at these blobs and the clean x86_64 debug build downloads them from the configured mirror and reaches the MC 1.20.1–26.2 title screens. JRE 17, 21, and 25 arm64 were rebuilt from upstream OpenJDK sources (NDK r21/r21/r28) with `-Wl,-z,max-page-size=16384`; all native `.so` files (31/32/34 respectively) are 16 KB-aligned, and the repacked `bin-arm64.tar.xz` blobs were published to the host mirror (JRE 17 4,646,640 B `b987bfb19f80f099443d32fb5af7b179452f0bfd13678eb5126850eae2a9390e`; JRE 21 4,839,876 B `016041814ae5daa81e5243878874cf9844d80b4fb505cbc1bfc32ec9296187bb`; JRE 25 5,468,968 B `16eb81b34d9933d168818acc25cd837dc57b3d1ad9b949d11f56b29773a25505`). Zink (`libEGL_mesa.so` 267,296 B, `libglapi.so` 360,336 B, `libzink_dri.so` 12,293,192 B from Mesa 23.2.0-devel with `-Wl,-z,max-page-size=16384` and static libdrm) and Turnip (`libvulkan_freedreno.so` 8,455,576 B from Mesa 24.3.4 kgsl-only Android build) were rebuilt and are 16 KB-aligned; both arm64 manifests (`runtime/manifest.json` and `runtime/opencore/manifest.json`) now point at the trimmed 28-entry runtime set (27 entries for `manifest-x86_64.json`): JRE 17/21/25, JNA (7 versions), jsound, libc++_shared, OpenAL, SDL3, MobileGlues, GL4ES/Krypton Wrapper, ANGLE, Zink, Turnip, and the LWJGL 3.3.3/3.4.1/3.4.3 bundles (3.4.3 adds `lwjgl-sdl` for Minecraft 26.3+) (official Maven Central LWJGL jars plus a clean-room Android GLFW layer; native `.so` files and shaderc built with 16 KB alignment). A full audit of the published arm64 manifest checked 175 ELF libraries (including tarballs and zip bundles) with 0 non-aligned; the rebuilt arm64 GL4ES/Krypton blob is also `p_align=0x4000`. This is ELF-static validation plus x86_64 emulator runtime behavior; no real 16 KB-page ARM64 device runtime test has been run yet. Use `python scripts/check_elf_16k.py <so|aar|apk|tar.xz>` to audit any batch. The `lwjgl/3.4.3` bundles were built from official Maven Central LWJGL 3.4.3 jars (including `lwjgl-sdl`, patched `VersionImpl`/`OpenCoreGl4es` GL hook and updated SHA-1 manifests) with rebuilt Android native `liblwjgl.so` (core 3.4.3 JNI, Bionic libffi 3.8.3 statically linked), NDK-built SPIRV-Cross `libspirv-cross.so`, and the 16 KB-aligned 3.4.x Android libraries: arm64 15,309,568 B sha256 `1e8c709b3517e30e4feedd29fea6fb588a79904ff825261255b20af57dd3b46a` (10 ELF, all 16 KB aligned), x86_64 15,813,872 B sha256 `ce7a3f2c01f1a51d27d5a5b40298be57170a42496598d0e3d797fcbcf19effee`; both are published in the runtime manifests (`runtime/manifest.json`, `runtime/opencore/manifest.json`, `runtime/manifest-x86_64.json`). Minecraft 26.4.1 was verified on the x86_64 emulator with LWJGL 3.4.3 + `lwjgl-sdl` and the clean-room `libopencore_sdl.so` layer (title screen, `Sound engine started`, `swap#60`); real ARM64 device verification remains pending.

11. **Custom Renderer Metadata & Validation**: `RendererMetadata` (Rust `opencore_launch::RendererMetadata`, Kotlin `RendererMetadata`) lets `renderer-<id>` packs declare their OpenGL `library`, extra `env`, supported `abis`, Android API range and LWJGL version range. Metadata can live in `packs.json` (per-pack `renderer` block), in flat manifests (`renderer/<id>/<path>` with single-`.so` inference), or in `Renderer.Custom.metadata` (host override, merged key-by-key). Pack extraction writes `renderer-metadata.json` beside the files; overlay discovery validates ABI/API/LWJGL compatibility, injects `LIBGL_NAME`/`org.lwjgl.opengl.libname` and env, and falls back through the built-in matrix when allowed.
12. **Loader-Agnostic JVM Optimization Agent (`:opencore-optimizer`)**: Pure-Java 17 `-javaagent` bundled as a `:opencore` asset and extracted on demand by `Optimizer.ensureAgent(context)`. `LaunchConfig.optimizer = OptimizerConfig(...)` appends `-javaagent:...=...` unless already present in `jvmArgs`; the agent sets missing `java.awt.headless=true`, `org.lwjgl.util.NoChecks=true`, and a CPU-aware `ForkJoinPool.commonPool` parallelism before game main, respecting explicit host `-D` properties; the extracted agent jar is refreshed from assets once per process so app updates apply, and verbose summaries include the resolved max heap (`maxHeap=...MB`). An opt-in [startup profiler](API.md#startup-profiler) uses ASM from the system class path for selected Fabric loader and bridge probes. Its local trace records timed intervals and sampled stacks. The analysis script accounts for each client-thread interval once.

---

## Future Work (Deferred Roadmap)

- **Own renderer library exploration**: evaluate a clean-room or permissively licensed renderer (OpenGL→GLES translator, EGL/GLES interception layer for MC-specific optimizations, or a Vulkan-backed path reusing MIT Mesa / BSD-3 ANGLE). Keep renderer binaries as independent external runtime packs with clear license notices: MobileGlues LGPL-2.1, GL4ES/NG-GL4ES MIT, ANGLE BSD-3-Clause, Zink/Turnip Mesa MIT, SDL3 zlib.
- **Deeper Minecraft-specific Java optimizations**: the bundled `:opencore-optimizer` agent covers loader-agnostic JVM/render/thread-pool tuning; future work can add optional Fabric/Forge/NeoForge mixin modules for chunk meshing, render submission and GC/memory tuning with their own license and distribution.
- **Real ARM64 16 KB device validation**: static ELF alignment audits and x86_64 emulator runs are complete; a physical 16 KB-page ARM64 device matrix is still pending.
- **Maven Central publication**: `cn.songxukeji` namespace is verified and publication is configured/deferred; publishing requires GPG/sources/javadoc and Central Portal credentials.

---

## Local Verification Commands

```bash
# Rust checks & unit tests (host-native, < 3s)
cargo fmt --manifest-path rust/Cargo.toml --all --check
cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml

# Gradle invokes cargo-ndk with the workspace lockfile and the configured NDK.
./gradlew :opencore:buildRustAndroid

# Optional local emulator AAR. Keep this repository separate from production.
rustup target add x86_64-linux-android
./gradlew -PopencoreDevX64Only=true -Dmaven.repo.local="$HOME/.m2/opencore-x64" :opencore:assembleRelease :opencore:publishReleasePublicationToMavenLocal

# Manual loopback transfer workloads, including file verification and sync
cargo test --manifest-path rust/Cargo.toml --locked --release -p opencore-engine --test r1d_bench profile_transfer_workloads -- --ignored --nocapture --test-threads=1

# Purity & license gate + Android builds
bash scripts/gate_core_purity.sh
./gradlew :opencore:assembleRelease :opencore:test :opencore-compose:assembleRelease :opencore-controls:assembleRelease :openbridge-api:test :openbridge-game:test :openbridge:test :openbridge:assembleRelease :openbridge-display:buildDynamicModule :openbridge-sensors:buildDynamicModule :openbridge-input:buildDynamicModule :openbridge-audio:buildDynamicModule :openbridge-camera:buildDynamicModule :sample:assembleDebug
python scripts/package_openbridge.py
python scripts/check_elf_16k.py opencore/build/outputs/aar/opencore-release.aar openbridge/build/outputs/aar/openbridge-release.aar <apk-or-runtime-dir>
```

### x86_64 performance checks

Use `-PopencoreDevX64Only=true` for an emulator-only core, OpenBridge and
sample. The older `-PopencoreDevX64=true` still adds x86_64 alongside the
production ABI. If both are given, the single-ABI option takes priority.

- Download slots refill on completion. `download_many` restores input order.
  Files and ranges draw from one semaphore per downloader family (eight
  permits by default). Each file waits for one permit and tries to reserve
  extras without waiting. Single transfers can discover the size from the
  first bounded GET. Unsized batches keep one stream per file.
- With more than two slots, batches of at least four files per slot start
  at half the budget, with a minimum of two files (four of eight by default).
  The scheduler samples completed bytes over at least two turns of the active
  queue and 120 ms. Cached prefixes are excluded. For responses averaging
  up to 32 KiB, the controller compares file completions per second to avoid
  mistaking a change in file sizes for a slower connection. Larger responses
  use aggregate byte throughput. A pressure signal halves the
  target, down to two files. A smaller configured limit always takes priority.
  Short batches can use all slots from the start.
- At 8 MiB and above the first range becomes real data. Files up to 32 MiB
  with a known size use 1 MiB ranges. Larger or unsized files use 2 MiB.
  At most four slices per file are active or waiting for an earlier slice.
  Tokio tasks validate identity encoding, byte bounds, total length and body
  size. A strong ETag is sent back in
  [If-Range](https://www.rfc-editor.org/rfc/rfc9110.html#section-13.1.5).
  A digest is required to split an untagged file or reuse an old prefix
  across concurrent requests. A broken slice gets one retry on a transport
  failure or a transient HTTP 408, 429 or 5xx response. A server-supplied
  `Retry-After` ends this source attempt without an immediate retry.
- A file starts with two lanes and tries up to four. Each trial measures
  received bytes across all active ranges, including incomplete responses.
  Hashing a saved prefix and opening the initial connection are excluded.
  The scheduler looks for a 12% throughput gain before retaining additional
  lanes. A retry or two sustained drops reduce the target. A cooldown
  prevents immediate reprobes. Workers already in flight finish before
  their permits are released. Only ordered writes advance host progress.
  The number of Tokio threads stays fixed.
- Only the ordered writer owns the file and incremental hashes. It recycles
  buffers, syncs the completed file and never creates sparse holes or shard
  files. Cancellation drops the task set. Only the contiguous prefix can be
  reused. A damaged prefix gets one fresh download. Equality of size alone
  never authorizes committing an existing partial file.
- The installer uses `download_batch` to keep only retryable requests. The
  manual benchmark includes the loopback server in its process-wide peak
  allocation measurement. Run each workload in isolation and compare medians.
  The repair profile compares planning 2,048 missing entries with and without
  reusing owned file metadata. Its first pair warms filesystem caches.
- The SDL clock and event timestamps share a monotonic origin. Check the
  frame rate before the first touch as well as after it. The native bridge
  merges adjacent motion only when the queue has at least 32 entries.
  The native GLFW/SDL consumers drain that FIFO using at most two contiguous
  copies under the existing queue mutex, preserving wrap, event order,
  merge boundaries and capacity. See the [native input queue host
  benchmark](benchmarks/input-queue-host.md) for burst timings and small
  input overhead observations; it is not a device/FPS benchmark.
  Window attachment wakes the render thread. An already attached main
  context observes the published scalar generation with one atomic load,
  without acquiring the surface mutex; a zero result rechecks the locked
  window predicate and takes the unchanged bounded condition-wait path.
  Window references, dimensions and EGL ownership remain unchanged; a
  detached window still permits quit processing every 100 ms. See the
  [surface generation host benchmark](benchmarks/surface-wait-host.md) for
  the isolated nanosecond-scale check and cold-path controls, not game FPS.
- The Compose surface observes the Android display. With `preferHighRefreshRate`
  enabled it requests the highest advertised rate for the current resolution.
  On API 30+ it uses [Surface.setFrameRate](https://developer.android.com/media/optimize/performance/frame-rate).
  API 29 gets a temporary window preference. The observed rate goes to the
  native display modes. EGL reapplies the game's swap interval on surface replacement.
- Run the packaged clock, input and display tests from the repository root. Set
  `ANDROID_NDK_HOME`, put `adb` on PATH and set `ANDROID_SERIAL` to the
  emulator serial shown by `adb devices`. The optional transfer runs require `cargo-ndk` and the
  `x86_64-linux-android` Rust target. The script does not install an app.

  ```sh
  python scripts/check_x64.py opencore/build/outputs/aar/opencore-release.aar --serial "$ANDROID_SERIAL" --transfer-runs 5
  ```

  The serial and parallel cases fetch the same 16 files of 4 KiB. A local server
  waits 100 ms before each response and counts simultaneous pending requests.
  Both runs use two Tokio workers. The first limits the batch to one file and the
  second uses the default concurrency. These results describe overlap across files.
  `single_stream` and `segmented` compare one 16 MiB file at one and four
  slots. The test server waits 3 ms per 64 KiB per request and checks peak
  concurrency. `shared_stream` and `shared_ranges` share that rate across all
  connections. `variable_link` introduces the shared bottleneck between
  6 and 18 MiB of a 32 MiB file. `[widths]` records the sampled target and
  contiguous MiB. `adaptive_assets` uses 64 paced files. `small_uniform` and
  `small_mixed` both download 192 files totaling 3 MiB at a fixed 20 ms
  response delay. Only their size distribution changes. `local_stream` and
  `local_ranges` use 64 MiB without artificial delays. These cases include
  SHA-256 verification and durable writes. Public CDN speeds vary.

- To measure presented FPS, first enter a world and let nearby chunks load.
  Keep the same view, graphics settings and display mode in both runs. Menus can
  have a separate limiter. On an emulator with BLAST SurfaceView timing records,
  run the following command with the package of the foreground app.

  ```sh
  python scripts/measure_x64_frames.py --serial "$ANDROID_SERIAL" --package "$APPLICATION_ID" --seconds 10
  ```

  The script samples SurfaceFlinger on the device, removes duplicate presentation
  timestamps and rejects non-overlapping histories. P95 and P99 use nearest
  ranks. The 1% low divides 1,000 by the mean duration in milliseconds of
  the slowest 1% of frame intervals, rounding the sample count up.
  An emulator's presented FPS
  describes its virtual display. A host monitor has its own refresh limit.
- To run the native tests manually, link `native/tests/sdl_clock.c`,
  `native/tests/input_burst.c` and `native/tests/display_rate.c` separately
  with the packaged `libopencore_sdl.so`, `libopencore_glfw.so` and `libopencore_bridge.so` using
  the NDK x86_64 Android compiler at API 29 or later. Run each executable on
  the emulator with those libraries in `LD_LIBRARY_PATH`. They check timer
  units, event order, button releases, net camera movement and fractional display rates.
