package io.opencore.agent

import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.*

/** One JSON-RPC message per call. The host owns the connection, authentication and framing. */
class McpAdapter(private val session: AgentSession) {
    companion object { const val VERSION = "2025-11-25" }
    private enum class Phase { NEW, INITIALIZING, READY }
    private var phase = Phase.NEW
    private val lock = Mutex()

    suspend fun handle(message: String): String? = lock.withLock {
        val input = try { parseJson(message) } catch (_: IllegalArgumentException) {
            return@withLock error(JsonNull, -32700, "Parse error")
        }
        val request = input as? JsonObject ?: return@withLock error(JsonNull, -32600, "Invalid Request")
        val id = request["id"]
        val method = request.string("method")
        if (request["jsonrpc"] != JsonPrimitive("2.0") || method == null ||
            id != null && (id !is JsonPrimitive || !id.isString && id.longOrNull == null))
            return@withLock error(JsonNull, -32600, "Invalid Request")

        val params = request.getOrDefault("params", EMPTY) as? JsonObject
        if (id == null) {
            // Never dispatch a tool from a notification.
            if (method == "notifications/initialized" && params != null && phase == Phase.INITIALIZING)
                phase = Phase.READY
            return@withLock null
        }
        if (params == null) return@withLock error(id, -32602, "Invalid params")
        if (method == "ping") return@withLock success(id, EMPTY)
        if (method == "initialize") {
            if (phase != Phase.NEW) return@withLock error(id, -32600, "Already initialized")
            val info = params["clientInfo"] as? JsonObject
            if (params.string("protocolVersion") == null || params["capabilities"] !is JsonObject ||
                info?.string("name") == null || info.string("version") == null)
                return@withLock error(id, -32602, "Invalid initialization")
            phase = Phase.INITIALIZING
            return@withLock success(id, buildJsonObject {
                put("protocolVersion", VERSION)
                putJsonObject("capabilities") { putJsonObject("tools") { put("listChanged", false) } }
                putJsonObject("serverInfo") { put("name", "opencore-agent"); put("version", "1.0.0") }
            })
        }
        if (phase != Phase.READY) return@withLock error(id, -32002, "Not initialized")
        when (method) {
            "tools/list" -> {
                if ("cursor" in params) return@withLock error(id, -32602, "Invalid cursor")
                success(id, buildJsonObject { put("tools", JsonArray(session.tools().map { it.mcp() })) })
            }
            "tools/call" -> {
                val name = params.string("name") ?: return@withLock error(id, -32602, "Missing tool name")
                val args = params.getOrDefault("arguments", EMPTY) as? JsonObject
                    ?: return@withLock error(id, -32602, "Invalid arguments")
                val result = session.call(name, args)
                if (result.error == AgentError.UNKNOWN_TOOL || result.error == AgentError.DENIED)
                    return@withLock error(id, -32602, "Unknown tool")
                success(id, buildJsonObject {
                    put("isError", !result.ok)
                    if (result.ok) put("structuredContent", result.value)
                    putJsonArray("content") {
                        addJsonObject {
                            put("type", "text")
                            put("text", result.error?.name ?: result.value.toString())
                        }
                    }
                })
            }
            else -> error(id, -32601, "Method not found")
        }
    }

    private fun JsonObject.string(key: String) = (get(key) as? JsonPrimitive)?.takeIf { it.isString }?.content

    private fun success(id: JsonElement, result: JsonObject) = buildJsonObject {
        put("jsonrpc", "2.0")
        put("id", id)
        put("result", result)
    }.toString()

    private fun error(id: JsonElement, code: Int, message: String) = buildJsonObject {
        put("jsonrpc", "2.0")
        put("id", id)
        putJsonObject("error") { put("code", code); put("message", message) }
    }.toString()
}
