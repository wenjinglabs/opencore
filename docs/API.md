# opencore 1.0 Public API

`io.opencore.core` and `io.opencore.compose` are the supported public API.
Starting with 1.0, the API follows semantic versioning: breaking signature or
behaviour changes require a major version bump; additive changes may land in
minor versions. `:opencore` remains a thin Kotlin/JNI shell over the Rust engine.

## Entry point

- `OpenCore.create(context, OpenCoreConfig(microsoftClientId = ...))`
- `OpenCore.installer: Installer`
- `OpenCore.auth: Auth`
- `OpenCore.runtimePacks: RuntimePacks`
- `OpenCore.events: SharedFlow<CoreEvent>`
- `OpenCore.launch(LaunchConfig): LaunchHandle`

`OpenCoreConfig.microsoftClientId` is optional and only needed when Microsoft
login is enabled by the host (the library never ships an OAuth client).

## Accounts and authentication

- `Account.Offline(name, id)` / `Account.offline(name)`
- `Account.Microsoft(id, name, accessToken, refreshToken, expiresAtEpochMs)`
- `Account.offlineUuid(name)` — vanilla `OfflinePlayer:<name>` UUID derivation
- `Auth.offline(name)` — synchronous offline account
- `Auth.microsoft(context)` / `Auth.refresh(account)` — Microsoft OAuth shape is
  reserved for hosts providing `microsoftClientId`; the OAuth flow is deferred
  in 1.0 (ADR-11) and currently throws `UnsupportedOperationException`
- `Auth.listSaved()` / `save(account)` / `remove(account)`

Credential fields on `Account.Microsoft` are masked in `toString()` and must not
be logged by hosts.

## Installation

- `Installer.install(InstallRequest(mcVersion, loader, loaderVersion)): Flow<InstallEvent>`
  - `ModLoader`: `Fabric`, `Forge`, `NeoForge`; `loader = null` installs vanilla.
  - `mcVersion` supports Minecraft 1.20.1+; Java 17/21/25 is selected from the
    version metadata or MC version.
- `Installer.installModpack(mrpack): Flow<InstallEvent>` — installs the pack's
  base Minecraft version and loader (Fabric/Forge/NeoForge), then verifies and
  applies the `.mrpack` files/overrides under the pack's `versionId` instance.
- `Installer.listInstalled(): List<InstalledVersion>`
- `Installer.remove(versionId)`
- `InstallEvent`: `Progress(phase, currentFile, downloadedBytes, totalBytes)`,
  `Completed(versionId)`, `Failed(cause, retriable)`

Collecting the flow starts the install; cancelling the collector cancels it and
retained partial downloads resume on retry. Forge/NeoForge client processors
run in the isolated `:opencore_processor` process.

## Runtime packs

- `RuntimePacks.configureSources(vararg urls)` — host mirrors in priority order
- `RuntimePacks.prefetch(pack)` — no-op once `PackState.Ready`
- `RuntimePacks.prefetchAll(packs)` — batch prepare: loads the runtime manifest
  once, verifies shared blobs once, downloads missing blobs concurrently with
  bounded concurrency, and reports per-pack failures through `status` without
  throwing
- `RuntimePacks.prefetchRenderer(preferred): Renderer?` — ensures the preferred
  renderer, falling back through `MobileGlues -> GL4ES -> ANGLE -> Zink -> Turnip`
- `RuntimePacks.status: StateFlow<Map<PackId, PackState>>`
- `PackId`: `JRE_17`, `JRE_21`, `JRE_25`, `LWJGL_3_3`, `LWJGL_3_4`,
  `RENDERER_MOBILEGLUES`, `RENDERER_GL4ES`, `RENDERER_ANGLE`, `RENDERER_ZINK`,
  `RENDERER_TURNIP`, `OPENAL`, `SDL3`, `JNA`, `LIBJSOUND`
- `PackState`: `NotDownloaded`, `Downloading(downloadedBytes, totalBytes)`,
  `Ready(localPath)`, `Corrupted`

The core downloads into a SHA-256 CAS under `<filesDir>/runtime` and extracts
packs under `<filesDir>/runtime/extracted/<pack>/`. Runtime binaries are never
bundled in the AAR. No private mirror is hardcoded in the library; hosts inject
manifest URLs at runtime.

## Launching and rendering

- `Renderer`: `MobileGlues`, `Gl4es`, `Angle`, `Zink`, `Turnip`, `Custom(id)`
- `LaunchConfig(account, versionId, renderer = Renderer.Angle, allowRendererFallback = true, jvmArgs = emptyList(), gameDirectory = null, extraEnv = emptyMap())`
  - `allowRendererFallback = false` fails strictly on an unavailable renderer
    pack instead of substituting the next usable matrix entry.
  - Startup recommendation for hosts whose jars are locally trusted and
    SHA-verified: pass `jvmArgs = listOf("-XX:+UnlockDiagnosticVMOptions",
    "-XX:-BytecodeVerificationRemote")`. It skips remote bytecode verification
    of classpath jars and measurably shortens Fabric/Minecraft class-loading
    startup; unknown flags are ignored by `JNI_CreateJavaVM` on newer JREs.
- `LaunchHandle`: `state: StateFlow<LaunchState>`, `logs: SharedFlow<String>`,
  `attachSurface(surface?)`, `requestExit()`, `kill()`. The game JVM is embedded
  in the hosting process; `requestExit()`/`kill()` end that process, so hosts
  that must survive the game should run its activity in a dedicated Android
  process (e.g. `android:process=":game"`).
- `LaunchState`: `PreparingRuntime`, `Launching`, `GameRunning`,
  `Crashed(logTail)`, `Exited(exitCode)`

Optional `:opencore-compose` artifact:

- `MinecraftSurface(handle, modifier, avoidBottomGestureBar = true)` — provides
  the `SurfaceView` and forwards touch, keyboard, Unicode char, and pointer
  events to the native bridge.
- `enableCutoutFullscreen(activity)` — edge-to-edge cutout fullscreen helper.

Optional `:opencore-controls` artifact (hosts can use it independently of
`:opencore-compose`):

- `io.opencore.controls.GameControlsOverlay(modifier, initiallyVisible = true)`
  — on-screen touch controls (WASD, sprint/sneak/jump, mine/use mouse buttons,
  inventory, Escape, chat) plus an IME text bar forwarding committed input to
  the game. Stack it after `MinecraftSurface` in a `Box`.
- Compatibility: the old `io.opencore.compose.GameControlsOverlay` remains as a
  deprecated forwarding alias in `:opencore-compose` for 1.x; new code should
  import `io.opencore.controls.GameControlsOverlay` and depend on
  `io.opencore:opencore-controls`.

## Events

`CoreEvent`: `Notice(message, severity)`, `MirrorFallback(failedSource, usingSource)`, `RuntimePackMissing(pack)`.
The core never shows UI; hosts observe `OpenCore.events` and render toasts/banners.
