package io.opencore.plugins

import io.opencore.agent.*
import java.io.*
import java.nio.file.Files
import java.nio.file.StandardCopyOption.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*
import kotlinx.serialization.json.*

/** The market authenticates publishers. Listings and payloads must come from the same trusted origin. */
interface PluginMarket {
    suspend fun catalog(): List<PluginListing>
    suspend fun download(listing: PluginListing): String
    suspend fun upload(plugin: PluginPackage): PluginListing
}

suspend fun PluginMarket.fetch(listing: PluginListing): PluginPackage =
    PluginPackage.parse(download(listing)).also {
        require(it.listing(listing.publisher) == listing) { "Package mismatch" }
    }

private data class Installed(
    val publisher: String, val current: PluginPackage, val previous: PluginPackage?, val enabled: Boolean,
) {
    val listing = current.listing(publisher)
    fun card() = PluginCard(listing, current.description, current.actions.values.map { it.button },
        current.permissions, enabled, previous?.version)
}

/** One runtime per private directory. All disk access is on Dispatchers.IO. */
class PluginRuntime private constructor(
    private val directory: File,
    private val registry: AgentRegistry,
    private val approve: suspend (PluginListing, Approval) -> Boolean,
    private val audit: (PluginListing, AuditEntry) -> Unit,
) {
    private val installed = mutableMapOf<String, Installed>()
    private val sessions = mutableMapOf<String, MutableSet<AgentSession>>()
    private val state = MutableStateFlow<List<PluginCard>>(emptyList())
    val cards: StateFlow<List<PluginCard>> = state.asStateFlow()

    companion object {
        suspend fun open(
            directory: File, registry: AgentRegistry,
            approve: suspend (PluginListing, Approval) -> Boolean = { _, _ -> false },
            audit: (PluginListing, AuditEntry) -> Unit = { _, _ -> },
        ): PluginRuntime = withContext(Dispatchers.IO) {
            PluginRuntime(directory, registry, approve, audit).apply { restore() }
        }
    }

    private fun restore() {
        require(directory.isDirectory || directory.mkdirs())
        for (file in requireNotNull(directory.listFiles())) {
            if (file.extension != "plugin" || !slug.matches(file.nameWithoutExtension) ||
                Files.isSymbolicLink(file.toPath()) || file.length() > 140_000) continue
            val entry = try {
                DataInputStream(file.inputStream().buffered()).use { input ->
                    require(input.readInt() == 1)
                    val owner = input.readUTF()
                    val enabled = input.readBoolean()
                    fun read(): PluginPackage {
                        val hash = input.readUTF()
                        val bytes = ByteArray(input.readInt().also { require(it in 1..PluginPackage.MAX_BYTES) })
                        input.readFully(bytes)
                        return PluginPackage.parse(bytes.decodeToString(throwOnInvalidSequence = true)).also {
                            require(it.id == file.nameWithoutExtension && it.sha256 == hash)
                        }
                    }
                    val active = read()
                    val previous = if (input.readBoolean()) read() else null
                    require(input.read() == -1)
                    Installed(owner, active, previous, enabled)
                }
            } catch (_: IOException) { continue } catch (_: IllegalArgumentException) { continue }
            installed[entry.current.id] = entry
        }
        publish()
    }

    private fun publish() { state.value = installed.values.sortedBy { it.current.id }.map { it.card() } }

    private fun commit(id: String, entry: Installed?) {
        val file = directory.resolve("$id.plugin")
        if (entry == null) {
            Files.deleteIfExists(file.toPath())
            installed.remove(id)
        } else {
            val temp = File.createTempFile("plugin", ".new", directory)
            try {
                temp.outputStream().use { stream ->
                    val out = DataOutputStream(stream.buffered())
                    out.writeInt(1)
                    out.writeUTF(entry.publisher)
                    out.writeBoolean(entry.enabled)
                    fun write(pkg: PluginPackage) {
                        val bytes = pkg.json.toByteArray()
                        out.writeUTF(pkg.sha256)
                        out.writeInt(bytes.size)
                        out.write(bytes)
                    }
                    write(entry.current)
                    out.writeBoolean(entry.previous != null)
                    entry.previous?.let(::write)
                    out.flush()
                    stream.fd.sync()
                }
                Files.move(temp.toPath(), file.toPath(), REPLACE_EXISTING, ATOMIC_MOVE)
            } finally { temp.delete() }
            installed[id] = entry
        }
        sessions.remove(id)?.forEach { it.close() }
        publish()
    }

    /** Explicit consent for the previewed package. Re-check its listing inside the commit. */
    suspend fun install(listing: PluginListing, pkg: PluginPackage, grants: Set<String>) =
        withContext(Dispatchers.IO) {
            synchronized(this@PluginRuntime) {
                require(pkg.listing(listing.publisher) == listing)
                require(grants.containsAll(pkg.permissions)) { "Permission required" }
                require(pkg.supportedBy(registry)) { "Unsupported tool or arguments" }
                val old = installed[pkg.id]
                if (old != null) {
                    require(old.publisher == listing.publisher) { "Publisher changed" }
                    require(pkg.version > maxOf(old.current.version, old.previous?.version ?: 0)) { "Stale version" }
                }
                commit(pkg.id, Installed(listing.publisher, pkg, old?.current, old?.enabled ?: true))
            }
        }

    /** Auto-updates only use the currently installed permissions and never reinstall a removed plugin. */
    suspend fun update(market: PluginMarket, listing: PluginListing): Boolean {
        val before = synchronized(this) { installed[listing.id] } ?: return false
        if (!before.enabled || before.publisher != listing.publisher ||
            listing.version <= maxOf(before.current.version, before.previous?.version ?: 0)) return false
        val pkg = market.fetch(listing)
        if (!before.current.permissions.containsAll(pkg.permissions)) return false
        return withContext(Dispatchers.IO) {
            synchronized(this@PluginRuntime) {
                if (installed[listing.id] !== before || !pkg.supportedBy(registry))
                    return@synchronized false
                commit(pkg.id, Installed(listing.publisher, pkg, before.current, true))
                true
            }
        }
    }

    private suspend fun change(listing: PluginListing, transform: (Installed) -> Installed?) =
        withContext(Dispatchers.IO) {
            synchronized(this@PluginRuntime) {
                val old = requireNotNull(installed[listing.id])
                require(old.listing == listing)
                commit(listing.id, transform(old))
            }
        }
    suspend fun setEnabled(listing: PluginListing, enabled: Boolean) = change(listing) { it.copy(enabled = enabled) }
    suspend fun uninstall(listing: PluginListing) = change(listing) { null }
    suspend fun rollback(listing: PluginListing) = change(listing) {
        it.copy(current = requireNotNull(it.previous), previous = it.current)
    }

    suspend fun run(
        listing: PluginListing, button: String, input: JsonObject = JsonObject(emptyMap()),
    ): AgentResult {
        return try {
            withAgent(listing) { session ->
                val action = synchronized(this) {
                    installed[listing.id]?.takeIf { it.enabled && it.listing == listing }?.current?.actions?.get(button)
                } ?: return@withAgent AgentResult(error = AgentError.UNKNOWN_TOOL)
                action.execute(session, input)
            }
        } catch (failure: ToolFailure) {
            AgentResult(error = failure.code)
        }
    }

    /** For trusted hosts integrating a model or McpAdapter. Authority expires on return or revision change. */
    suspend fun <T> withAgent(
        listing: PluginListing, recording: AgentRecording? = null, block: suspend (AgentSession) -> T,
    ): T {
        val session = synchronized(this) {
            val active = installed[listing.id]
            if (active == null || !active.enabled || active.listing != listing)
                throw ToolFailure(AgentError.CLOSED)
            val permissions = active.current.permissions
            if (!registry.tools().map { it.name }.containsAll(permissions))
                throw ToolFailure(AgentError.UNAVAILABLE)
            val session = registry.session("plugin_" + listing.id, permissions,
                approve = { approve(listing, it) }, onAudit = { audit(listing, it) }, recording = recording)
            sessions.getOrPut(listing.id) { mutableSetOf() }.add(session)
            session
        }
        return try { block(session) } finally {
            session.close()
            synchronized(this) { sessions[listing.id]?.remove(session) }
        }
    }
}
