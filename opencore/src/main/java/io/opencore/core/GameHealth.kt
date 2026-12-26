package io.opencore.core

import android.content.Context
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** [level] is ERROR, WARNING or REPAIRED. Use [code] for localization. */
data class GameIssue(val level: String, val code: String, val detail: String) {
    override fun toString() = "[$code] $detail"
}

object GameHealth {
    internal val io = Mutex()
    internal val active = AtomicBoolean()
    private fun decode(values: Array<String>) = values.asList().chunked(3) { GameIssue(it[0], it[1], it[2]) }

    /** Local cache preparation only. A launch always rechecks current inputs. */
    suspend fun prewarm(context: Context, versionId: String) = withContext(Dispatchers.IO) {
        Native.nativeWarmGame(context.filesDir.absolutePath, versionId)
    }

    /** Read-only by default. Only verified install inputs and runtime packs can be repaired. */
    suspend fun check(
        context: Context, versionId: String, gameDirectory: File? = null,
        repair: Boolean = false, runtimeSources: List<String> = emptyList(),
    ): List<GameIssue> = io.withLock {
        withContext(Dispatchers.IO) {
            decode(Native.nativeCheckGame(
                context.filesDir.absolutePath, versionId, gameDirectory?.absolutePath.orEmpty(),
                runtimeSources.joinToString("\n"), repair,
            ))
        }
    }

    /** Call after observing an abnormal process exit, before starting a new game. */
    suspend fun diagnoseLast(context: Context, versionId: String, gameDirectory: File? = null): GameIssue? =
        withContext(Dispatchers.IO) {
            decode(Native.nativeDiagnoseLast(
                context.filesDir.absolutePath, versionId, gameDirectory?.absolutePath.orEmpty(),
            )).firstOrNull()
        }

    /** Local diagnosis only. An unrecognized failure returns null. */
    fun diagnose(logTail: String): GameIssue? = decode(Native.nativeDiagnose(logTail.takeLast(65536))).firstOrNull()
}
