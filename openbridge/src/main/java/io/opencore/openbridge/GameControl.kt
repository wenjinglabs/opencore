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
                active.pressure = runCatching {
                    val info = ActivityManager.MemoryInfo()
                    service.getMemoryInfo(info)
                    GameSession.pressure(info.lowMemory, info.availMem, info.threshold)
                }.getOrDefault(0)
            }
        }
        latest.value = state
        if (debug) Log.d("OpenBridgeGame", state.toString())
        return active.reply()
    }

    @Synchronized
    internal fun end() {
        session = null
        manager = null
        latest.value = null
        nextSampleMs = 0
        debug = false
    }
}

internal class GameSession(private var revision: Int) {
    private var mode = GameMode.AUTO
    @Volatile var pressure: Int = 0

    fun request(id: Int, value: GameMode) {
        mode = value
        revision = id
    }

    fun accept(r: IntArray, now: Long): GameStatus? {
        if (r.size != REPORT_SIZE || r[ABI] != VERSION || r.any { it < 0 } ||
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

    companion object {
        fun pressure(low: Boolean, available: Long, threshold: Long) = when {
            low || available <= threshold -> 2
            available - threshold < 64L * 1024 * 1024 -> 1
            else -> 0
        }
    }
}
