package io.opencore.core

import android.content.Context
import java.io.File

/** JVM tuning profile applied by [Optimizer.jvmArgs]. */
enum class OptimizerProfile {
    /** Java-agent defaults only; no extra GC/JIT flags. */
    COMPAT,
    /** G1 pause target and parallel reference processing; safe default. */
    BALANCED,
    /** Performance-oriented G1 target, explicit-GC suppression and fewer JIT threads. */
    PERFORMANCE,
}

/** Loader-independent options applied before Minecraft's main class. Host flags take precedence. */
data class OptimizerConfig(
    /** Defaults AWT to headless mode when not explicitly configured. */
    val headless: Boolean = true,
    /** Disables LWJGL per-call validation checks (`org.lwjgl.util.NoChecks`). */
    val lwjglNoChecks: Boolean = true,
    /** ForkJoinPool threads. Null means automatic, zero disables tuning, 1..64 selects a fixed size. */
    val parallelism: Int? = null,
    /** JVM GC/JIT profile applied through [Optimizer.jvmArgs]. */
    val profile: OptimizerProfile = OptimizerProfile.BALANCED,
    /** Boosts Minecraft's `Render thread` to display priority once it starts. */
    val boostRenderThread: Boolean = true,
    /** Logs a concise summary line to the game JVM stderr. */
    val verbose: Boolean = false,
)

/** Use [LaunchConfig.optimizer] or attach the bundled agent explicitly via [jvmArgs]. */
object Optimizer {
    private const val AGENT_ASSET = "optimizer/opencore-optimizer.jar"

    @Volatile private var installedAgent: File? = null

    @JvmStatic
    @Synchronized
    fun ensureAgent(context: Context): File {
        installedAgent?.let { if (it.isFile && it.length() > 0) return it }
        val target = File(context.filesDir, "opencore/optimizer/opencore-optimizer.jar")
        target.parentFile?.mkdirs()
        val temp = File(target.parentFile, "${target.name}.${System.nanoTime()}.tmp")
        try {
            context.assets.open(AGENT_ASSET).use { input -> temp.outputStream().use { input.copyTo(it) } }
            check(temp.renameTo(target) || target.isFile) { "cannot install optimizer agent" }
        } finally { temp.delete() }
        installedAgent = target
        return target
    }

    @JvmStatic
    @JvmOverloads
    fun jvmArgs(context: Context, config: OptimizerConfig = OptimizerConfig()): List<String> {
        val jar = ensureAgent(context)
        val options = listOf(
            "headless=${config.headless}",
            "lwjglNoChecks=${config.lwjglNoChecks}",
            "parallelism=${config.parallelism ?: "auto"}",
            "verbose=${config.verbose}",
        ).joinToString(";")
        return listOf("-javaagent:${jar.absolutePath}=$options") + flags(config.profile, Native.nativeAbi())
    }

    internal fun flags(profile: OptimizerProfile, abi: String): List<String> =
        when (profile) {
            OptimizerProfile.COMPAT -> emptyList()
            OptimizerProfile.BALANCED -> listOf("-XX:+UseG1GC", "-XX:+ParallelRefProcEnabled") +
                if (abi == "x86_64") listOf(
                    "-XX:MaxGCPauseMillis=30", "-XX:GCTimeRatio=6",
                    "-XX:MinHeapFreeRatio=15", "-XX:MaxHeapFreeRatio=35",
                ) else listOf("-XX:MaxGCPauseMillis=50")
            OptimizerProfile.PERFORMANCE -> listOf(
                "-XX:+UseG1GC", "-XX:MaxGCPauseMillis=40", "-XX:+ParallelRefProcEnabled",
                "-XX:+DisableExplicitGC", "-XX:CICompilerCount=2",
            )
        }

    // The launch planner can also see the installed profile and the actual game directory.
    internal fun deviceMemory(context: Context): Map<String, Any> = try {
        val manager = context.getSystemService(android.app.ActivityManager::class.java)
        val info = android.app.ActivityManager.MemoryInfo()
        checkNotNull(manager).getMemoryInfo(info)
        mapOf(
            "totalMb" to (info.totalMem shr 20), "availableMb" to (info.availMem shr 20),
            "thresholdMb" to (info.threshold shr 20), "low" to (info.lowMemory || manager.isLowRamDevice),
            "processors" to Runtime.getRuntime().availableProcessors(),
        )
    } catch (_: RuntimeException) { emptyMap() }

    internal fun merge(defaults: List<String>, host: List<String>, deferRatios: Boolean = false): List<String> {
        if (host.isEmpty() && !deferRatios) return defaults
        val alternateGc = host.any {
            it == "-XX:-UseG1GC" || (it.startsWith("-XX:+Use") && it.endsWith("GC") && it != "-XX:+UseG1GC")
        }
        val customRatio = host.any { it.startsWith("-XX:MinHeapFreeRatio=") || it.startsWith("-XX:MaxHeapFreeRatio=") }
        return defaults.filterNot { arg ->
            val key = arg.substringBefore('=')
            when {
                arg.startsWith("-javaagent:") -> false
                // A custom endpoint may conflict with the other default (min must be <= max).
                key.endsWith("HeapFreeRatio") -> deferRatios || alternateGc || customRatio
                alternateGc && key in setOf(
                    "-XX:+UseG1GC", "-XX:MaxGCPauseMillis", "-XX:+ParallelRefProcEnabled", "-XX:GCTimeRatio",
                ) -> true
                else -> host.any { existing ->
                    existing == key || existing.startsWith("$key=") ||
                        (key.startsWith("-XX:+") && existing == key.replaceFirst("+", "-"))
                }
            }
        } + host
    }
}
