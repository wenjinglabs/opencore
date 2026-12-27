package io.opencore.agent

import java.util.ArrayDeque
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.*

enum class Effect { READ, WRITE, INSTALL, LAUNCH, STOP }
enum class AgentError {
    UNKNOWN_TOOL, DENIED, INVALID_ARGUMENTS, APPROVAL_REQUIRED, REJECTED, UNAVAILABLE,
    CONFLICT, BUSY, FAILED, TIMEOUT, CANCELLED, CLOSED, INVALID_RESULT
}

class ToolFailure(val code: AgentError) : Exception(code.name)

data class AgentResult(val value: JsonObject = EMPTY, val error: AgentError? = null) {
    val ok get() = error == null
}

class AgentTool(
    val name: String,
    val description: String,
    val input: Schema = Schema.obj(),
    val effect: Effect = Effect.READ,
    val output: Schema? = null,
) {
    val functionName = name.replace('.', '_')
    init {
        require(name.matches(Regex("[A-Za-z][A-Za-z0-9_.-]{0,63}")))
        require(description.isNotBlank() && description.length <= 1024)
        require(input.isObject && output?.isObject != false)
    }

    fun function(): JsonObject = buildJsonObject {
        put("type", "function")
        putJsonObject("function") {
            put("name", functionName)
            put("description", description)
            put("parameters", input.json())
        }
    }

    fun mcp(): JsonObject = buildJsonObject {
        put("name", name)
        put("description", description)
        put("inputSchema", input.json())
        output?.let { put("outputSchema", it.json()) }
        putJsonObject("annotations") { put("readOnlyHint", effect == Effect.READ) }
    }
}

data class Approval(val principal: String, val tool: AgentTool, val arguments: JsonObject)
data class AuditEntry(
    val sequence: Long, val timeMs: Long, val principal: String, val tool: String,
    val effect: Effect?, val error: AgentError?, val elapsedMs: Long,
)

internal class Binding(
    val tool: AgentTool, val validate: (JsonObject) -> Boolean, val handler: suspend (JsonObject) -> JsonObject,
)

/** Host-owned registry. Existing sessions never acquire newly registered authority. */
class AgentRegistry {
    private val entries = linkedMapOf<String, Binding>()

    @Synchronized
    fun register(
        tool: AgentTool, validate: (JsonObject) -> Boolean = { true }, handler: suspend (JsonObject) -> JsonObject,
    ): AgentRegistry {
        require(entries.values.none { it.tool.functionName == tool.functionName }) { "Duplicate tool or function alias" }
        entries[tool.name] = Binding(tool, validate, handler)
        return this
    }

    @Synchronized
    fun tools(): List<AgentTool> = entries.values.map { it.tool }

    @Synchronized
    fun session(
        principal: String,
        grants: Set<String> = emptySet(),
        approve: (suspend (Approval) -> Boolean)? = null,
        onAudit: (AuditEntry) -> Unit = {},
        timeoutMs: Long = 30_000,
        historyLimit: Int = 128,
        recording: AgentRecording? = null,
    ): AgentSession {
        require(IDENTIFIER.matches(principal))
        require(entries.keys.containsAll(grants)) { "Unknown grant" }
        require(timeoutMs in 1..3_600_000 && historyLimit in 1..4096)
        return AgentSession(principal, entries.toMap(), grants.toSet(), approve, onAudit, timeoutMs, historyLimit, recording)
    }
}

/** One trusted principal. Calls serialize per session. Drop the session to change its grants. */
class AgentSession internal constructor(
    val principal: String,
    private val entries: Map<String, Binding>,
    private val grants: Set<String>,
    private val approve: (suspend (Approval) -> Boolean)?,
    private val onAudit: (AuditEntry) -> Unit,
    private val timeoutMs: Long,
    private val historyLimit: Int,
    private val recording: AgentRecording?,
) : AutoCloseable {
    private val serial = Mutex()
    private val history = ArrayDeque<AuditEntry>()
    private var sequence = 0L
    @Volatile private var closed = false

    fun tools(): List<AgentTool> = if (closed) emptyList() else
        entries.values.map { it.tool }.filter { it.name in grants }
    fun functions() = JsonArray(tools().map { it.function() })
    fun audit(): List<AuditEntry> = synchronized(history) { history.toList() }
    override fun close() { closed = true }

    suspend fun callFunction(alias: String, argumentsJson: String): AgentResult {
        val name = entries.values.firstOrNull { it.tool.functionName == alias }?.tool?.name
        return dispatch(name, argumentsJson)
    }

    suspend fun call(name: String, arguments: JsonObject = EMPTY): AgentResult =
        dispatch(name, arguments.toString())

    private suspend fun dispatch(name: String?, raw: String): AgentResult = serial.withLock {
        val binding = entries[name]
        val started = System.nanoTime()
        val at = System.currentTimeMillis()
        var result = AgentResult(error = AgentError.FAILED)
        var input: JsonObject? = null
        try {
            result = when {
                closed -> AgentResult(error = AgentError.CLOSED)
                binding == null -> AgentResult(error = AgentError.UNKNOWN_TOOL)
                name !in grants -> AgentResult(error = AgentError.DENIED)
                else -> {
                    val args = runCatching { parseJson(raw).jsonObject }.getOrNull()
                    if (args == null || !binding.tool.input.accepts(args) || !binding.validate(args))
                        AgentResult(error = AgentError.INVALID_ARGUMENTS)
                    else {
                        if (recording != null) input = parseJson(raw).jsonObject
                        withTimeoutOrNull(timeoutMs) { execute(binding, args) } ?: AgentResult(error = AgentError.TIMEOUT)
                    }
                }
            }
        } catch (e: CancellationException) {
            result = AgentResult(error = AgentError.CANCELLED)
            throw e
        } catch (e: ToolFailure) {
            result = AgentResult(error = e.code)
        } catch (_: Exception) {
            result = AgentResult(error = AgentError.FAILED)
        } finally {
            val event = AuditEntry(++sequence, at, principal, binding?.tool?.name ?: "<unknown>",
                binding?.tool?.effect, result.error, (System.nanoTime() - started) / 1_000_000)
            synchronized(history) {
                if (history.size == historyLimit) history.removeFirst()
                history.addLast(event)
            }
            if (input != null) recording?.append(event.tool, input, result)
            try { onAudit(event) } catch (_: Exception) { /* local entry remains available */ }
        }
        result
    }

    private suspend fun execute(binding: Binding, args: JsonObject): AgentResult {
        val tool = binding.tool
        if (tool.effect != Effect.READ) {
            val authorize = approve ?: return AgentResult(error = AgentError.APPROVAL_REQUIRED)
            if (!authorize(Approval(principal, tool, parseJson(args.toString()).jsonObject)))
                return AgentResult(error = AgentError.REJECTED)
        }
        currentCoroutineContext().ensureActive()
        if (closed) return AgentResult(error = AgentError.CLOSED)
        val value = binding.handler(args)
        currentCoroutineContext().ensureActive()
        val snapshot = runCatching { parseJson(value.toString(), 262144).jsonObject }.getOrNull()
        if (snapshot == null || tool.output?.accepts(snapshot) == false)
            return AgentResult(error = AgentError.INVALID_RESULT)
        return AgentResult(snapshot)
    }
}
