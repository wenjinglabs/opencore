package io.opencore.openbridge

import android.content.Context
import android.os.Build
import android.os.Looper
import android.system.Os
import android.util.Log
import dalvik.system.DexClassLoader
import io.opencore.openbridge.BridgeException
import io.opencore.openbridge.BridgeModule
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URI
import java.net.URL
import java.nio.file.AtomicMoveNotSupportedException
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.security.MessageDigest
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap

internal data class ModuleArtifact(
    val kind: String,
    val path: String,
    val sha256: String,
    val size: Long,
    val abi: String?,
)

internal data class ModuleSpec(
    val id: String,
    val version: String,
    val entry: String,
    val capabilities: List<String>,
    val permissions: List<String>,
    val artifacts: List<ModuleArtifact>,
)

internal data class ModuleManifest(val modules: List<ModuleSpec>)

internal class ModuleManager(
    private val context: Context,
    private val host: AndroidModuleHost,
) {
    private val mutex = Mutex()
    private val loaded = ConcurrentHashMap<String, LoadedModule>()
    @Volatile private var closed = false
    private val demand = CapabilityDemand(
        load = { prepare(listOf(it)) },
        failure = { Log.w(TAG, "Deferred module unavailable: ${it.javaClass.simpleName}") },
    )

    fun defer(capabilities: List<String>) {
        if (capabilities.isEmpty()) return
        demand.allow(capabilities)
        Log.d(TAG, "deferred modules=${capabilities.size}")
    }

    fun request(capability: String) {
        demand.request(capability, canWait = Looper.myLooper() != Looper.getMainLooper())
    }

    @Volatile
    private var sources: List<String> = emptyList()

    @Volatile
    private var cache: ManifestCache? = null

    private val cacheDir = File(context.filesDir, "openbridge/manifest")
    private val cacheFile = File(cacheDir, "manifest.json")
    private val cacheSourceFile = File(cacheDir, "source.txt")

    private data class ManifestCache(
        val manifest: ModuleManifest,
        val source: String,
        val modifiedAt: Long,
    )

    private data class LoadedModule(
        val spec: ModuleSpec,
        val instance: BridgeModule,
    )

    fun configureSources(urls: List<String>) {
        sources = urls
    }

    fun invalidateManifest() {
        cache = null
        runCatching { cacheFile.delete() }
        runCatching { cacheSourceFile.delete() }
    }

    fun loadedModules(): List<String> =
        loaded.values.map { "${it.spec.id}@${it.spec.version}" }.sorted()

    suspend fun prepare(capabilities: List<String>) {
        if (capabilities.isEmpty()) return
        mutex.lock()
        try {
            check(!closed) { "Bridge shut down" }
            withContext(Dispatchers.IO) {
                val manifest = loadManifest()
                for (capability in capabilities.distinct()) {
                    val spec = manifest.modules.firstOrNull { capability in it.capabilities }
                        ?: throw BridgeException(
                            BridgeException.MODULE_MISSING,
                            "no openbridge module provides capability '$capability'",
                        )
                    ensureModuleLoaded(spec)
                }
            }
        } finally {
            mutex.unlock()
        }
    }

    @Synchronized
    fun shutdown() {
        closed = true
        demand.close()
        for (module in loaded.values.toList()) {
            unload(module)
        }
    }

    private fun loadManifest(): ModuleManifest {
        val now = System.currentTimeMillis()
        val diskCache = readCache()
        val configured = sources
        if (configured.isEmpty()) {
            diskCache?.let { cache = it; return it.manifest }
            throw BridgeException(
                BridgeException.INVALID_MANIFEST,
                "no openbridge manifest URL configured",
            )
        }
        val fresh = diskCache?.takeIf {
            now - it.modifiedAt < CACHE_TTL_MS && it.source in configured
        }
        if (fresh != null) {
            cache = fresh
            return fresh.manifest
        }
        var lastError: Throwable? = null
        for (source in configured) {
            try {
                val json = httpGetText(source)
                val parsed = parseManifest(json)
                writeCache(json, source)
                val entry = ManifestCache(parsed, source, now)
                cache = entry
                return parsed
            } catch (error: Throwable) {
                if (error is CancellationException) throw error
                lastError = error
                Log.w(TAG, "manifest fetch failed: $source: ${error.message}")
            }
        }
        if (diskCache != null) {
            Log.w(TAG, "using stale cached openbridge manifest")
            cache = diskCache
            return diskCache.manifest
        }
        throw BridgeException(
            BridgeException.DOWNLOAD_FAILED,
            "unable to load openbridge manifest: ${lastError?.message ?: "no source succeeded"}",
            lastError,
        )
    }

    private fun readCache(): ManifestCache? {
        if (!cacheFile.isFile) return null
        return try {
            val text = cacheFile.readText(Charsets.UTF_8)
            val source = if (cacheSourceFile.isFile) cacheSourceFile.readText(Charsets.UTF_8).trim() else ""
            ManifestCache(parseManifest(text), source, cacheFile.lastModified())
        } catch (error: Throwable) {
            Log.w(TAG, "ignoring invalid manifest cache: ${error.message}")
            null
        }
    }

    private fun writeCache(json: String, source: String) {
        cacheDir.mkdirs()
        writeAtomically(cacheFile, json.toByteArray(Charsets.UTF_8))
        writeAtomically(cacheSourceFile, source.toByteArray(Charsets.UTF_8))
    }

    private fun writeAtomically(target: File, bytes: ByteArray) {
        val parent = target.parentFile ?: return
        parent.mkdirs()
        val temp = File(parent, "${target.name}.${UUID.randomUUID()}.tmp")
        try {
            FileOutputStream(temp).use { output ->
                output.write(bytes)
                output.fd.sync()
            }
            moveReplacing(temp, target)
        } finally {
            if (temp.exists()) temp.delete()
        }
    }

    private fun parseManifest(text: String): ModuleManifest {
        val root = try {
            JSONObject(text)
        } catch (error: Throwable) {
            throw BridgeException(BridgeException.INVALID_MANIFEST, "manifest is not a JSON object", error)
        }
        val format = root.optInt("format", -1)
        if (format != 1) {
            throw BridgeException(BridgeException.INVALID_MANIFEST, "unsupported manifest format: $format")
        }
        val api = root.optInt("api", 0)
        if (api !in 1..API_VERSION) {
            throw BridgeException(BridgeException.INVALID_MANIFEST, "unsupported openbridge API version: $api")
        }
        val array = root.optJSONArray("modules")
            ?: throw BridgeException(BridgeException.INVALID_MANIFEST, "manifest is missing modules")
        val modules = ArrayList<ModuleSpec>(array.length())
        val ids = HashSet<String>()
        for (index in 0 until array.length()) {
            val item = array.optJSONObject(index)
                ?: throw BridgeException(BridgeException.INVALID_MANIFEST, "module #$index is not an object")
            val id = item.optString("id").trim()
            if (!ID_REGEX.matches(id)) {
                throw BridgeException(BridgeException.INVALID_MANIFEST, "invalid module id: '$id'")
            }
            if (!ids.add(id)) {
                throw BridgeException(BridgeException.INVALID_MANIFEST, "duplicate module id: $id")
            }
            val version = item.optString("version").trim()
            if (version.isEmpty() || version.contains('/') || version.contains('\\') || version == "." || version == "..") {
                throw BridgeException(BridgeException.INVALID_MANIFEST, "invalid version for module $id")
            }
            val entry = item.optString("entry").trim()
            if (!ENTRY_REGEX.matches(entry)) {
                throw BridgeException(BridgeException.INVALID_MANIFEST, "invalid entry class for module $id")
            }
            val capsArray = item.optJSONArray("capabilities")
                ?: throw BridgeException(BridgeException.INVALID_MANIFEST, "module $id has no capabilities")
            val capabilities = ArrayList<String>(capsArray.length())
            for (capIndex in 0 until capsArray.length()) {
                val capability = capsArray.optString(capIndex).trim()
                if (capability.isEmpty()) {
                    throw BridgeException(BridgeException.INVALID_MANIFEST, "empty capability in module $id")
                }
                if (capability !in capabilities) capabilities += capability
            }
            if (capabilities.isEmpty()) {
                throw BridgeException(BridgeException.INVALID_MANIFEST, "module $id has no capabilities")
            }
            val permissions = item.optJSONArray("permissions")?.let { permissionsArray ->
                List(permissionsArray.length()) { permissionsArray.optString(it).trim() }
                    .filter(String::isNotEmpty)
            }.orEmpty()
            val artifactsArray = item.optJSONArray("artifacts")
                ?: throw BridgeException(BridgeException.INVALID_MANIFEST, "module $id has no artifacts")
            val artifacts = ArrayList<ModuleArtifact>(artifactsArray.length())
            for (artifactIndex in 0 until artifactsArray.length()) {
                val artifact = artifactsArray.optJSONObject(artifactIndex)
                    ?: throw BridgeException(BridgeException.INVALID_MANIFEST, "invalid artifact in module $id")
                val kind = artifact.optString("kind", "dex").trim().lowercase()
                if (kind != "dex" && kind != "native") {
                    throw BridgeException(BridgeException.INVALID_MANIFEST, "unsupported artifact kind '$kind' in module $id")
                }
                val path = artifact.optString("path").trim()
                if (!isSafeRelativePath(path)) {
                    throw BridgeException(BridgeException.INVALID_MANIFEST, "unsafe artifact path '$path' in module $id")
                }
                val sha256 = artifact.optString("sha256").trim().lowercase()
                if (!SHA256_REGEX.matches(sha256)) {
                    throw BridgeException(BridgeException.INVALID_MANIFEST, "invalid sha256 for artifact '$path' in module $id")
                }
                val size = artifact.optLong("size", -1L)
                if (size <= 0L) {
                    throw BridgeException(BridgeException.INVALID_MANIFEST, "invalid size for artifact '$path' in module $id")
                }
                val abi = artifact.optString("abi").trim().takeIf(String::isNotEmpty)
                if (kind == "native" && abi == null) {
                    throw BridgeException(BridgeException.INVALID_MANIFEST, "native artifact '$path' in module $id has no abi")
                }
                artifacts += ModuleArtifact(kind, path, sha256, size, abi)
            }
            if (artifacts.isEmpty()) {
                throw BridgeException(BridgeException.INVALID_MANIFEST, "module $id has no artifacts")
            }
            modules += ModuleSpec(id, version, entry, capabilities, permissions, artifacts)
        }
        return ModuleManifest(modules)
    }

    private fun isSafeRelativePath(path: String): Boolean {
        if (path.isEmpty() || path.startsWith('/') || path.startsWith('\\') || path.contains('\\')) return false
        if (path.contains(':')) return false
        val segments = path.split('/')
        return segments.all { it.isNotEmpty() && it != "." && it != ".." }
    }

    private fun ensureModuleLoaded(spec: ModuleSpec) {
        val existing = loaded[spec.id]
        if (existing != null && existing.spec.version == spec.version) return
        if (existing != null) synchronized(this) {
            check(!closed) { "Bridge shut down" }
            unload(existing)
        }

        val abi = Build.SUPPORTED_ABIS.firstOrNull().orEmpty()
        val activeArtifacts = spec.artifacts.filter { artifact ->
            artifact.kind == "dex" || artifact.abi == null || artifact.abi == abi
        }
        val dexArtifacts = activeArtifacts.filter { artifact ->
            artifact.kind == "dex" && (artifact.abi == null || artifact.abi == abi)
        }
        if (dexArtifacts.isEmpty()) {
            throw BridgeException(
                BridgeException.INVALID_MANIFEST,
                "module ${spec.id} has no dex artifact for ABI '$abi'",
            )
        }
        val baseUrl = cache?.source ?: sources.firstOrNull() ?: throw BridgeException(
            BridgeException.INVALID_MANIFEST,
            "manifest source URL is unknown; cannot resolve module artifacts",
        )
        val moduleDir = File(context.filesDir, "openbridge/modules/${spec.id}/${spec.version}")
        val downloaded = LinkedHashMap<ModuleArtifact, File>()
        for (artifact in activeArtifacts) {
            downloaded[artifact] = ensureArtifact(moduleDir, artifact, baseUrl)
        }
        val dexFiles = dexArtifacts.mapNotNull { downloaded[it] }
        val nativeDirs = activeArtifacts
            .filter { it.kind == "native" }
            .mapNotNull { downloaded[it]?.parentFile }
            .distinct()
        val libraryPath = (nativeDirs + moduleDir).joinToString(":") { it.absolutePath }
        val dexPath = dexFiles.joinToString(":") { it.absolutePath }
        val loader = try {
            DexClassLoader(dexPath, null, libraryPath, BridgeModule::class.java.classLoader)
        } catch (error: Throwable) {
            throw BridgeException(
                BridgeException.LOAD_FAILED,
                "cannot create class loader for module ${spec.id}",
                error,
            )
        }
        val instance = try {
            val cls = Class.forName(spec.entry, true, loader)
            if (!BridgeModule::class.java.isAssignableFrom(cls)) {
                throw BridgeException(
                    BridgeException.LOAD_FAILED,
                    "entry ${spec.entry} does not implement BridgeModule",
                )
            }
            cls.getDeclaredConstructor().newInstance() as BridgeModule
        } catch (error: Throwable) {
            if (error is CancellationException) throw error
            throw BridgeException(
                BridgeException.LOAD_FAILED,
                "cannot instantiate module ${spec.id} (${spec.entry}): ${error.message}",
                error,
            )
        }
        attach(spec, instance)
    }

    @Synchronized
    private fun attach(spec: ModuleSpec, instance: BridgeModule) {
        check(!closed) { "Bridge shut down" }
        try {
            instance.attach(host)
        } catch (error: Throwable) {
            runCatching { instance.detach() }
            host.unregisterAll(spec.capabilities)
            throw BridgeException(
                BridgeException.LOAD_FAILED,
                "module ${spec.id} failed to attach: ${error.message}",
                error,
            )
        }
        loaded[spec.id] = LoadedModule(spec, instance)
        Log.i(TAG, "loaded module ${spec.id}@${spec.version} capabilities=${spec.capabilities}")
    }

    private fun unload(module: LoadedModule) {
        loaded.remove(module.spec.id)
        runCatching { module.instance.detach() }
        host.unregisterAll(module.spec.capabilities)
        Log.i(TAG, "unloaded module ${module.spec.id}@${module.spec.version}")
    }

    private fun ensureArtifact(moduleDir: File, artifact: ModuleArtifact, baseUrl: String): File {
        val target = File(moduleDir, artifact.path)
        if (target.isFile && target.length() == artifact.size && sha256(target) == artifact.sha256) {
            return target
        }
        val parent = target.parentFile ?: moduleDir
        parent.mkdirs()
        if (target.exists() && !target.delete()) {
            // Read-only files can be replaced by move even when delete is refused.
            Log.w(TAG, "could not delete stale artifact ${target.absolutePath}")
        }
        val url = resolveUrl(baseUrl, artifact.path)
        val temp = File(parent, "${target.name}.${UUID.randomUUID()}.part")
        try {
            downloadVerified(url, temp, artifact)
            runCatching { Os.chmod(temp.absolutePath, 0b100100100) }
            if (temp.canWrite()) temp.setReadOnly()
            moveReplacing(temp, target)
            Log.i(TAG, "prepared artifact ${artifact.path} (${artifact.size} bytes)")
            return target
        } catch (error: Throwable) {
            if (error is CancellationException) throw error
            if (error is BridgeException) throw error
            throw BridgeException(
                BridgeException.DOWNLOAD_FAILED,
                "failed to download ${artifact.path}: ${error.message}",
                error,
            )
        } finally {
            if (temp.exists()) {
                temp.setWritable(true)
                temp.delete()
            }
        }
    }

    private fun resolveUrl(baseUrl: String, path: String): URL {
        val resolved = try {
            URI(baseUrl).resolve(path).toString()
        } catch (error: Throwable) {
            throw BridgeException(BridgeException.INVALID_MANIFEST, "invalid artifact URL '$path'", error)
        }
        val uri = try {
            URI(resolved)
        } catch (error: Throwable) {
            throw BridgeException(BridgeException.INVALID_MANIFEST, "invalid artifact URL '$resolved'", error)
        }
        if (uri.scheme != "http" && uri.scheme != "https") {
            throw BridgeException(BridgeException.INVALID_MANIFEST, "unsupported artifact URL scheme: ${uri.scheme}")
        }
        return uri.toURL()
    }

    private fun downloadVerified(url: URL, temp: File, artifact: ModuleArtifact) {
        val connection = url.openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = 15000
            connection.readTimeout = 60000
            connection.instanceFollowRedirects = true
            connection.useCaches = false
            connection.setRequestProperty("User-Agent", "OpenBridge/${OpenBridgeRuntime.VERSION}")
            val code = connection.responseCode
            if (code !in 200..299) {
                throw BridgeException(BridgeException.DOWNLOAD_FAILED, "HTTP $code from ${url.host}")
            }
            val digest = MessageDigest.getInstance("SHA-256")
            var downloaded = 0L
            connection.inputStream.use { input ->
                FileOutputStream(temp).use { output ->
                    val buffer = ByteArray(64 * 1024)
                    while (true) {
                        val count = input.read(buffer)
                        if (count < 0) break
                        downloaded += count
                        if (downloaded > artifact.size) {
                            throw BridgeException(
                                BridgeException.DOWNLOAD_FAILED,
                                "artifact ${artifact.path} is larger than declared size",
                            )
                        }
                        digest.update(buffer, 0, count)
                        output.write(buffer, 0, count)
                    }
                    output.fd.sync()
                }
            }
            if (downloaded != artifact.size) {
                throw BridgeException(
                    BridgeException.DOWNLOAD_FAILED,
                    "artifact ${artifact.path} size mismatch: got $downloaded, expected ${artifact.size}",
                )
            }
            val actual = digest.digest().joinToString("") { "%02x".format(it) }
            if (actual != artifact.sha256) {
                throw BridgeException(
                    BridgeException.DOWNLOAD_FAILED,
                    "artifact ${artifact.path} sha256 mismatch",
                )
            }
        } finally {
            connection.disconnect()
        }
    }

    private fun httpGetText(url: String): String {
        val uri = try {
            URI(url)
        } catch (error: Throwable) {
            throw BridgeException(BridgeException.INVALID_MANIFEST, "invalid manifest URL: $url", error)
        }
        if (uri.scheme != "http" && uri.scheme != "https") {
            throw BridgeException(BridgeException.INVALID_MANIFEST, "unsupported manifest URL scheme: ${uri.scheme}")
        }
        val connection = uri.toURL().openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = 10000
            connection.readTimeout = 30000
            connection.instanceFollowRedirects = true
            connection.useCaches = false
            connection.setRequestProperty("User-Agent", "OpenBridge/${OpenBridgeRuntime.VERSION}")
            val code = connection.responseCode
            if (code !in 200..299) {
                throw BridgeException(BridgeException.DOWNLOAD_FAILED, "HTTP $code from ${uri.host}")
            }
            connection.inputStream.use { input ->
                val output = java.io.ByteArrayOutputStream()
                val buffer = ByteArray(16 * 1024)
                while (true) {
                    val count = input.read(buffer)
                    if (count < 0) break
                    if (output.size() + count > MAX_MANIFEST_BYTES) {
                        throw BridgeException(BridgeException.INVALID_MANIFEST, "manifest is too large")
                    }
                    output.write(buffer, 0, count)
                }
                return output.toString("UTF-8")
            }
        } finally {
            connection.disconnect()
        }
    }

    private fun sha256(file: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buffer = ByteArray(64 * 1024)
            while (true) {
                val count = input.read(buffer)
                if (count < 0) break
                digest.update(buffer, 0, count)
            }
        }
        return digest.digest().joinToString("") { "%02x".format(it) }
    }

    private fun moveReplacing(source: File, target: File) {
        try {
            Files.move(
                source.toPath(),
                target.toPath(),
                StandardCopyOption.REPLACE_EXISTING,
                StandardCopyOption.ATOMIC_MOVE,
            )
        } catch (_: AtomicMoveNotSupportedException) {
            Files.move(source.toPath(), target.toPath(), StandardCopyOption.REPLACE_EXISTING)
        }
    }

    companion object {
        private const val TAG = "openbridge"
        private const val API_VERSION = 1
        private const val CACHE_TTL_MS = 24L * 60L * 60L * 1000L
        private const val MAX_MANIFEST_BYTES = 4 * 1024 * 1024
        private val ID_REGEX = Regex("[a-z0-9][a-z0-9._-]{0,63}")
        private val ENTRY_REGEX = Regex("[A-Za-z_$][A-Za-z0-9_$]*(\\.[A-Za-z_$][A-Za-z0-9_$]*)+")
        private val SHA256_REGEX = Regex("[0-9a-f]{64}")
    }
}
