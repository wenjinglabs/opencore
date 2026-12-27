package io.opencore.agent

import android.content.Context
import io.opencore.core.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.*
import java.nio.file.Files
import java.io.File

internal fun listModJars(root: File, id: String): List<String> {
    var dir = root
    for (part in listOf("instances", id, ".minecraft", "mods")) {
        dir = dir.resolve(part)
        if (Files.isSymbolicLink(dir.toPath())) throw ToolFailure(AgentError.DENIED)
    }
    if (!dir.exists()) return emptyList()
    val jars = dir.listFiles() ?: throw ToolFailure(AgentError.UNAVAILABLE)
    return jars.filter { !Files.isSymbolicLink(it.toPath()) && it.isFile && it.name.endsWith(".jar", true) }
        .map { it.name }.sorted()
}

/** Explicit alias -> approved relative configuration file and JSON Pointer. Never expose credentials. */
data class SettingBinding(val file: String, val key: String, val schema: Schema)

/** Adapter for one Core-managed instance in the game JVM's host process. */
class CoreGame(
    context: Context,
    private val core: OpenCore,
    version: InstalledVersion,
    bindings: Map<String, SettingBinding> = emptyMap(),
    private val launchConfig: (() -> LaunchConfig)? = null,
    private val startupOptions: StartupOptions = StartupOptions.DEFAULT,
    existing: LaunchHandle? = null,
    private val onLaunch: (LaunchHandle) -> Unit = {},
    private val metrics: () -> JsonObject = { EMPTY },
) : AgentGame(version.id, version.mcVersion, version.loader?.id ?: "vanilla", bindings.mapValues { it.value.schema }) {
    private val app = context.applicationContext ?: context
    private val settings = bindings.toMap()
    private val lifecycle = Mutex()
    @Volatile var handle: LaunchHandle? = existing
        private set

    override suspend fun mods(): List<String> = withContext(Dispatchers.IO) {
        listModJars(app.filesDir, id)
    }

    override suspend fun health(): JsonObject {
        val issues = GameHealth.check(app, id)
        return buildJsonObject {
            putJsonArray("issues") {
                issues.forEach { issue ->
                    addJsonObject { put("code", issue.code); put("level", issue.level) }
                }
            }
        }
    }

    override suspend fun diagnose(): JsonObject {
        val issue = GameHealth.diagnoseLast(app, id)
        return buildJsonObject { put("code", issue?.code?.let(::JsonPrimitive) ?: JsonNull) }
    }

    override suspend fun startup(): JsonObject {
        val game = handle ?: throw ToolFailure(AgentError.UNAVAILABLE)
        val session = game.startupSession
        val p = session?.snapshot() ?: game.startup.value
        val d = session?.diagnostics?.value
        return buildJsonObject {
            put("phase", p.phase.name)
            put("elapsedMs", p.elapsedMs)
            put("completed", p.completed)
            put("total", p.total)
            put("stalled", p.stalled)
            p.task?.let {
                put("task", it.id)
                put("kind", it.kind.name)
                it.mappedClassName?.let { name -> put("mappedClassName", name) }
            }
            if (d != null) {
                put("callbacks", d.completedCount)
                put("callbackErrors", d.failedCount)
                put("activeMods", JsonArray(d.activeMods.map { JsonPrimitive(it.id) }))
            }
        }
    }

    override suspend fun performance(): JsonObject {
        if (handle?.state?.value != LaunchState.GameRunning) throw ToolFailure(AgentError.UNAVAILABLE)
        return buildJsonObject {
            put("submittedFrames", Native.nativeSubmittedFrames())
            put("metrics", metrics())
        }
    }

    override suspend fun launch() = lifecycle.withLock {
        if (handle != null) throw ToolFailure(AgentError.BUSY)
        val config = launchConfig?.invoke() ?: throw ToolFailure(AgentError.UNAVAILABLE)
        if (config.versionId != id || config.gameDirectory != null) throw ToolFailure(AgentError.DENIED)
        val started = core.launch(config, startupOptions)
        handle = started
        onLaunch(started)
    }

    override suspend fun stop() = lifecycle.withLock {
        val game = handle ?: throw ToolFailure(AgentError.UNAVAILABLE)
        when (game.state.value) {
            is LaunchState.Crashed, is LaunchState.Exited -> throw ToolFailure(AgentError.UNAVAILABLE)
            else -> game.requestExit()
        }
    }

    override suspend fun read(setting: String): JsonObject = access(setting, null, null)
    override suspend fun update(setting: String, revision: String, value: JsonPrimitive): JsonObject =
        access(setting, revision, value)

    private suspend fun access(setting: String, revision: String?, value: JsonPrimitive?): JsonObject {
        val field = settings[setting] ?: throw ToolFailure(AgentError.DENIED)
        val editor = ModConfigs(app, id)
        try {
            var doc = editor.read(field.file)
            if (value != null) {
                if (doc.revision != revision) throw ToolFailure(AgentError.CONFLICT)
                if (!field.schema.accepts(value)) throw ToolFailure(AgentError.INVALID_ARGUMENTS)
                val typed: Any = if (value.isString) value.content else
                    value.booleanOrNull ?: value.longOrNull ?: value.doubleOrNull
                    ?: throw ToolFailure(AgentError.INVALID_ARGUMENTS)
                doc = editor.update(doc, mapOf(field.key to typed))
            }
            val current = doc.fields.firstOrNull { it.key == field.key }?.value
            val primitive = when (current) {
                is Boolean -> JsonPrimitive(current)
                is Number -> JsonPrimitive(current)
                is String -> JsonPrimitive(current)
                else -> throw ToolFailure(AgentError.UNAVAILABLE)
            }
            return settingValue(doc.revision, primitive)
        } catch (e: CancellationException) {
            throw e
        } catch (e: ToolFailure) {
            throw e
        } catch (e: Exception) {
            throw ToolFailure(when {
                e.message?.contains("[CONFIG_CHANGED]") == true -> AgentError.CONFLICT
                e.message?.contains("[CONFIG_BUSY]") == true -> AgentError.BUSY
                else -> AgentError.FAILED
            })
        }
    }
}

fun OpenCore.installRecipe(request: InstallRequest): suspend () -> String = {
    when (val terminal = installer.install(request).first { it is InstallEvent.Completed || it is InstallEvent.Failed }) {
        is InstallEvent.Completed -> terminal.versionId
        else -> throw ToolFailure(AgentError.FAILED)
    }
}
