# opencore 1.0 Public API

The supported API includes `io.opencore.core` and the optional packages
`io.opencore.compose` and `io.opencore.multiplayer`.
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

## Optional multiplayer capability

Add `io.opencore:opencore-multiplayer-api:1.1.0` and import
`io.opencore.multiplayer.*`. Ordinary `OpenCore.launch` calls are unchanged.
There is no default network implementation or automatic loading of plugins.
Create the capability in the game process with a trusted `MultiplayerProvider`.

```kotlin
val rooms = core.multiplayer(provider)
val capabilities = rooms.inspect(config.versionId)
val game = rooms.createRoom(config, RoomRequest.Host(localAddress, uplinkMbps = 4))
// Wait until the player opens a world to LAN and confirms the local port.
game.room.publishLan(port)
val credential = game.room.invitation()?.export()
// The other device supplies its own config and local provider.
val guest = otherCore.multiplayer(otherProvider)
    .joinRoom(otherConfig, RoomRequest.Join(RoomInvitation(receivedBytes)))
val localPort = guest.room.status.value.localPort
```

Use `inspect(versionId, invitation)` for local compatibility checks before
starting a game. This does not open a room or check remote reachability.
Providers must validate invitations again at launch.
The suspending entry points accept an installed profile ID. The provider gets
the game version, loader ID and request, never the account or the launch config.
Only trusted provider code can supply local Java agents, system properties
and append-only bootstrap paths (`-Xbootclasspath/a:` with absolute Android JAR paths).
Do not copy JVM options from invitation content. A provider must roll back
partially opened resources if preparation fails. Preparation and launch failures
propagate to the caller. Provider-specific errors use `RoomException.problem`.

`MultiplayerHandle` also implements `LaunchHandle`. Observe `room.status` separately
from game state. A suggested LAN port requires user confirmation. READY means
the transport can accept a connection. The world might still be loading.
`optimizationReady` reports local readiness. Only `optimizedPeers` counts
connections with negotiated optimizations. Providers report cumulative bytes and sanitized
problems. A compatibility retry requires a new connection. Invitations contain
credentials (1 to 8192 bytes). Transfer them privately and keep them out of logs and preferences.
`room.close()` stops sharing without stopping the game. Exiting, killing or
crashing the game releases the room. Use process-owned resources for abrupt
process death. Keep an application-level reference during the launch handoff.
Opening a world to LAN can also expose the game's own port. Closing a provider
only stops the connections it manages.

Version 1.1 adds optional routing without changing the original provider or
request types. A `RoutedMultiplayerProvider` can select LAN, P2P with relay
fallback, or relay only. The host chooses the mode before launch. Request
explicit consent before P2P because it can expose the host's public IP and
request a temporary router mapping. The provider obtains any needed credentials
privately at publication. Guests open a checked invitation as before.

```kotlin
val rooms = core.multiplayer(provider, RoomMode.P2P)
val handle = rooms.createRoom(config, RoomRequest.Host("127.0.0.1"))
val route = (handle.room as? RoutedMultiplayerRoom)?.route
// After the player opens a world to LAN and confirms its port:
handle.room.publishLan(confirmedPort)
```

Observe `RoomRoute.stage` for setup and reconnects. Show `directPeers` and
`relayPeers` for the actual path of connected players. A listening socket or
successful probe only indicates readiness. `relayRttMs` measures the control
connection to the relay. Connection counts can include status queries.

For a local build, run `./gradlew :opencore-multiplayer-api:test
:opencore-multiplayer-api:assembleRelease`. Publish both `:opencore` and
`:opencore-multiplayer-api` to the same local Maven repository for a consuming app.

## Accounts and authentication

- `Account.Offline(name, id)` / `Account.offline(name)`
- `Account.Microsoft(id, name, accessToken, refreshToken, expiresAtEpochMs)`
- `Account.offlineUuid(name)` — vanilla `OfflinePlayer:<name>` UUID derivation
- `Auth.offline(name)` — synchronous offline account
- `Auth.microsoft(context)` / `Auth.refresh(account)` — Microsoft OAuth shape is
  reserved for hosts providing `microsoftClientId`; the OAuth flow is deferred
  in 1.0 and currently throws `UnsupportedOperationException`
- `Auth.listSaved()` / `save(account)` / `remove(account)`

Credential fields on `Account.Microsoft` are masked in `toString()` and must not
be logged by hosts.

## Installation

- `Installer.install(InstallRequest(mcVersion, loader, loaderVersion)): Flow<InstallEvent>`
  - `ModLoader`: `Fabric`, `Forge`, `NeoForge`; `loader = null` installs vanilla.
  - `mcVersion` supports Minecraft 1.20.1+; Java 17/21/25 is selected from the
    version metadata or MC version.
- `Installer.installModpack(mrpack): Flow<InstallEvent>` — installs the pack's
  base Minecraft version and loader (Fabric/Forge/NeoForge), then validates and
  applies the `.mrpack` files/overrides under the pack's `versionId` instance.
  File downloads require HTTPS Modrinth CDN URLs (`cdn.modrinth.com` /
  `cdn-raw.modrinth.com`), verify file size + SHA-1 + SHA-512, and skip files
  whose existing local copy already matches on reinstall.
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
  renderer (including `Renderer.Custom`, whose pack key is `renderer-<id>`),
  falling back through `MobileGlues -> GL4ES -> ANGLE -> Zink -> Turnip`
- `RuntimePacks.status: StateFlow<Map<PackId, PackState>>`
- `PackId`: `JRE_17`, `JRE_21`, `JRE_25`, `LWJGL_3_3`, `LWJGL_3_4`,
  `LWJGL_3_4_3` (Minecraft 26.3+ with `lwjgl-sdl`),
  `RENDERER_MOBILEGLUES`, `RENDERER_GL4ES`, `RENDERER_ANGLE`, `RENDERER_ZINK`,
  `RENDERER_TURNIP`, `OPENAL`, `SDL3`, `JNA`, `LIBJSOUND`
- `PackState`: `NotDownloaded`, `Downloading(downloadedBytes, totalBytes)`,
  `Ready(localPath)`, `Corrupted`

The core downloads into a SHA-256 CAS under `<filesDir>/runtime` and extracts
packs under `<filesDir>/runtime/extracted/<pack>/`. Runtime binaries are never
bundled in the AAR. No private mirror is hardcoded in the library; hosts inject
manifest URLs at runtime.

## Launching and rendering

- `Renderer`: `MobileGlues`, `Gl4es` (ships NG-GL4ES/Krypton Wrapper), `Angle`, `Zink`, `Turnip`,
  `Custom(id, metadata = null)`
  - `RendererMetadata`: optional `library` (OpenGL `.so` filename), `env`
    (extra environment variables), `abis` (supported ABIs such as
    `arm64-v8a` / `x86_64`), `minApi` / `maxApi`, `minLwjgl` / `maxLwjgl`.
    `Custom.metadata` overrides manifest metadata for the requested renderer;
    incompatible ABIs/API/LWJGL versions are skipped (and fall back when
    `allowRendererFallback` is enabled).
  - Custom renderer packs can be declared in `packs.json` with
    `"id": "renderer-<id>"` and a `"renderer": { "library": "...", "env": {...},
    "abis": [...], "minApi": 29, "minLwjgl": "3.3", "maxLwjgl": "3.4" }` block,
    or in the flat manifest with keys `renderer/<id>/<path>` (a single `.so` is
    inferred as the OpenGL library). Extraction writes `renderer-metadata.json`
    beside the pack so launch prep can validate it without reloading manifests.
- `LaunchConfig(account, versionId, renderer = Renderer.Angle, allowRendererFallback = true, jvmArgs = emptyList(), memoryMb = null, renderScale = 1.0f, gameDirectory = null, extraEnv = emptyMap(), optimizer = null)`
  - `allowRendererFallback = false` fails strictly on an unavailable renderer
    pack instead of substituting the next usable matrix entry.
  - `memoryMb = 2048` sets `-Xmx2048m` through the launch plan unless `jvmArgs`
    already contains an explicit `-Xmx` argument.
  - `renderScale = 0.75f` (clamped to `0.5..1.0`) renders into a scaled EGL
    buffer via `ANativeWindow_setBuffersGeometry` while SurfaceFlinger
    upscales to the physical surface; pointer coordinates are mapped into the
    scaled render space. Equivalent to
    `extraEnv = mapOf("OPENCORE_RENDER_SCALE" to "0.75")`; an explicit
    `renderScale < 1.0` overrides the environment entry.
  - `extraEnv = mapOf("OPENCORE_EGL_STATS" to "1")` enables opt-in frame pacing
    stats from the native EGL swap path (`opencore-egl: stats#...` every 300
    frames with avg/p95/min/max frame time and FPS). Leave unset for normal
    play to avoid timer overhead and log noise.
  - `optimizer = OptimizerConfig(...)` extracts the bundled
    `:opencore-optimizer` Java agent and appends `-javaagent:...` to the game
    JVM unless the host already added that agent to `jvmArgs`. Hosts that build
    their own command line can call `Optimizer.jvmArgs(context, config)`.
    `OptimizerConfig(headless = true, lwjglNoChecks = true, parallelism = null,
    verbose = false)`; `parallelism = null` picks a CPU-aware value, `0`
    disables tuning and `1..64` sets `ForkJoinPool.commonPool` explicitly.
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

## openbridge dynamic capability modules

Optional `:openbridge` artifact (`io.opencore:openbridge:1.0.0`), its pure-Java
API jar (`io.opencore:openbridge-api:1.0.0`), and dynamically downloaded module
artifacts let Minecraft mods use Android capabilities without shipping large
implementations in the APK.

- Host runtime (`io.opencore.openbridge.OpenBridgeRuntime`):
  - `initialize(context)` loads `libopenbridge.so` and installs the host provider.
  - `configureSources(vararg urls)` configures manifest mirrors in priority order.
  - `prepare(vararg capabilities)` fetches the manifest (24 h disk cache with
    stale fallback), verifies and caches each artifact as a read-only `0444`
    file under `<filesDir>/openbridge/modules/<id>/<version>/`, then loads dex
    modules with `DexClassLoader` and attaches them to the host.
  - `setPermissionRequester(PermissionRequester?)` routes runtime permission
    requests to the host Activity/UI.
  - `gameJvmArgs()` returns JVM arguments that install the openbridge Java agent
    (and expose the API jar to Fabric) in the game JVM. Append them to
    `LaunchConfig.jvmArgs` after calling `prepare` in the game process.
  - `isAvailable(capability)`, `loadedCapabilities()`, `loadedModules()`,
    `invalidateManifest()`, `shutdown()`.
- Mod API (`io.opencore.openbridge.OpenBridge`):
  - `isAvailable(capability)`
  - `displayInfo(): DisplayInfo`
  - `openSensors(listener, vararg types): SensorHandle`
  - `inputDevices(): List<InputDeviceInfo>`
  - `hasVibrator(): Boolean`
  - `vibrate(durationMs, amplitude)` (duration `1..60000`, amplitude `-1` default or `0..255`)
  - `requestPermissions(permissions, callback)` / `requestPermission(permission, callback)`
  - `openMicrophone(listener, sampleRate, channels): AudioHandle` — signed 16-bit
    little-endian PCM chunks; `sampleRate` `8000..192000`, `channels` `1` or `2`
  - `cameras(): List<CameraInfo>` — camera id, lens facing, flash availability
  - `takePhoto(cameraId, PhotoCallback)` — asynchronous JPEG capture;
    callback receives JPEG bytes, width, height, timestamp or `onError(code, message)`
  - `Permissions.RECORD_AUDIO` / `CAMERA` / location constants
  - `install/uninstall(BridgeProvider)` for tests or custom hosts.
  - Capability ids: `display`, `sensors`, `input`, `audio`, `camera`, `media`,
    `system` (current dynamic modules implement `display`, `sensors`, `input`,
    `audio`, `camera`).
  - The API jar is pure Java 8 with no Android imports. When openbridge is not
    present, `isAvailable` returns `false` and feature calls throw
    `BridgeException` (`NOT_AVAILABLE`, `MODULE_MISSING`, `DOWNLOAD_FAILED`,
    `INVALID_MANIFEST`, `LOAD_FAILED`, `DEVICE_UNSUPPORTED`,
    `PERMISSION_DENIED`).
- Module contract:
  - `BridgeModule.attach(ModuleHost)` / `detach()`.
  - `ModuleHost.platformContext()` (Android `Context` as `Object`),
    `registerHandler(capability, handler)` / `unregisterHandler(capability)`,
    and `requestPermissions(permissions, callback)`.
  - Capability handlers: `DisplayHandler.displayInfo()`,
    `SensorHandler.openSensors(listener, types...)`,
    `InputHandler.inputDevices()` / `hasVibrator()` / `vibrate(durationMs, amplitude)`,
    `AudioHandler.openMicrophone(listener, sampleRate, channels)`,
    `CameraHandler.cameraInfo()` / `takePhoto(cameraId, callback)`.
- Manifest format (`format = 1`, `api = 1`), served by the host mirror:
  ```json
  {
    "format": 1,
    "api": 1,
    "modules": [{
      "id": "display",
      "version": "1.0.0",
      "entry": "io.opencore.openbridge.display.DisplayModule",
      "capabilities": ["display"],
      "permissions": [],
      "artifacts": [{
        "kind": "dex",
        "path": "openbridge-display-1.0.0.jar",
        "sha256": "<64 lowercase hex>",
        "size": 1938
      }]
    }]
  }
  ```
  Artifact `kind` is `dex` (a jar containing `classes.dex`) or `native` (must
  declare `abi`). Paths are relative to the manifest URL, must be relative and
  traversal-free, and are checked for exact size and SHA-256 before loading.
- First-party dynamic modules (not bundled in the APK):
  | Module | Version | Size | Capability |
  |---|---|---|---|
  | `display` | `1.0.0` | `1,938` B | `display` — resolution, DPI, refresh rate, supported modes |
  | `sensors` | `1.1.0` | `4,021` B | `sensors` — accelerometer, gyroscope, magnetic field, rotation vector, gravity, linear acceleration, light, proximity, pressure |
  | `input` | `1.0.0` | `2,049` B | `input` — input device enumeration (keyboard/mouse/gamepad) + vibration |
  | `audio` | `1.0.0` | `3,810` B | `audio` — microphone PCM capture (16-bit little-endian) |
  | `camera` | `1.0.0` | `5,293` B | `camera` — camera enumeration + still JPEG capture via Camera2 |
  Build runtime dex jars with
  `./gradlew :openbridge-display:buildDynamicModule :openbridge-sensors:buildDynamicModule :openbridge-input:buildDynamicModule :openbridge-audio:buildDynamicModule :openbridge-camera:buildDynamicModule`
  (`<module>/build/outputs/openbridge/*.jar`), then generate a CDN-ready folder
  with `python scripts/package_openbridge.py` (writes `build/openbridge-dist/`).
  Sensors and display need no runtime permission; the `openbridge` AAR manifest
  declares the normal `VIBRATE` permission and the dangerous `RECORD_AUDIO` /
  `CAMERA` permissions for haptics/audio/camera. Microphone and camera capture
  require the host to register `setPermissionRequester` so mods can call
  `OpenBridge.requestPermissions(Permissions.RECORD_AUDIO / Permissions.CAMERA, ...)`;
  if not granted the operation fails with `PERMISSION_DENIED`. Location/media
  modules will follow the same permission-broker path.
- Verification note: the Fabric 1.21.8 client path was validated end-to-end on a
  native x86_64 emulator with an R8-minified host: a test mod observed
  `display=true sensors=true input=true audio=true camera=true`, `1080x1920 @
  60 Hz`, 9 input devices, received accelerometer samples, requested
  `RECORD_AUDIO` and `CAMERA` through sequential Android permission dialogs,
  captured 31 microphone PCM chunks (63,488 bytes over 2 s), enumerated 2 cameras
  (back `id=0` with flash, front `id=1`), and captured a 1280x720 JPEG (300,000
  bytes), then closed all handles. Forge/NeoForge module exposure still needs a
  regression pass.

## Events

`CoreEvent`: `Notice(message, severity)`, `MirrorFallback(failedSource, usingSource)`, `RuntimePackMissing(pack)`.
The core never shows UI; hosts observe `OpenCore.events` and render toasts/banners.
