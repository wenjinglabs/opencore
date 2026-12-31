package io.opencore.core

import android.view.Surface
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import java.io.File

/** Everything needed to start one game session. */
data class LaunchConfig(
    val account: Account,
    /** Id of an [InstalledVersion] (see [Installer.listInstalled]). */
    val versionId: String,
    val renderer: Renderer = Renderer.Angle,
    /**
     * When `true` (default) a missing/unusable renderer pack falls back through
     * the built-in matrix (MobileGlues -> GL4ES -> ANGLE -> Zink -> Turnip).
     * Set to `false` to fail strictly on the requested renderer.
     */
    val allowRendererFallback: Boolean = true,
    /** Appended to the JVM command line, e.g. "-Xmx2G". */
    val jvmArgs: List<String> = emptyList(),
    /**
     * Explicit game JVM heap cap in MiB (`-Xmx`). Ignored when [jvmArgs]
     * already contains an explicit `-Xmx` argument.
     */
    val memoryMb: Int? = null,
    /**
     * Internal render resolution scale in `0.5..1.0` (clamped). Values below
     * `1.0` render into a smaller EGL buffer that SurfaceFlinger upscales to
     * the screen, trading sharpness for frame rate.
     */
    val renderScale: Float = 1f,
    /** Overrides the per-version default game directory when set. */
    val gameDirectory: File? = null,
    /** Extra environment entries handed to the game process. */
    val extraEnv: Map<String, String> = emptyMap(),
    /**
     * Optional Java-agent optimization config. When non-null the core extracts
     * the bundled `:opencore-optimizer` agent and injects `-javaagent:...`
     * unless the host already supplied that agent in [jvmArgs].
     */
    val optimizer: OptimizerConfig? = null,
) {
    /** Diagnostic formatting must never dump host-supplied paths, arguments or identities. */
    override fun toString(): String =
        "LaunchConfig(account=<redacted>, versionId=<redacted>, renderer=<redacted>, " +
            "allowRendererFallback=$allowRendererFallback, jvmArgsCount=${jvmArgs.size}, " +
            "memoryMb=$memoryMb, renderScale=$renderScale, gameDirectorySet=${gameDirectory != null}, " +
            "extraEnvCount=${extraEnv.size}, optimizerSet=${optimizer != null})"
}

/** Lifecycle of a game session, observed via [LaunchHandle.state]. */
sealed interface LaunchState {
    /** Runtime packs / JVM image being prepared before the JVM starts. */
    data object PreparingRuntime : LaunchState

    /** JVM and game thread are starting up. */
    data object Launching : LaunchState

    /** The game reached its main loop and is rendering. */
    data object GameRunning : LaunchState

    /** The game terminated abnormally; [logTail] carries a diagnostic or fallback reason. */
    data class Crashed(val logTail: String?) : LaunchState {
        /** The host may deliberately inspect logTail; routine state dumps do not contain it. */
        override fun toString(): String = "Crashed(logTailPresent=${logTail != null})"
    }

    /** The game exited normally with the given process exit code. */
    data class Exited(val exitCode: Int) : LaunchState
}

private val DEFAULT_STARTUP = kotlinx.coroutines.flow.MutableStateFlow(StartupProgress(StartupProgress.Phase.CHECKING))

/**
 * A running (or finished) game session.
 *
 * The game renders into a [Surface] that the host provides — see the optional
 * `:opencore-compose` artifact for a ready-made `MinecraftSurface`.
 */
interface LaunchHandle {
    val state: StateFlow<LaunchState>
    /** Session diagnostics and runtime controls. Older handle implementations may expose only startup. */
    val startupSession: StartupSession? get() = null
    val startup: StateFlow<StartupProgress> get() = startupSession?.progress ?: DEFAULT_STARTUP

    /** Game stdout/stderr lines, also the assertion surface for headless E2E tests. */
    val logs: SharedFlow<String>

    /**
     * Attaches (or detaches, when `null`) the output surface the game renders
     * into. The host owns the surface lifecycle; call from the main thread.
     */
    fun attachSurface(surface: Surface?)

    /**
     * Asks the game to shut down gracefully. On Android the JVM runs in-process;
     * hosts that must outlive the game should host the game activity in its own
     * process (for example `android:process=":game"`).
     */
    fun requestExit()

    /**
     * Forces the JVM down; use after [requestExit] when the host needs a hard
     * stop. On Android this terminates the hosting process.
     */
    fun kill()
}
