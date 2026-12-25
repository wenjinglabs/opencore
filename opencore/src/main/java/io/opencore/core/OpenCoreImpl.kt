package io.opencore.core

import android.content.Context
import android.os.Build
import android.view.Surface
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

internal class OpenCoreImpl(
    private val context: Context,
    config: OpenCoreConfig,
) : OpenCore {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val eventBus = MutableSharedFlow<CoreEvent>(extraBufferCapacity = 32)
    override val events: SharedFlow<CoreEvent> = eventBus.asSharedFlow()
    override val auth: Auth = AuthImpl(config)
    override val installer: Installer = InstallerImpl(context)
    override val runtimePacks: RuntimePacks = RuntimePacksImpl(context, eventBus)

    override fun launch(config: LaunchConfig): LaunchHandle =
        LaunchHandleImpl(context, scope, config)

    override fun toString(): String = "OpenCore ${Native.nativeVersion()}"

    internal fun close() = scope.cancel()
}

private class AuthImpl(private val config: OpenCoreConfig) : Auth {
    private var saved: List<Account> = emptyList()

    override fun offline(name: String): Account.Offline = Account.offline(name)

    override suspend fun microsoft(context: Context): Account.Microsoft {
        if (config.microsoftClientId.isNullOrBlank()) {
            throw IllegalStateException("microsoftClientId is not configured (ADR-11)")
        }
        throw UnsupportedOperationException("Microsoft login is deferred (ADR-11)")
    }

    override suspend fun refresh(account: Account.Microsoft): Account.Microsoft {
        if (account.expiresAtEpochMs > System.currentTimeMillis()) return account
        throw UnsupportedOperationException("Microsoft token refresh is deferred (ADR-11)")
    }

    override fun listSaved(): List<Account> = saved

    override suspend fun save(account: Account) {
        saved = saved.filterNot { it.id == account.id } + account
    }

    override suspend fun remove(account: Account) {
        saved = saved.filterNot { it.id == account.id }
    }
}

private class InstallerImpl(private val context: Context) : Installer {
    private val root: String get() = context.filesDir.absolutePath

    override fun install(request: InstallRequest): Flow<InstallEvent> = flow {
        emit(InstallEvent.Progress(InstallEvent.Phase.MANIFEST, null, 0, null))
        try {
            val loader = when (request.loader) {
                null -> null
                ModLoader.Fabric -> "fabric"
                ModLoader.Forge -> "forge"
                ModLoader.NeoForge -> "neoforge"
            }
            val payload = Json.obj(
                listOf(
                    "root" to Json.str(root),
                    "mcVersion" to Json.str(request.mcVersion),
                    "loader" to (loader?.let(Json::str) ?: "null"),
                    "loaderVersion" to (request.loaderVersion?.let(Json::str) ?: "null"),
                )
            )
            emit(InstallEvent.Progress(InstallEvent.Phase.LIBRARIES, null, 0, null))
            val prepared = withContext(Dispatchers.IO) { Native.nativePrepareInstall(payload) }
            var idx = 0
            fun next(): String = prepared.getOrElse(idx++) { error("truncated prepared install") }
            val versionId = next()
            val instanceDir = next()
            val javaBinary = next()
            val workingDir = next()
            val processorCount = next().toInt()
            if (processorCount > 0) {
                val processors = List(processorCount) {
                    val mainClass = next()
                    val cp = Array(next().toInt()) { next() }
                    val args = Array(next().toInt()) { next() }
                    ProcessorService.ProcessorSpec(mainClass, cp, args)
                }
                emit(InstallEvent.Progress(InstallEvent.Phase.MOD_LOADER, "processors ($processorCount)", 0, null))
                ProcessorService.runInIsolatedProcess(context, javaBinary, workingDir, processors)
                emit(InstallEvent.Progress(InstallEvent.Phase.VERIFY, null, 0, null))
                withContext(Dispatchers.IO) { Native.nativeFinalizeInstall(instanceDir) }
            } else {
                emit(InstallEvent.Progress(InstallEvent.Phase.VERIFY, null, 0, null))
            }
            emit(InstallEvent.Completed(versionId))
        } catch (error: Throwable) {
            if (error is CancellationException) throw error
            emit(InstallEvent.Failed(error, retriable = false))
        }
    }

    override fun installModpack(mrpack: File): Flow<InstallEvent> = flow {
        emit(InstallEvent.Progress(InstallEvent.Phase.MODPACK, mrpack.name, 0, null))
        try {
            val prepared = withContext(Dispatchers.IO) {
                Native.nativePrepareMrpackInstall(mrpack.absolutePath, root)
            }
            var index = 0
            fun next(): String = prepared.getOrElse(index++) { error("truncated prepared mrpack install") }
            val versionId = next()
            val instanceDir = next()
            val javaBinary = next()
            val workingDir = next()
            val processorCount = next().toInt()
            if (processorCount > 0) {
                val processors = List(processorCount) {
                    val mainClass = next()
                    val cp = Array(next().toInt()) { next() }
                    val args = Array(next().toInt()) { next() }
                    ProcessorService.ProcessorSpec(mainClass, cp, args)
                }
                emit(InstallEvent.Progress(InstallEvent.Phase.MOD_LOADER, "processors ($processorCount)", 0, null))
                ProcessorService.runInIsolatedProcess(context, javaBinary, workingDir, processors)
                emit(InstallEvent.Progress(InstallEvent.Phase.VERIFY, null, 0, null))
                withContext(Dispatchers.IO) { Native.nativeFinalizeInstall(instanceDir) }
            }
            emit(InstallEvent.Completed(versionId))
        } catch (error: Throwable) {
            if (error is CancellationException) throw error
            emit(InstallEvent.Failed(error, retriable = false))
        }
    }

    override fun listInstalled(): List<InstalledVersion> =
        Native.nativeScanInstances(root).mapNotNull { record ->
            val parts = record.split('\u001f')
            if (parts.size < 6) return@mapNotNull null
            val loader = when (parts[3]) {
                "fabric" -> ModLoader.Fabric
                "forge" -> ModLoader.Forge
                "neoforge" -> ModLoader.NeoForge
                else -> null
            }
            InstalledVersion(parts[0], parts[2], loader, File(parts[5]))
        }

    override fun remove(versionId: String) {
        if (versionId.isEmpty() || versionId == ".." || versionId.contains('/') || versionId.contains('\\')) return
        File(root, "instances/$versionId").deleteRecursively()
    }
}

private class RuntimePacksImpl(
    private val context: Context,
    private val events: MutableSharedFlow<CoreEvent>,
) : RuntimePacks {
    private val state: MutableStateFlow<Map<RuntimePacks.PackId, RuntimePacks.PackState>> =
        MutableStateFlow(
            RuntimePacks.PackId.entries.associateWith { RuntimePacks.PackState.NotDownloaded }
        )
    override val status: StateFlow<Map<RuntimePacks.PackId, RuntimePacks.PackState>> =
        state.asStateFlow()

    @Volatile
    private var sources: List<String> = emptyList()

    override fun configureSources(vararg urls: String) {
        sources = urls.toList()
    }

    override suspend fun prefetch(pack: RuntimePacks.PackId) {
        if (state.value[pack] is RuntimePacks.PackState.Ready) return
        val runtimeRoot = File(context.filesDir, "runtime")
        state.value = state.value + (pack to RuntimePacks.PackState.Downloading(0, null))
        try {
            val status = withContext(Dispatchers.IO) {
                Native.nativeEnsureRuntimePack(
                    runtimeRoot.absolutePath,
                    packKey(pack),
                    File(runtimeRoot, "packs.json").absolutePath,
                    sources.joinToString("\n"),
                )
            }
            val extractedPath = status.split('|', limit = 5).getOrNull(4)
                ?.takeIf { it.isNotBlank() }
                ?: File(runtimeRoot, "extracted/${packKey(pack)}").absolutePath
            state.value = state.value + (pack to RuntimePacks.PackState.Ready(extractedPath))
        } catch (error: Throwable) {
            if (error is CancellationException) throw error
            state.value = state.value + (pack to RuntimePacks.PackState.NotDownloaded)
            events.emit(CoreEvent.RuntimePackMissing(pack))
        }
    }

    override suspend fun prefetchAll(packs: List<RuntimePacks.PackId>) {
        val pending = packs.distinct().filter { state.value[it] !is RuntimePacks.PackState.Ready }
        if (pending.isEmpty()) return
        val runtimeRoot = File(context.filesDir, "runtime")
        state.value = state.value + pending.associateWith {
            RuntimePacks.PackState.Downloading(0, null)
        }
        try {
            val response = withContext(Dispatchers.IO) {
                Native.nativeEnsureRuntimePacks(
                    runtimeRoot.absolutePath,
                    pending.joinToString("\n") { packKey(it) },
                    File(runtimeRoot, "packs.json").absolutePath,
                    sources.joinToString("\n"),
                )
            }
            val byKey = response.lineSequence()
                .filter { it.isNotBlank() }
                .associate { line -> line.substringBefore('|') to line.split('|', limit = 7) }
            var next = state.value
            for (pack in pending) {
                val fields = byKey[packKey(pack)]
                if (fields != null && fields.size >= 7 && fields[1] == "ok") {
                    val extractedPath = fields[6].takeIf { it.isNotBlank() }
                        ?: File(runtimeRoot, "extracted/${packKey(pack)}").absolutePath
                    next = next + (pack to RuntimePacks.PackState.Ready(extractedPath))
                } else {
                    next = next + (pack to RuntimePacks.PackState.NotDownloaded)
                    events.emit(CoreEvent.RuntimePackMissing(pack))
                }
            }
            state.value = next
        } catch (error: Throwable) {
            if (error is CancellationException) throw error
            state.value = state.value + pending.associateWith {
                RuntimePacks.PackState.NotDownloaded
            }
            for (pack in pending) events.emit(CoreEvent.RuntimePackMissing(pack))
        }
    }

    override suspend fun prefetchRenderer(preferred: Renderer): Renderer? {
        val candidates = listOf(
            preferred,
            Renderer.MobileGlues,
            Renderer.Gl4es,
            Renderer.Angle,
            Renderer.Zink,
            Renderer.Turnip,
        ).distinct()
        for (renderer in candidates) {
            val pack = rendererPackId(renderer)
            if (pack != null) {
                if (state.value[pack] is RuntimePacks.PackState.Ready) return renderer
                prefetch(pack)
                if (state.value[pack] is RuntimePacks.PackState.Ready) return renderer
                continue
            }
            val key = rendererPackKey(renderer) ?: continue
            if (ensureCustomRendererPack(key)) return renderer
        }
        return null
    }

    private fun rendererPackId(renderer: Renderer): RuntimePacks.PackId? = when (renderer) {
        Renderer.MobileGlues -> RuntimePacks.PackId.RENDERER_MOBILEGLUES
        Renderer.Gl4es -> RuntimePacks.PackId.RENDERER_GL4ES
        Renderer.Angle -> RuntimePacks.PackId.RENDERER_ANGLE
        Renderer.Zink -> RuntimePacks.PackId.RENDERER_ZINK
        Renderer.Turnip -> RuntimePacks.PackId.RENDERER_TURNIP
        is Renderer.Custom -> null
    }

    private fun rendererPackKey(renderer: Renderer): String? = when (renderer) {
        is Renderer.Custom -> renderer.id.trim()
            .takeIf { id ->
                id.isNotEmpty() && id.length <= 48 &&
                    id.none { ch -> !(ch.isLetterOrDigit() || ch == '-' || ch == '_' || ch == '.') }
            }
            ?.let { "renderer-$it" }
        else -> rendererPackId(renderer)?.let(::packKey)
    }

    private suspend fun ensureCustomRendererPack(key: String): Boolean {
        val runtimeRoot = File(context.filesDir, "runtime")
        return try {
            withContext(Dispatchers.IO) {
                Native.nativeEnsureRuntimePack(
                    runtimeRoot.absolutePath,
                    key,
                    File(runtimeRoot, "packs.json").absolutePath,
                    sources.joinToString("\n"),
                )
            }
            true
        } catch (error: Throwable) {
            if (error is CancellationException) throw error
            false
        }
    }

    private fun packKey(pack: RuntimePacks.PackId): String = when (pack) {
        RuntimePacks.PackId.JRE_17 -> "jre-17"
        RuntimePacks.PackId.JRE_21 -> "jre-21"
        RuntimePacks.PackId.JRE_25 -> "jre-25"
        RuntimePacks.PackId.LWJGL_3_3 -> "lwjgl-3.3"
        RuntimePacks.PackId.LWJGL_3_4 -> "lwjgl-3.4"
        RuntimePacks.PackId.LWJGL_3_4_3 -> "lwjgl-3.4.3"
        RuntimePacks.PackId.RENDERER_MOBILEGLUES -> "renderer-mobileglues"
        RuntimePacks.PackId.RENDERER_ZINK -> "renderer-zink"
        RuntimePacks.PackId.RENDERER_ANGLE -> "renderer-angle"
        RuntimePacks.PackId.RENDERER_TURNIP -> "renderer-turnip"
        RuntimePacks.PackId.RENDERER_GL4ES -> "renderer-gl4es"
        RuntimePacks.PackId.OPENAL -> "openal"
        RuntimePacks.PackId.SDL3 -> "sdl3"
        RuntimePacks.PackId.JNA -> "jna"
        RuntimePacks.PackId.LIBJSOUND -> "libjsound"
    }
}

private data class DecodedPlan(
    val javaBinary: String,
    val mainClass: String,
    val workingDirectory: String,
    val jvmArgs: List<String>,
    val gameArgs: List<String>,
    val env: List<String>,
)

private fun rendererMetadataJson(metadata: RendererMetadata?): String {
    if (metadata == null) return "null"
    val entries = mutableListOf<Pair<String, String>>()
    metadata.library?.let { entries += "library" to Json.str(it) }
    if (metadata.env.isNotEmpty()) {
        entries += "env" to Json.obj(metadata.env.map { (key, value) -> key to Json.str(value) })
    }
    if (metadata.abis.isNotEmpty()) entries += "abis" to Json.array(metadata.abis)
    metadata.minApi?.let { entries += "minApi" to it.toString() }
    metadata.maxApi?.let { entries += "maxApi" to it.toString() }
    metadata.minLwjgl?.let { entries += "minLwjgl" to Json.str(it) }
    metadata.maxLwjgl?.let { entries += "maxLwjgl" to Json.str(it) }
    return Json.obj(entries)
}

private class LaunchHandleImpl(
    private val context: Context,
    scope: CoroutineScope,
    private val config: LaunchConfig,
) : LaunchHandle {
    private val stateFlow = MutableStateFlow<LaunchState>(LaunchState.PreparingRuntime)
    private val logFlow = MutableSharedFlow<String>(extraBufferCapacity = 128)
    private val closed = AtomicBoolean(false)
    override val state: StateFlow<LaunchState> = stateFlow.asStateFlow()
    override val logs: SharedFlow<String> = logFlow.asSharedFlow()

    init {
        scope.launch { run() }
    }

    override fun attachSurface(surface: Surface?) {
        val attached = Native.nativeAttachSurface(surface, 0, 0)
        logFlow.tryEmit(if (attached) "surface attached" else "surface detached")
    }

    override fun requestExit() {
        if (closed.compareAndSet(false, true)) {
            logFlow.tryEmit("exit requested")
            Native.nativeRequestExitJvm()
        }
    }

    override fun kill() {
        if (closed.compareAndSet(false, true)) {
            logFlow.tryEmit("kill requested")
            stateFlow.value = LaunchState.Crashed("killed by host")
            Native.nativeKillJvm()
        }
    }

    private suspend fun run() {
        try {
            val account = config.account
            val rendererKey = when (val r = config.renderer) {
                Renderer.Gl4es -> "gl4es"
                Renderer.MobileGlues -> "mobileglues"
                Renderer.Angle -> "angle"
                Renderer.Zink -> "zink"
                Renderer.Turnip -> "turnip"
                is Renderer.Custom -> r.id
            }
            val optimizerRequested = (config.renderer as? Renderer.Custom)?.metadata
            val extraJvmArgs = mergeOptimizerAndHostArgs(config, context)
            val renderScale = config.renderScale.takeIf { it.isFinite() }?.coerceIn(0.5f, 1f) ?: 1f
            val launchEnv = if (renderScale < 1f) {
                config.extraEnv + ("OPENCORE_RENDER_SCALE" to renderScale.toString())
            } else {
                config.extraEnv
            }
            val request = Json.obj(
                listOf(
                    "root" to Json.str(context.filesDir.absolutePath),
                    "versionId" to Json.str(config.versionId),
                    "account" to Json.obj(
                        listOf(
                            "username" to Json.str(account.name),
                            "uuid" to Json.str(account.id),
                            "accessToken" to Json.str(if (account is Account.Microsoft) account.accessToken else "0"),
                            "accountType" to Json.str(if (account is Account.Microsoft) "msa" else "legacy"),
                        )
                    ),
                    "nativeLibraryDir" to Json.str(context.applicationInfo.nativeLibraryDir),
                    "renderer" to Json.str(rendererKey),
                    "rendererMetadata" to rendererMetadataJson(optimizerRequested),
                    "platformAbi" to Json.str(Build.SUPPORTED_ABIS.firstOrNull() ?: ""),
                    "androidApi" to Build.VERSION.SDK_INT.toString(),
                    "allowRendererFallback" to (if (config.allowRendererFallback) "true" else "false"),
                    "extraJvmArgs" to Json.array(extraJvmArgs),
                    "extraGameArgs" to "[]",
                    "extraEnv" to Json.obj(launchEnv.map { (key, value) -> key to Json.str(value) }),
                    "memoryMb" to (config.memoryMb?.takeIf { it > 0 }?.toString() ?: "null"),
                    "resolution" to "null",
                )
            )
            val plan = decodePlan(Native.nativePrepareLaunch(request))
            logFlow.tryEmit("launch plan compiled")
            val renderThreadTuned = AtomicBoolean(false)
            Native.logSink = { line ->
                logFlow.tryEmit(line)
                if (config.optimizer?.boostRenderThread == true &&
                    !renderThreadTuned.get() &&
                    line.contains("Backend library: LWJGL")
                ) {
                    renderThreadTuned.set(true)
                    Native.nativeTuneRenderThread()
                }
                if (stateFlow.value == LaunchState.Launching &&
                    (line.contains("Backend library: LWJGL") || line.contains("OpenAL initialized"))
                ) {
                    stateFlow.value = LaunchState.GameRunning
                }
            }
            if (closed.get()) {
                stateFlow.value = LaunchState.Exited(0)
                return
            }
            stateFlow.value = LaunchState.Launching
            val exitCode = withContext(Dispatchers.IO) {
                Native.nativeLaunchJvm(
                    plan.javaBinary,
                    plan.jvmArgs.toTypedArray(),
                    plan.mainClass,
                    plan.gameArgs.toTypedArray(),
                    plan.env.toTypedArray(),
                    plan.workingDirectory,
                )
            }
            stateFlow.value = if (exitCode == 0) LaunchState.Exited(exitCode) else LaunchState.Crashed("JVM exited with code $exitCode")
            logFlow.tryEmit("jvm exited: $exitCode")
        } catch (error: Throwable) {
            if (error is CancellationException) throw error
            logFlow.tryEmit("launch failed: ${error.message}")
            stateFlow.value = LaunchState.Crashed(error.message)
        }
    }

    private fun mergeOptimizerAndHostArgs(config: LaunchConfig, context: Context): List<String> {
        val optimizer = config.optimizer ?: return config.jvmArgs
        val host = config.jvmArgs
        if (host.any { it.startsWith("-javaagent:") && it.contains("opencore-optimizer") }) {
            return host
        }
        val filtered = Optimizer.jvmArgs(context, optimizer).filterNot { arg ->
            if (arg.startsWith("-javaagent:")) {
                return@filterNot false
            }
            val key = arg.substringBefore('=')
            host.any { existing ->
                if (key.startsWith("-XX:+Use") && key.endsWith("GC")) {
                    existing.startsWith("-XX:+Use") && existing.endsWith("GC")
                } else {
                    existing == key || existing.startsWith("$key=")
                }
            }
        }
        return filtered + host
    }

    private fun decodePlan(values: Array<String>): DecodedPlan {
        var index = 0
        fun next(): String = values.getOrElse(index++) { error("truncated launch plan") }
        val javaBinary = next()
        val mainClass = next()
        next() // classpath argument is embedded in jvmArgs via ${classpath}
        val workingDirectory = next()
        val jvmArgs = List(next().toInt()) { next() }
        val gameArgs = List(next().toInt()) { next() }
        val env = List(next().toInt()) { next() }
        return DecodedPlan(javaBinary, mainClass, workingDirectory, jvmArgs, gameArgs, env)
    }
}
