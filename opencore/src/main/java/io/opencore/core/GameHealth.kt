package io.opencore.core

import android.content.Context
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.*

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
        prepareFabric(context, versionId)
    }

    internal suspend fun prepareFabric(context: Context, versionId: String): Unit = withContext(Dispatchers.IO) {
        if (Native.nativeAbi() != "x86_64" || active.get()) return@withContext
        try {
            FabricPreparation.begin(context, versionId)?.use { job ->
                val started = android.os.SystemClock.elapsedRealtime()
                val task = ProcessorService.ProcessorSpec(FabricPreparation.MAIN, job.classpath, job.args)
                val ok = withTimeoutOrNull(45000L) {
                    ProcessorService.runInIsolatedProcess(context, job.javaBinary, job.workingDirectory, listOf(task))
                    true
                }
                if (ok == true) job.publish()
                android.util.Log.i("OpenCorePrep", "elapsedMs=" + (android.os.SystemClock.elapsedRealtime() - started))
            }
        } catch (e: Exception) {
            if (e is CancellationException) throw e
            android.util.Log.w("OpenCorePrep", "Fabric fallback: " + e.javaClass.simpleName)
        }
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
