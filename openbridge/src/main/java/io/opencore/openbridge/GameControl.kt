package io.opencore.openbridge

import android.app.ActivityManager
import android.content.Context
import android.content.pm.ApplicationInfo
import android.os.SystemClock
import android.util.Log
import io.opencore.openbridge.GameProtocol.*
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

enum class GameMode(internal val code: Int) {
    AUTO(GameProtocol.AUTO), OFF(GameProtocol.OFF),
    BALANCED(GameProtocol.BALANCED), RELIEF(GameProtocol.RELIEF)
}

enum class GameStage { MENU, PLAYING, SCREEN }

/** Counters are cumulative within the current game JVM. FPS measures client renders. */
data class GameStatus(
    val stage: GameStage, val mode: GameMode, val appliedRevision: Int, val level: Int,
    val frames: Int, val windowMs: Int, val p95Micros: Int,
    val heapUsedMiB: Int, val heapLimitMiB: Int, val memoryPressure: Int,
    val deferredChunks: Int, val reusedBuffers: Int, val shadowChecks: Int,
    val ambientSamplesSaved: Int, val reducedSortPasses: Int, val transitions: Int,
    val receivedAtMs: Long,
) {
    val renderFps: Double get() = frames * 1000.0 / windowMs
}

/** Last-writer-wins command channel in the process hosting the game JVM. */
object GameControl {
    private val latest = MutableStateFlow<GameStatus?>(null)
    val status: StateFlow<GameStatus?> = latest.asStateFlow()
    private val telemetry = MutableStateFlow<GamePerformance?>(null)
    /** Optional v2 diagnostics. Null until an adapter with performance reporting is active. */
    val performance: StateFlow<GamePerformance?> = telemetry.asStateFlow()
    private var hasProbe = true
    @JvmStatic private external fun nativeFrameWindow(enabled: Boolean): IntArray?

    private fun sample(enabled: Boolean): FrameLoad? {
        if (!hasProbe) return null
        return try {
            FrameLoad.read(nativeFrameWindow(enabled))
        } catch (_: LinkageError) {
            hasProbe = false
            null
        }
    }

    private val io = CoroutineScope(Dispatchers.IO)
    private var serial = 0
    private var session: GameSession? = null
    private var manager: ActivityManager? = null
    private var debug = false
    private var nextSampleMs = 0L

    @Synchronized
    internal fun begin(context: Context, enabled: Boolean) {
        end()
        if (!enabled) return
        manager = context.getSystemService(ActivityManager::class.java)
        debug = context.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0
        session = GameSession(nextRevision())
    }

    /** Returns the revision to watch in status. Null means no adapter has reported yet. */
    @JvmStatic
    @Synchronized
    fun requestMode(mode: GameMode): Int? {
        val active = session ?: return null
        if (latest.value == null) return null
        val id = nextRevision()
        active.request(id, mode)
        return id
    }

    private fun nextRevision(): Int {
        serial = if (serial == Int.MAX_VALUE) 1 else serial + 1
        return serial
    }

    @Synchronized
    internal fun exchange(report: IntArray): IntArray? {
        val active = session ?: return null
        val now = SystemClock.elapsedRealtime()
        val state = active.accept(report, now) ?: return null
        val service = manager
        if (service != null && now >= nextSampleMs) {
            nextSampleMs = now + 2000
            // Never make ActivityManager binder calls from the render thread.
            io.launch {
                runCatching {
                    val info = ActivityManager.MemoryInfo()
                    service.getMemoryInfo(info)
                    active.updatePressure(GameSession.pressure(info.lowMemory, info.availMem, info.threshold))
                }
            }
        }
        latest.value = state
        if (debug) Log.d("OpenBridgeGame", state.toString())
        if (report[ABI] == PERF_VERSION) {
            val load = sample(state.stage == GameStage.PLAYING && state.mode != GameMode.OFF)
            val perf = active.measure(report, state, load)
            telemetry.value = perf
            if (debug) Log.d("OpenBridgeGame", "[oc-p0] ${perf.bottleneck} $perf")
            return active.reply(perf.decision)
        }
        return active.reply()
    }

    @Synchronized
    internal fun end() {
        session = null
        manager = null
        latest.value = null
        telemetry.value = null
        hasProbe = true
        nextSampleMs = 0
        debug = false
    }
}

internal class GameSession(private var revision: Int) {
    private var mode = GameMode.AUTO
    private val advisor = WorkAdvisor()
    @Volatile var pressure: Int = 0
    private var reliefSamples = 0

    // The OS can oscillate around the low-memory threshold. Enter immediately,
    // require consecutive healthier observations before releasing protection.
    @Synchronized
    fun updatePressure(value: Int) {
        if (value >= pressure || value == 0 || ++reliefSamples >= 3) {
            pressure = value
            reliefSamples = 0
        }
    }

    fun request(id: Int, value: GameMode) {
        mode = value
        revision = id
    }

    fun accept(r: IntArray, now: Long): GameStatus? {
        if (!validReport(r) || r.any { it < 0 } ||
            (r[ABI] == PERF_VERSION && (r[MODEL_HITS] > r[MODEL_READS] ||
                r[TEXTURE_HITS] > r[TEXTURE_READS] || r[SHAPE_HITS] > r[SHAPE_READS])) ||
            r[LEVEL] !in 0..2 || r[MILLIS] == 0 || r[MAX_MIB] == 0 || r[USED_MIB] > r[MAX_MIB]) return null
        val stage = when (r[STAGE]) {
            MENU -> GameStage.MENU
            PLAYING -> GameStage.PLAYING
            SCREEN -> GameStage.SCREEN
            else -> return null
        }
        val applied = GameMode.entries.firstOrNull { it.code == r[MODE] } ?: return null
        if (r[REVISION] == revision && applied != mode) return null
        return GameStatus(stage, applied, r[REVISION], r[LEVEL], r[FRAMES], r[MILLIS],
            r[P95_US], r[USED_MIB], r[MAX_MIB], pressure, r[DEFERRED], r[REUSES],
            r[SHADOW_CHECKS], r[AMBIENT_SAVED], r[SORT_PASSES], r[SWITCHES], now)
    }

    fun reply() = intArrayOf(VERSION, revision, mode.code, pressure)

    fun measure(r: IntArray, state: GameStatus, load: FrameLoad?) = GamePerformance(
        load, advisor.decide(state, load), r[MODEL_HITS], r[MODEL_READS], r[TEXTURE_HITS],
        r[TEXTURE_READS], r[SHAPE_HITS], r[SHAPE_READS], r[MERGED_MARKS], r[MERGED_TASKS],
        state.receivedAtMs,
    )

    fun reply(decision: PerformanceDecision) = intArrayOf(PERF_VERSION, revision, mode.code,
        pressure, if (mode == GameMode.AUTO) decision.policy.id else 0)

    companion object {
        fun pressure(low: Boolean, available: Long, threshold: Long) = when {
            low || available <= threshold -> 2
            available - threshold < 64L * 1024 * 1024 -> 1
            else -> 0
        }
    }
}
