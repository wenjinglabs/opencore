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

/**
 * Options for the bundled, loader-agnostic game-JVM optimization agent
 * (`:opencore-optimizer`). The agent applies safe startup/render/thread-pool
 * tuning before Minecraft's main class runs and never overrides explicit `-D`
 * properties supplied by the host.
 */
data class OptimizerConfig(
    /** Defaults AWT to headless mode when not explicitly configured. */
    val headless: Boolean = true,
    /** Disables LWJGL per-call validation checks (`org.lwjgl.util.NoChecks`). */
    val lwjglNoChecks: Boolean = true,
    /**
     * `ForkJoinPool.commonPool` parallelism: `null` selects an automatic value
     * based on CPU count, `0` disables tuning, `1..64` sets it explicitly.
     */
    val parallelism: Int? = null,
    /** JVM GC/JIT profile applied through [Optimizer.jvmArgs]. */
    val profile: OptimizerProfile = OptimizerProfile.BALANCED,
    /** Boosts Minecraft's `Render thread` to display priority once it starts. */
    val boostRenderThread: Boolean = true,
    /** Logs a concise summary line to the game JVM stderr. */
    val verbose: Boolean = false,
)

/**
 * Access to the bundled Java optimization agent. Prefer setting
 * [LaunchConfig.optimizer]; hosts that build their own JVM command line can
 * append [jvmArgs] to `LaunchConfig.jvmArgs` manually.
 */
object Optimizer {
    private const val AGENT_ASSET = "optimizer/opencore-optimizer.jar"

    @Volatile
    private var installedAgent: File? = null

    @JvmStatic
    @Synchronized
    fun ensureAgent(context: Context): File {
        installedAgent?.let { if (it.isFile && it.length() > 0) return it }
        val target = File(context.filesDir, "opencore/optimizer/opencore-optimizer.jar")
        target.parentFile?.mkdirs()
        val temp = File(target.parentFile, "${target.name}.${System.nanoTime()}.tmp")
        try {
            context.assets.open(AGENT_ASSET).use { input ->
                temp.outputStream().use { output -> input.copyTo(output) }
            }
            if (!temp.renameTo(target)) {
                temp.delete()
                if (!target.isFile) error("cannot install optimizer agent")
            }
        } catch (error: Throwable) {
            temp.delete()
            throw error
        }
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
            OptimizerProfile.BALANCED -> buildList {
                add("-XX:+UseG1GC")
                add("-XX:+ParallelRefProcEnabled")
                if (abi == "x86_64") {
                    // Keep both compilation tiers and the requested maximum heap.
                    add("-XX:MaxGCPauseMillis=30")
                    // Reduce sudden heap growth during bursts of startup allocations.
                    add("-XX:GCTimeRatio=6")
                    add("-XX:MinHeapFreeRatio=15")
                    add("-XX:MaxHeapFreeRatio=35")
                } else {
                    add("-XX:MaxGCPauseMillis=50")
                }
            }
            OptimizerProfile.PERFORMANCE -> listOf(
                "-XX:+UseG1GC",
                "-XX:MaxGCPauseMillis=40",
                "-XX:+ParallelRefProcEnabled",
                "-XX:+DisableExplicitGC",
                "-XX:CICompilerCount=2",
            )
        }

    // Keep G1 adaptive below the ceiling. An explicit host sizing policy wins as a unit.
    internal fun compactFlags(profile: OptimizerProfile, abi: String, heap: Int?, host: List<String>): List<String> {
        if (profile != OptimizerProfile.BALANCED || abi != "x86_64" || heap == null || heap !in 768..1024 ||
            host.lastOrNull { it.startsWith("-Dopencore.optimizer.compactHeap=") } != "-Dopencore.optimizer.compactHeap=true" ||
            host.any { it.startsWith("-Xmx") || it.startsWith("-Xmn") || it.startsWith("-XX:MaxHeapSize=") ||
                it.startsWith("-XX:NewSize=") || it.startsWith("-XX:NewRatio=") || it.startsWith("-XX:MaxNewSize=") ||
                it.startsWith("-XX:G1NewSizePercent=") || it.startsWith("-XX:G1MaxNewSizePercent=") }) return emptyList()
        return listOf("-XX:MaxNewSize=96m", "-XX:+UseStringDeduplication")
    }

    internal fun merge(defaults: List<String>, host: List<String>): List<String> {
        if (host.isEmpty()) return defaults
        val alternateGc = host.any {
            it == "-XX:-UseG1GC" || (it.startsWith("-XX:+Use") && it.endsWith("GC") && it != "-XX:+UseG1GC")
        }
        val customRatio = host.any { it.startsWith("-XX:MinHeapFreeRatio=") || it.startsWith("-XX:MaxHeapFreeRatio=") }
        return defaults.filterNot { arg ->
            val key = arg.substringBefore('=')
            when {
                arg.startsWith("-javaagent:") -> false
                // A custom endpoint may conflict with the other default (min must be <= max).
                key.endsWith("HeapFreeRatio") -> alternateGc || customRatio
                alternateGc && key in setOf(
                    "-XX:MaxNewSize", "-XX:+UseStringDeduplication",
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
