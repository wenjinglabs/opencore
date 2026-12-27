package io.opencore.openbridge

import android.content.Context
import android.content.pm.PackageManager
import io.opencore.openbridge.Capability
import io.opencore.openbridge.ModuleHost
import java.util.concurrent.ConcurrentHashMap

/** Host-side callback used to request dangerous Android permissions. */
fun interface PermissionRequester {
    fun request(permissions: Array<String>, callback: ModuleHost.PermissionResult)
}

/**
 * Entry point for the openbridge host runtime. It keeps only the module
 * manager and native relay inside the APK; Android capabilities live in
 * dynamically downloaded modules.
 */
object OpenBridgeRuntime {
    const val VERSION = "1.0.0"

    @Volatile
    private var appContext: Context? = null

    @Volatile
    private var host: AndroidModuleHost? = null

    @Volatile
    private var manager: ModuleManager? = null

    @Volatile
    private var provider: DefaultBridgeProvider? = null

    @Volatile
    private var nativeLoaded = false

    @JvmStatic
    fun initialize(context: Context) {
        if (appContext != null) return
        synchronized(this) {
            if (appContext != null) return
            val app = context.applicationContext ?: context
            val moduleHost = AndroidModuleHost(app)
            val moduleManager = ModuleManager(app, moduleHost)
            val bridgeProvider = DefaultBridgeProvider(moduleHost, moduleManager::request)
            host = moduleHost
            manager = moduleManager
            provider = bridgeProvider
            io.opencore.openbridge.OpenBridge.install(bridgeProvider)
            runCatching {
                System.loadLibrary("openbridge")
                nativeLoaded = true
            }
            appContext = app
        }
    }

    @JvmStatic
    fun inputScene(): GameInputScene {
        if (!nativeLoaded) return GameInputScene.UNKNOWN
        return try { GameInputScene.decode(ArtBridge.nativeInputScene() and 31) }
        catch (_: UnsatisfiedLinkError) { GameInputScene.UNKNOWN }
    }

    /** Call only after player confirmation. True means queued, check publishedLanPort for success. */
    @JvmStatic
    fun requestOpenWorld(): Boolean {
        if (!nativeLoaded) return false
        return try { ArtBridge.nativeRequestPublish() }
        catch (_: UnsatisfiedLinkError) { false }
    }

    /** Queue one player-confirmed retry of the configured Quick Play server on a disconnect screen. */
    @JvmStatic
    fun requestQuickPlayRetry(): Boolean {
        if (!nativeLoaded) return false
        return try { ArtBridge.nativeRequestRetry() }
        catch (_: UnsatisfiedLinkError) { false }
    }

    /** Local port of an explicitly published integrated server, or null. Disabled by default. */
    @JvmStatic
    fun publishedLanPort(): Int? {
        if (!nativeLoaded) return null
        return try { (ArtBridge.nativeInputScene() ushr 5).takeIf { it in 1024..65535 } }
        catch (_: UnsatisfiedLinkError) { null }
    }

    @JvmStatic
    fun configureSources(vararg urls: String) {
        val cleaned = urls.map(String::trim).filter(String::isNotEmpty).distinct()
        manager().configureSources(cleaned)
    }

    @JvmStatic
    fun setPermissionRequester(requester: PermissionRequester?) {
        host().permissionRequester = requester
    }

    /** Game batches defer optional hardware until queried. Standalone requests stay eager. */
    @JvmStatic
    suspend fun prepare(vararg capabilities: String) {
        val (now, later) = CapabilityDemand.partition(capabilities.toList())
        val modules = manager()
        modules.defer(later)
        modules.prepare(now)
    }

    /** Force readiness before continuing, including retries after a deferred load failed. */
    @JvmStatic
    suspend fun prepareNow(vararg capabilities: String) {
        manager().prepare(capabilities.toList())
    }

    /** Declare optional capabilities without downloading or attaching them. */
    @JvmStatic
    fun prepareOnDemand(vararg capabilities: String) {
        manager().defer(capabilities.toList())
    }

    /** Drops the cached module manifest so the next prepare re-fetches it. */
    @JvmStatic
    fun invalidateManifest() {
        manager().invalidateManifest()
    }

    @JvmStatic
    fun loadedCapabilities(): Set<String> = host().registeredCapabilities()

    @JvmStatic
    fun isAvailable(capability: String): Boolean = provider().supports(capability)

    @JvmStatic
    fun loadedModules(): List<String> = manager().loadedModules()

    /**
     * JVM arguments that install the openbridge Java agent in the game JVM.
     * Call after [prepare] so the Android-side handlers exist before the game
     * starts querying capabilities.
     */
    @JvmStatic
    fun gameJvmArgs(): List<String> = gameJvmArgs(enableGameMod = true)

    /** False omits the optional game hooks entirely. Core checks the installed target. */
    @JvmStatic
    fun gameJvmArgs(enableGameMod: Boolean): List<String> {
        if (!nativeLoaded) {
            throw BridgeException(
                BridgeException.NOT_AVAILABLE,
                "libopenbridge.so is not loaded",
            )
        }
        val context = appContext ?: throw BridgeException(
            BridgeException.NOT_AVAILABLE,
            "OpenBridgeRuntime.initialize(context) was not called",
        )
        val agentJar = extractGameBridgeJar(context, "openbridge-api")
        val adapter = if (enableGameMod && android.os.Build.SUPPORTED_ABIS.firstOrNull() == "x86_64") {
            runCatching { extractGameBridgeJar(context, "openbridge-game") }.getOrNull()
        } else null
        GameControl.begin(context, adapter != null)
        val library = context.applicationInfo.nativeLibraryDir.trimEnd('/') + "/libopenbridge.so"
        return listOfNotNull(
            "-javaagent:${agentJar.absolutePath}",
            "-Dopencore.openbridge.library=$library",
            // Fabric's KnotClassLoader only exposes jars it knows as game/mod
            // content to mods; registering the API jar makes OpenBridge visible.
            "-Dfabric.addMods=${agentJar.absolutePath}",
            adapter?.let { "-Dopencore.openbridge.gameMod=${it.absolutePath}" },
            adapter?.let { "-Dopencore.game.cacheDir=${context.cacheDir.absolutePath}/oc-game-v1" },
        )
    }

    @JvmStatic
    @Synchronized
    fun shutdown() {
        GameControl.end()
        manager?.shutdown()
        provider?.let { io.opencore.openbridge.OpenBridge.uninstall(it) }
        host?.permissionRequester = null
        provider = null
        manager = null
        host = null
        appContext = null
    }

    internal fun provider(): DefaultBridgeProvider =
        provider ?: throw BridgeException(
            BridgeException.NOT_AVAILABLE,
            "OpenBridgeRuntime.initialize(context) was not called",
        )

    internal fun host(): AndroidModuleHost =
        host ?: throw BridgeException(
            BridgeException.NOT_AVAILABLE,
            "OpenBridgeRuntime.initialize(context) was not called",
        )

    private fun manager(): ModuleManager =
        manager ?: throw BridgeException(
            BridgeException.NOT_AVAILABLE,
            "OpenBridgeRuntime.initialize(context) was not called",
        )

    @Synchronized
    private fun extractGameBridgeJar(context: Context, name: String): java.io.File {
        val targetDir = java.io.File(context.filesDir, "openbridge/game").apply { mkdirs() }
        val target = java.io.File(targetDir, "$name-$VERSION.jar")
        val bytes = context.assets.open("openbridge/$name.jar").use { it.readBytes() }
        if (target.isFile && target.length() == bytes.size.toLong() && target.readBytes().contentEquals(bytes)) {
            return target
        }
        val temp = java.io.File(targetDir, "$name-$VERSION.jar.tmp")
        try {
            temp.outputStream().use { it.write(bytes) }
            if (target.exists()) target.setWritable(true)
            if (!temp.renameTo(target)) {
                temp.copyTo(target, overwrite = true)
                temp.delete()
            }
            target.setReadOnly()
        } finally {
            if (temp.exists()) temp.delete()
        }
        return target
    }
}

internal class AndroidModuleHost(private val context: Context) : ModuleHost {
    private val handlers = ConcurrentHashMap<String, Any>()

    @Volatile
    var permissionRequester: PermissionRequester? = null

    override fun platformContext(): Any = context

    override fun registerHandler(capability: String, handler: Any) {
        require(capability.isNotBlank()) { "capability must not be blank" }
        handlers[capability] = handler
    }

    override fun unregisterHandler(capability: String) {
        handlers.remove(capability)
    }

    override fun requestPermissions(
        permissions: Array<String>,
        callback: ModuleHost.PermissionResult,
    ) {
        val missing = permissions.filter {
            context.checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED
        }
        if (missing.isEmpty()) {
            callback.onResult(true)
            return
        }
        val requester = permissionRequester
        if (requester == null) {
            callback.onResult(false)
            return
        }
        requester.request(missing.toTypedArray(), callback)
    }

    fun handler(capability: String): Any? = handlers[capability]

    fun registeredCapabilities(): Set<String> = handlers.keys.toSet()

    fun unregisterAll(capabilities: Collection<String>) {
        for (capability in capabilities) handlers.remove(capability)
    }
}
