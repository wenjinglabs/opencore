package io.opencore.headless

import android.app.Activity
import android.os.Bundle
import android.util.Log
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.WindowManager
import io.opencore.core.*
import io.opencore.openbridge.OpenBridgeRuntime
import kotlinx.coroutines.*

/** Disposable x64 test process. Keep a real EGL window inside the hidden emulator. */
class ProbeActivity : Activity(), SurfaceHolder.Callback {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var handle: LaunchHandle? = null
    private var runId = ""

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        runId = intent.getStringExtra("run").orEmpty()
        if (!runId.matches(Regex("[a-f0-9]{32}"))) return finish()
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        setContentView(SurfaceView(this).apply { holder.addCallback(this@ProbeActivity) })
    }

    private fun emit(event: String) { Log.i("OCHeadless", "$runId $event") }

    override fun surfaceCreated(holder: SurfaceHolder) {
        handle?.let { it.attachSurface(holder.surface); return }
        val id = intent.getStringExtra("instance") ?: return finish()
        val readyRequired = intent.getStringExtra("goal") == "ready"
        val renderer = when (intent.getStringExtra("renderer")) {
            "mobileglues" -> Renderer.MobileGlues
            "angle" -> Renderer.Angle
            else -> Renderer.Gl4es
        }
        emit("START")
        val core = OpenCore.create(applicationContext)
        OpenBridgeRuntime.initialize(applicationContext)
        val config = LaunchConfig(
            account = core.auth.offline("Steve"), versionId = id,
            renderer = renderer, allowRendererFallback = false,
            jvmArgs = OpenBridgeRuntime.gameJvmArgs(), optimizer = OptimizerConfig(),
        )
        val game = core.launch(config, StartupOptions.Builder()
            .mappings(ClassMappings.Mode.CACHE_ONLY).estimates(false).checkpoints(false).build())
        handle = game
        game.attachSurface(holder.surface)
        val session = requireNotNull(game.startupSession)
        scope.launch {
            game.logs.collect { line ->
                when {
                    line.contains("Failed to load required shader programs") -> emit("FAIL SHADERS")
                    line.contains("OutOfMemoryError: Java heap space") -> emit("FAIL JVM_HEAP")
                    line.contains("---- Minecraft Crash Report ----") -> emit("FAIL GAME_CRASH")
                }
            }
        }
        scope.launch {
            var previous: StartupProgress.Phase? = null
            var initialFrames = -1L
            var milestoneMs = 0L
            var reached = ""
            while (isActive) {
                val progress = session.progress.value
                val phase = progress.phase
                if (phase != previous) emit("PHASE $phase")
                previous = phase
                val milestone = when {
                    phase == StartupProgress.Phase.READY -> "ready"
                    !readyRequired && phase in StartupProgress.Phase.AUDIO..StartupProgress.Phase.TEXTURES -> "frames"
                    else -> ""
                }
                when (game.state.value) {
                    is LaunchState.Crashed, is LaunchState.Exited -> {
                        emit("FAIL EARLY_EXIT")
                        return@launch
                    }
                    LaunchState.GameRunning -> if (milestone.isNotEmpty()) {
                        val frames = Native.nativeSubmittedFrames()
                        if (milestone != reached) {
                            initialFrames = frames
                            milestoneMs = progress.elapsedMs - progress.phaseElapsedMs
                            reached = milestone
                        }
                        if (frames >= initialFrames + 3) {
                            val d = session.diagnostics.value
                            if (intent.getBooleanExtra("agent", false)) {
                                try {
                                    emit(checkAgent(applicationContext, core, game, id, frames, readyRequired))
                                } catch (e: CancellationException) {
                                    throw e
                                } catch (e: Exception) {
                                    val line = e.stackTrace.firstOrNull { it.fileName == "AgentProbe.kt" }?.lineNumber
                                    emit("AGENT_ERROR ${e.javaClass.simpleName} ${line ?: 0}")
                                    val reason = (e as? io.opencore.agent.ToolFailure)?.code?.name ?: "CHECK"
                                    emit("FAIL AGENT_$reason")
                                    game.requestExit()
                                    return@launch
                                }
                            }
                            emit("PASS $reached $frames $milestoneMs ${d.completedCount} ${d.failedCount} ${frames - initialFrames}")
                            game.requestExit()
                            return@launch
                        }
                    }
                    else -> Unit
                }
                delay(100)
            }
        }
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = Unit
    override fun surfaceDestroyed(holder: SurfaceHolder) { handle?.attachSurface(null) }
    override fun onDestroy() {
        scope.cancel()
        handle?.requestExit()
        super.onDestroy()
    }
}
