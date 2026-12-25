package io.opencore.core

import android.content.Context
import java.io.File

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
        return listOf("-javaagent:${jar.absolutePath}=$options")
    }
}
