package io.opencore.plugins

import io.opencore.agent.AgentRegistry
import io.opencore.agent.Schema
import java.security.MessageDigest
import kotlinx.serialization.json.*

internal val slug = Regex("[a-z][a-z0-9_-]{0,47}")
internal val fieldName = Regex("[A-Za-z][A-Za-z0-9_-]{0,47}")
internal val toolName = Regex("[A-Za-z][A-Za-z0-9_.-]{0,63}")
internal fun JsonObject.string(key: String) = (get(key) as? JsonPrimitive)?.takeIf { it.isString }?.content
    ?: throw IllegalArgumentException("Expected string: $key")
internal fun JsonObject.number(key: String) =
    (get(key) as? JsonPrimitive)?.takeUnless { it.isString }?.intOrNull
        ?: throw IllegalArgumentException("Expected integer: $key")
internal fun JsonObject.label(key: String, max: Int) = string(key).also {
    require(it.isNotBlank() && it.length <= max && it.none(Char::isISOControl)) { "Invalid $key" }
}
internal fun JsonObject.keysOnly(vararg names: String) {
    require(keys.all { it in names }) { "Unknown field" }
}
private fun JsonObject.items(key: String): List<JsonObject> {
    val list = get(key) as? JsonArray ?: throw IllegalArgumentException("Missing $key")
    require(list.size in 1..16)
    return list.map { it as? JsonObject ?: throw IllegalArgumentException("Expected object") }
}

data class PluginListing(
    val id: String, val version: Int, val publisher: String, val name: String, val sha256: String,
) {
    init {
        require(slug.matches(id) && slug.matches(publisher) && version > 0)
        require(name.isNotBlank() && name.length <= 80 && name.none(Char::isISOControl))
        require(sha256.matches(Regex("[0-9a-f]{64}")))
    }
}

data class PluginButton(val id: String, val title: String)
data class PluginCard(
    val listing: PluginListing, val description: String, val buttons: List<PluginButton>,
    val permissions: Set<String>, val enabled: Boolean, val previousVersion: Int?,
) {
    val canRollback get() = previousVersion != null
}

internal data class Action(val button: PluginButton, val steps: List<Instruction>)

/** A bounded UTF-8 document. Permissions are derived from its actual calls. */
class PluginPackage private constructor(
    val json: String, val id: String, val version: Int, val name: String, val description: String,
    internal val actions: Map<String, Action>,
) {
    val sha256 = MessageDigest.getInstance("SHA-256").digest(json.toByteArray())
        .joinToString("") { (it.toInt() and 255).toString(16).padStart(2, '0') }
    val permissions get() = actions.values.flatMap { action -> action.steps.filterIsInstance<Call>().map { it.tool } }.toSet()

    fun listing(publisher: String) = PluginListing(id, version, publisher, name, sha256)

    /** Reject unknown tools and statically invalid calls before switching revisions. */
    internal fun supportedBy(registry: AgentRegistry): Boolean {
        val tools = registry.tools().associate { it.name to it.input }
        return actions.values.all { action ->
            action.steps.filterIsInstance<Call>().all { call ->
                val schema = tools[call.tool] ?: return false
                if (call.args.values.none { it is JsonObject }) schema.accepts(call.args)
                else {
                    val shape = schema.json()
                    val keys = shape.getValue("properties").jsonObject.keys
                    keys.containsAll(call.args.keys) && shape.getValue("required").jsonArray.all {
                        it.jsonPrimitive.content in call.args
                    }
                }
            }
        }
    }

    companion object {
        const val MAX_BYTES = 65_536
        fun parse(json: String): PluginPackage {
            require(json.length <= MAX_BYTES && json.encodeToByteArray(throwOnInvalidSequence = true).size <= MAX_BYTES)
            val doc = Schema.parseObject(json)
            doc.keysOnly("api", "id", "version", "name", "description", "actions")
            require(doc.number("api") == 1) { "Unsupported plugin API" }
            val id = doc.string("id").also { require(slug.matches(it)) }
            val version = doc.number("version").also { require(it > 0) }
            val actions = doc.items("actions").map { action ->
                action.keysOnly("id", "title", "steps", "script")
                require(("steps" in action) xor ("script" in action))
                val button = PluginButton(action.string("id"), action.label("title", 80))
                require(slug.matches(button.id))
                if ("script" in action) return@map Action(button, compileScript(action.string("script")))
                Action(button, action.items("steps").map { step ->
                    step.keysOnly("tool", "args")
                    val tool = step.string("tool")
                    require(toolName.matches(tool))
                    val args = step.getOrDefault("args", JsonObject(emptyMap())) as? JsonObject
                        ?: throw IllegalArgumentException("Invalid args")
                    Call(tool, args)
                })
            }
            val byId = actions.associateBy { it.button.id }
            require(actions.size == byId.size) { "Duplicate action" }
            return PluginPackage(json, id, version, doc.label("name", 80),
                if ("description" in doc) doc.label("description", 512) else "", byId)
        }
    }
}
