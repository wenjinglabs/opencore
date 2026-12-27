package io.opencore.agent

import kotlinx.serialization.json.*

/** A host-selected instance. The model never supplies a path, an account or JVM arguments. */
abstract class AgentGame(
    val id: String,
    val mcVersion: String,
    val loader: String,
    settings: Map<String, Schema> = emptyMap(),
) {
    internal val fields = settings.toMap()
    init {
        require(id.isNotBlank() && id.length <= 128 && '/' !in id && '\\' !in id && id != "." && id != "..")
        require(fields.keys.all(IDENTIFIER::matches))
    }
    abstract suspend fun mods(): List<String>
    abstract suspend fun health(): JsonObject
    abstract suspend fun diagnose(): JsonObject
    abstract suspend fun startup(): JsonObject
    abstract suspend fun performance(): JsonObject
    abstract suspend fun launch()
    abstract suspend fun stop()
    open suspend fun read(setting: String): JsonObject = throw ToolFailure(AgentError.UNAVAILABLE)
    open suspend fun update(setting: String, revision: String, value: JsonPrimitive): JsonObject =
        throw ToolFailure(AgentError.UNAVAILABLE)
}

internal fun JsonObject.text(key: String) = getValue(key).jsonPrimitive.content
internal fun settingValue(revision: String, value: JsonPrimitive) = buildJsonObject {
    put("revision", revision)
    put("value", value)
}

fun AgentRegistry.games(vararg games: AgentGame): AgentRegistry {
    val byId = games.associateBy { it.id }
    require(byId.isNotEmpty() && byId.size == games.size)
    val instance = Schema.choice(byId.keys)
    val target = Schema.obj("instance" to instance)
    fun game(args: JsonObject) = byId.getValue(args.text("instance"))

    register(AgentTool("instance.list", "List instances shared with this session.")) {
        buildJsonObject {
            putJsonArray("instances") {
                byId.values.forEach {
                    addJsonObject {
                        put("id", it.id)
                        put("mcVersion", it.mcVersion)
                        put("loader", it.loader)
                    }
                }
            }
        }
    }
    register(AgentTool("mod.list", "List top-level mod JAR filenames.", target)) {
        val names = game(it).mods()
        buildJsonObject { put("jars", JsonArray(names.map(::JsonPrimitive))) }
    }
    register(AgentTool("game.health.check", "Check local game files without repairing.", target)) { game(it).health() }
    register(AgentTool("game.crash.diagnose", "Get the last recognized crash code without raw logs.", target)) {
        game(it).diagnose()
    }
    register(AgentTool("game.startup.observe", "Get the latest startup snapshot.", target)) { game(it).startup() }
    register(AgentTool("game.performance.observe", "Read current game counters.", target)) { game(it).performance() }
    register(AgentTool("instance.launch", "Request launch with the host's settings.", target, Effect.LAUNCH)) {
        game(it).launch()
        buildJsonObject { put("requested", true) }
    }
    register(AgentTool("instance.stop", "Request graceful exit from a managed launch.", target, Effect.STOP)) {
        game(it).stop()
        buildJsonObject { put("requested", true) }
    }
    val keys = byId.values.flatMap { it.fields.keys }.toSet()
    if (keys.isEmpty()) return this
    val key = Schema.choice(keys)
    register(AgentTool("mod.config.list", "List allowed setting aliases and value schemas.", target)) { args ->
        JsonObject(game(args).fields.mapValues { it.value.json() })
    }
    register(AgentTool("mod.config.read", "Read one allowed value and its current revision.",
        Schema.obj("instance" to instance, "setting" to key))) { args ->
        val field = args.text("setting")
        val backend = game(args)
        if (field !in backend.fields) throw ToolFailure(AgentError.DENIED)
        backend.read(field)
    }
    val scalar = Schema.anyOf(Schema.text(8192), Schema.bool(), Schema.number(-1e100, 1e100))
    register(AgentTool("mod.config.update", "Update one allowed value at a known revision.",
        Schema.obj("instance" to instance, "setting" to key, "revision" to Schema.text(256, 1), "value" to scalar),
        Effect.WRITE), validate = { args ->
        game(args).fields[args.text("setting")]?.accepts(args.getValue("value")) == true
    }) { args ->
        game(args).update(args.text("setting"), args.text("revision"), args.getValue("value").jsonPrimitive)
    }
    return this
}

/** Only trusted recipes can create an instance. Rebuild the game roster after installation. */
fun AgentRegistry.installs(recipes: Map<String, suspend () -> String>): AgentRegistry {
    val known = recipes.toMap()
    require(known.keys.all(IDENTIFIER::matches))
    return register(AgentTool("instance.install", "Install one host-approved recipe.",
        Schema.obj("recipe" to Schema.choice(known.keys)), Effect.INSTALL)) { args ->
        val installed = known.getValue(args.text("recipe"))()
        buildJsonObject { put("instance", installed) }
    }
}
