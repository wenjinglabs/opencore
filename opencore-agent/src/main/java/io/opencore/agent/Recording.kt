package io.opencore.agent

import kotlinx.serialization.json.*

data class RecordedStep(val tool: String, val arguments: JsonObject, val result: AgentResult)

/** Explicit opt-in. Unlike audit records, traces contain tool arguments and results. */
class AgentRecording(private val maxSteps: Int = 128, private val maxChars: Int = 1_048_576) {
    private val rows = mutableListOf<String>()
    private var chars = 64
    @Volatile var truncated = false
        private set

    init { require(maxSteps in 1..4096 && maxChars in 256..4_194_304) }

    @Synchronized internal fun append(name: String, args: JsonObject, result: AgentResult) {
        if (truncated) return
        val row = buildJsonObject {
            put("tool", name)
            put("arguments", args)
            put("value", result.value)
            result.error?.let { put("error", it.name) }
        }.toString()
        if (rows.size >= maxSteps || chars + row.length + 1 > maxChars) {
            truncated = true
            return
        }
        rows += row
        chars += row.length + 1
    }

    @Synchronized fun exportJson(): String =
        """{"format":1,"truncated":$truncated,"steps":[${rows.joinToString(",")}]}"""

    fun replay(): AgentReplay = AgentReplay.fromJson(exportJson())
}

/** A replay has no registry, backend or execution path. A mismatch never advances the cursor. */
class AgentReplay private constructor(private val steps: List<RecordedStep>) {
    var position: Int = 0
        private set
    val size get() = steps.size
    val finished get() = position == size
    fun rewind() { position = 0 }
    fun peek(): RecordedStep? = steps.getOrNull(position)
    fun next(): RecordedStep {
        val step = checkNotNull(peek()) { "Replay exhausted" }
        position++
        return step
    }
    fun expect(tool: String, arguments: JsonObject = EMPTY): AgentResult {
        val step = checkNotNull(peek()) { "Replay exhausted" }
        require(step.tool == tool && step.arguments == arguments) { "Replay mismatch at $position" }
        return next().result
    }

    companion object {
        fun fromJson(text: String): AgentReplay {
            // The trace envelope adds the document, steps array and step object.
            val doc = parseJson(text, 4_194_304, maxDepth = 35).jsonObject
            require(doc["format"] == JsonPrimitive(1) && doc["truncated"] == JsonPrimitive(false))
            val records = doc.getValue("steps").jsonArray
            require(records.size <= 4096)
            return AgentReplay(records.map { row ->
                val data = row.jsonObject
                val tool = data.getValue("tool").jsonPrimitive
                require(tool.isString && tool.content.matches(Regex("[A-Za-z][A-Za-z0-9_.-]{0,63}")))
                val error = data["error"]?.let { AgentError.valueOf(it.jsonPrimitive.content) }
                RecordedStep(tool.content, data.getValue("arguments").jsonObject,
                    AgentResult(data.getValue("value").jsonObject, error))
            })
        }
    }
}
