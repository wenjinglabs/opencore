package io.opencore.agent

import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.*

data class SimulatedSetting(val schema: Schema, val initial: JsonPrimitive)
data class GameSample(
    val phase: String,
    val elapsedMs: Long,
    val submittedFrames: Long = 0,
    val callbacks: Int = 0,
    val metrics: JsonObject = EMPTY,
    val crashCode: String? = null,
) {
    init {
        require(elapsedMs >= 0 && submittedFrames >= 0 && callbacks >= 0)
        require(phase.matches(Regex("[A-Z_]{1,40}")))
    }
}

/** Host-driven deterministic timeline. No Android context, timers, model, network or filesystem. */
class SimulatedGame(
    id: String,
    mcVersion: String,
    loader: String = "vanilla",
    jars: List<String> = emptyList(),
    settings: Map<String, SimulatedSetting> = emptyMap(),
    issues: List<String> = emptyList(),
    timeline: List<GameSample> = listOf(GameSample("JVM", 0), GameSample("READY", 1000, 12)),
) : AgentGame(id, mcVersion, loader, settings.mapValues { it.value.schema }) {
    private val lock = Mutex()
    private val names = jars.sorted()
    private val findings = issues.toList()
    private val samples = timeline.map { it.copy(metrics = parseJson(it.metrics.toString()).jsonObject) }
    private val values = settings.mapValues { it.value.initial }.toMutableMap()
    private var revision = 1L
    private var cursor = -1
    private var lastCrash: String? = null
    private var stopped = false
    private val running get() = !stopped && cursor in samples.indices && samples[cursor].crashCode == null

    init {
        require(samples.isNotEmpty() && samples.zipWithNext().all { (a, b) ->
            a.elapsedMs <= b.elapsedMs && a.submittedFrames <= b.submittedFrames && a.crashCode == null
        })
        require(values.all { (key, value) -> fields.getValue(key).accepts(value) })
    }

    override suspend fun mods() = names.toList()
    override suspend fun health() = buildJsonObject {
        putJsonArray("issues") {
            findings.forEach { code -> addJsonObject { put("level", "ERROR"); put("code", code) } }
        }
    }
    override suspend fun diagnose() = lock.withLock {
        buildJsonObject { put("code", lastCrash?.let(::JsonPrimitive) ?: JsonNull) }
    }
    override suspend fun launch() = lock.withLock {
        if (running) throw ToolFailure(AgentError.BUSY)
        if (findings.isNotEmpty()) throw ToolFailure(AgentError.FAILED)
        cursor = 0
        stopped = false
        lastCrash = samples.first().crashCode
    }
    suspend fun advance(): Boolean = lock.withLock {
        if (!running || cursor == samples.lastIndex) return@withLock false
        lastCrash = samples[++cursor].crashCode
        true
    }
    override suspend fun stop() = lock.withLock {
        if (!running) throw ToolFailure(AgentError.UNAVAILABLE)
        stopped = true
    }
    override suspend fun startup() = lock.withLock {
        if (cursor < 0) throw ToolFailure(AgentError.UNAVAILABLE)
        val sample = samples[cursor]
        buildJsonObject {
            put("phase", when {
                stopped -> "STOPPED"
                sample.crashCode != null -> "FAILED"
                else -> sample.phase
            })
            put("elapsedMs", sample.elapsedMs)
            put("callbacks", sample.callbacks)
            put("completed", 0)
            put("total", 0)
            put("stalled", false)
        }
    }
    override suspend fun performance() = lock.withLock {
        if (!running || samples[cursor].submittedFrames == 0L) throw ToolFailure(AgentError.UNAVAILABLE)
        buildJsonObject {
            put("submittedFrames", samples[cursor].submittedFrames)
            put("metrics", samples[cursor].metrics)
        }
    }
    private fun snapshot(key: String) = settingValue(revision.toString(),
        values[key] ?: throw ToolFailure(AgentError.DENIED))
    override suspend fun read(setting: String) = lock.withLock { snapshot(setting) }
    override suspend fun update(setting: String, revision: String, value: JsonPrimitive) = lock.withLock {
        if (running) throw ToolFailure(AgentError.BUSY)
        if (revision != this.revision.toString()) throw ToolFailure(AgentError.CONFLICT)
        if (fields[setting]?.accepts(value) != true) throw ToolFailure(AgentError.INVALID_ARGUMENTS)
        values[setting] = value
        this.revision++
        snapshot(setting)
    }
}
