package io.opencore.core

import android.content.Context
import android.os.Build
import android.view.Surface
import java.io.File
import java.io.IOException
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.SimpleFileVisitor
import java.nio.file.FileVisitResult
import java.nio.file.attribute.BasicFileAttributes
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
import kotlinx.coroutines.flow.channelFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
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
    private val packs = RuntimePacksImpl(context, eventBus)
    override val installer: Installer = InstallerImpl(context, packs)
    override val runtimePacks: RuntimePacks = packs

    override fun launch(config: LaunchConfig): LaunchHandle =
        LaunchHandleImpl(context, scope, config, packs, eventBus)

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

private class InstallerImpl(private val context: Context, private val packs: RuntimePacksImpl) : Installer {
    private val root: String get() = context.filesDir.absolutePath
    private val installs = Mutex()

    override fun install(request: InstallRequest): Flow<InstallEvent> = prepare(
        Json.obj(listOf(
            "root" to Json.str(root),
            "mcVersion" to Json.str(request.mcVersion),
            "loader" to (request.loader?.id?.let(Json::str) ?: "null"),
            "loaderVersion" to (request.loaderVersion?.let(Json::str) ?: "null"),
        )),
        null,
    )

    override fun installModpack(mrpack: File): Flow<InstallEvent> = prepare("", mrpack)

    override fun installModpack(mrpack: File, instanceId: String): Flow<InstallEvent> {
        require(instanceId.isNotBlank())
        return prepare(instanceId, mrpack)
    }

    private fun prepare(payload: String, archive: File?): Flow<InstallEvent> = channelFlow {
        val phase = if (archive == null) InstallEvent.Phase.LIBRARIES else InstallEvent.Phase.MODPACK
        if (archive == null) send(InstallEvent.Progress(InstallEvent.Phase.MANIFEST, null, 0, null))
        send(InstallEvent.Progress(phase, archive?.name, 0, null))
        var bytes = 0L
        try {
            val version = installs.withLock {
                val prepared = packs.io.withLock {
                    withContext(Dispatchers.IO) {
                        Native.nativePrepareSession(root, payload, archive?.absolutePath.orEmpty(), packs.sources) { count ->
                            if (count != bytes) {
                                bytes = count
                                trySend(InstallEvent.Progress(phase, archive?.name, bytes, null))
                            }
                            isActive
                        }
                    }
                }
                val data = NativeValues(prepared)
                val versionId = data.next()
                val instanceDir = data.next()
                val javaBinary = data.next()
                val workingDir = data.next()
                val processorCount = data.next().toInt()
                val processors = List(processorCount) {
                    ProcessorService.ProcessorSpec(data.next(), data.array(), data.array())
                }
                if (processors.isNotEmpty()) {
                    send(InstallEvent.Progress(InstallEvent.Phase.MOD_LOADER, "processors ($processorCount)", bytes, null))
                    ProcessorService.runInIsolatedProcess(context, javaBinary, workingDir, processors)
                }
                send(InstallEvent.Progress(InstallEvent.Phase.VERIFY, null, bytes, null))
                if (processors.isNotEmpty()) withContext(Dispatchers.IO) { Native.nativeFinalizeInstall(instanceDir) }
                versionId
            }
            send(InstallEvent.Completed(version))
        } catch (error: Exception) {
            if (error is CancellationException) throw error
            send(InstallEvent.Failed(error, retriable = error is IOException))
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

    override fun remove(versionId: String) = removeInstance(File(root), versionId)
}

internal fun removeInstance(root: File, versionId: String) {
    if (versionId.isBlank() || versionId == "." || versionId == ".." ||
        versionId.any { it in "/\\:" || it.isISOControl() }) return
    val parent = root.toPath().resolve("instances")
    val target = parent.resolve(versionId)
    if (Files.isSymbolicLink(parent) || Files.isSymbolicLink(target) || !Files.isDirectory(target)) return
    // walkFileTree does not follow links inside a game directory.
    Files.walkFileTree(target, object : SimpleFileVisitor<Path>() {
        override fun visitFile(file: Path, attrs: BasicFileAttributes): FileVisitResult {
            Files.delete(file)
            return FileVisitResult.CONTINUE
        }
        override fun postVisitDirectory(dir: Path, exc: IOException?): FileVisitResult {
            if (exc != null) throw exc
            Files.delete(dir)
            return FileVisitResult.CONTINUE
        }
    })
    val store = root.toPath().resolve("opencore")
    val repair = store.resolve("repair")
    if (!Files.isSymbolicLink(store) && !Files.isSymbolicLink(repair)) {
        Files.deleteIfExists(repair.resolve("$versionId.json"))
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

    val io = GameHealth.io
    @Volatile var sources = ""
        private set

    @Synchronized
    override fun configureSources(vararg urls: String) {
        val updated = urls.map { it.trim() }.filter { it.isNotEmpty() }.joinToString("\n")
        if (sources == updated) return
        sources = updated
        state.value = RuntimePacks.PackId.entries.associateWith { RuntimePacks.PackState.NotDownloaded }
    }

    override suspend fun prefetch(pack: RuntimePacks.PackId) = prefetchAll(listOf(pack))

    // Recheck the extraction index even for Ready packs. A previous request may
    // have raced a source change, so only publish results for its own sources.
    override suspend fun prefetchAll(packs: List<RuntimePacks.PackId>) {
        val pending = packs.distinct()
        if (pending.isEmpty()) return
        val missing = io.withLock {
            val source = synchronized(this) {
                state.value = state.value + pending.associateWith { RuntimePacks.PackState.Downloading(0, null) }
                sources
            }
            val root = File(context.filesDir, "runtime")
            val updates = pending.associateWith<RuntimePacks.PackId, RuntimePacks.PackState> {
                RuntimePacks.PackState.NotDownloaded
            }.toMutableMap()
            try {
                val response = withContext(Dispatchers.IO) {
                    Native.nativeEnsureRuntimePacks(
                        root.absolutePath, pending.joinToString("\n") { it.key },
                        File(root, "packs.json").absolutePath, source,
                    )
                }
                val byKey = response.lineSequence().associate { it.substringBefore('|') to it.split('|', limit = 7) }
                for (pack in pending) {
                    val fields = byKey[pack.key] ?: continue
                    if (fields.size == 7 && fields[1] == "ok" && fields[6].isNotBlank()) {
                        updates[pack] = RuntimePacks.PackState.Ready(fields[6])
                    }
                }
            } catch (error: Exception) {
                if (error is CancellationException) throw error
            } finally {
                synchronized(this) {
                    if (source == sources) state.value = state.value + updates
                }
            }
            if (source != sources) emptyList() else pending.filter { updates[it] !is RuntimePacks.PackState.Ready }
        }
        for (pack in missing) events.emit(CoreEvent.RuntimePackMissing(pack))
    }

    override suspend fun prefetchRenderer(preferred: Renderer): Renderer? {
        val candidates = listOf(
            preferred, Renderer.MobileGlues, Renderer.Gl4es, Renderer.Angle, Renderer.Zink, Renderer.Turnip,
        )
        for (renderer in candidates.distinct()) {
            if (renderer is Renderer.Custom) {
                val id = renderer.id.trim()
                if (id.length !in 1..48 || !id.all { it.isLetterOrDigit() || it in "-_." }) continue
                if (io.withLock { ensureCustomRendererPack("renderer-$id") }) return renderer
            } else {
                val pack = RuntimePacks.PackId.entries.first { it.key == "renderer-${renderer.key}" }
                prefetch(pack)
                if (state.value[pack] is RuntimePacks.PackState.Ready) return renderer
            }
        }
        return null
    }

    private suspend fun ensureCustomRendererPack(key: String): Boolean = try {
        withContext(Dispatchers.IO) {
            val root = File(context.filesDir, "runtime")
            Native.nativeEnsureRuntimePack(root.absolutePath, key, File(root, "packs.json").absolutePath, sources)
        }
        true
    } catch (error: Throwable) {
        if (error is CancellationException) throw error
        false
    }
}

private class NativeValues(private val values: Array<String>) {
    private var index = 0
    fun next(): String = values.getOrElse(index++) { error("truncated native response") }
    fun array() = Array(next().toInt()) { next() }
}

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
    private val packs: RuntimePacksImpl,
    private val events: MutableSharedFlow<CoreEvent>,
) : LaunchHandle {
    private val stateFlow = MutableStateFlow<LaunchState>(LaunchState.PreparingRuntime)
    private val logFlow = MutableSharedFlow<String>(extraBufferCapacity = 128)
    private val closed = ExitRequests()
    override val state: StateFlow<LaunchState> = stateFlow.asStateFlow()
    override val logs: SharedFlow<String> = logFlow.asSharedFlow()

    init {
        scope.launch { run() }
    }

    override fun attachSurface(surface: Surface?) {
        val attached = Native.nativeAttachSurface(surface, 0, 0)
        logFlow.tryEmit(if (attached) "surface attached" else "surface detached")
    }

    private fun isLaunching() = state.value == LaunchState.Launching || state.value == LaunchState.GameRunning

    override fun requestExit() {
        if (closed.request() && isLaunching()) {
            logFlow.tryEmit("exit requested")
            Native.nativeRequestExitJvm()
        }
    }

    override fun kill() {
        if (closed.kill() && isLaunching()) {
            logFlow.tryEmit("kill requested")
            stateFlow.value = LaunchState.Crashed("killed by host")
            Native.nativeKillJvm()
        }
    }

    private companion object { val active = AtomicBoolean() }

    private suspend fun run() {
        if (!active.compareAndSet(false, true)) {
            stateFlow.value = LaunchState.Crashed("A game launch is already active in this process.")
            return
        }
        try {
            val issues = GameHealth.check(
                context, config.versionId, config.gameDirectory, repair = true, runtimeSources = packs.sources.lines(),
            )
            for (issue in issues) {
                logFlow.tryEmit(issue.toString())
                val severity = if (issue.level == "REPAIRED") CoreEvent.Severity.INFO
                    else CoreEvent.Severity.valueOf(issue.level)
                events.tryEmit(CoreEvent.Notice(issue.toString(), severity))
            }
            issues.firstOrNull { it.level == "ERROR" }?.let { error(it.toString()) }
            val account = config.account
            val rendererKey = config.renderer.key
            val optimizerRequested = (config.renderer as? Renderer.Custom)?.metadata
            val platformAbi = Native.nativeAbi()
            val host = config.jvmArgs
            val optimizer = config.optimizer?.takeUnless {
                host.any { it.startsWith("-javaagent:") && it.contains("opencore-optimizer") }
            }
            val balanced = optimizer?.profile == OptimizerProfile.BALANCED && platformAbi == "x86_64"
            val extraJvmArgs = (optimizer?.let {
                Optimizer.merge(Optimizer.jvmArgs(context, it), host, deferRatios = balanced)
            } ?: host).toMutableList()
            if (platformAbi == "x86_64" &&
                (config.renderer == Renderer.MobileGlues || config.renderer == Renderer.Gl4es) &&
                File("/system/lib64/libfastpipe.so").exists() &&
                extraJvmArgs.none { it.startsWith("-Dorg.lwjgl.opengl.libname=") }
            ) {
                extraJvmArgs += "-Dorg.lwjgl.opengl.libname=libopencore_gl_log.so"
            }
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
                    "gameDirectory" to (config.gameDirectory?.absolutePath?.let(Json::str) ?: "null"),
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
                    "platformAbi" to Json.str(platformAbi),
                    "androidApi" to Build.VERSION.SDK_INT.toString(),
                    "allowRendererFallback" to (if (config.allowRendererFallback) "true" else "false"),
                    "extraJvmArgs" to Json.array(extraJvmArgs),
                    "extraGameArgs" to "[]",
                    "extraEnv" to Json.obj(launchEnv.map { (key, value) -> key to Json.str(value) }),
                    "balancedMemory" to if (balanced) Optimizer.deviceMemory(context) else "null",
                    "memoryMb" to (config.memoryMb?.takeIf { it > 0 }?.toString() ?: "null"),
                    "resolution" to "null",
                )
            )
            val plan = NativeValues(Native.nativePrepareLaunch(request))
            val javaBinary = plan.next()
            val mainClass = plan.next()
            plan.next() // classpath is already embedded in the JVM arguments
            val workingDir = plan.next()
            val jvm = plan.array()
            val game = plan.array()
            val env = plan.array()
            logFlow.tryEmit("launch plan compiled")
            val renderThreadTuned = AtomicBoolean(false)
            val tail = ArrayDeque<String>()
            val sink: (String) -> Unit = { line ->
                synchronized(tail) {
                    if (tail.size == 96) tail.removeFirst()
                    tail.addLast(line.takeLast(1024))
                }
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
            stateFlow.value = LaunchState.Launching
            if (closed.get()) {
                stateFlow.value = LaunchState.Exited(0)
                return
            }
            val previous = Native.logSink
            Native.logSink = sink
            val exitCode = try {
                withContext(Dispatchers.IO) { Native.nativeLaunchJvm(javaBinary, jvm, mainClass, game, env, workingDir) }
            } finally {
                if (Native.logSink === sink) Native.logSink = previous
            }
            stateFlow.value = if (exitCode == 0) LaunchState.Exited(exitCode) else {
                val issue = GameHealth.diagnose(synchronized(tail) { tail.joinToString("\n") })
                LaunchState.Crashed(issue?.let { "$it (exit $exitCode)" } ?: "JVM exited with code $exitCode")
            }
            logFlow.tryEmit("jvm exited: $exitCode")
        } catch (error: Throwable) {
            if (error is CancellationException) throw error
            logFlow.tryEmit("launch failed: ${error.message}")
            stateFlow.value = LaunchState.Crashed(error.message)
        } finally {
            active.set(false)
        }
    }
}

internal class ExitRequests {
    private val requested = AtomicBoolean()
    private val forced = AtomicBoolean()
    fun request() = requested.compareAndSet(false, true)
    fun kill(): Boolean {
        requested.set(true)
        return forced.compareAndSet(false, true)
    }
    fun get() = requested.get()
}
