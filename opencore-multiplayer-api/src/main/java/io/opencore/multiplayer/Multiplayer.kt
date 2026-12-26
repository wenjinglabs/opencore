package io.opencore.multiplayer

import io.opencore.core.LaunchConfig
import io.opencore.core.LaunchHandle
import io.opencore.core.LaunchState
import io.opencore.core.OpenCore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.concurrent.atomic.AtomicBoolean

/** Optional, process-local capability. There is no singleton registry and no implicit provider. */
fun OpenCore.multiplayer(provider: MultiplayerProvider): Multiplayer = Multiplayer(this, provider)

interface MultiplayerHandle : LaunchHandle {
    val room: MultiplayerRoom
}

class Multiplayer internal constructor(
    private val core: OpenCore,
    private val provider: MultiplayerProvider,
) {
    private fun target(versionId: String): GameTarget {
        val version = core.installer.listInstalled().singleOrNull { it.id == versionId }
            ?: throw RoomException(RoomProblem.GAME_UNAVAILABLE)
        return GameTarget(version.mcVersion, version.loader?.id)
    }

    /** May be called before the game process starts. Does not reserve a room. */
    suspend fun inspect(versionId: String, invitation: RoomInvitation? = null): RoomCapabilities =
        withContext(Dispatchers.IO) { provider.inspect(target(versionId), invitation) }

    suspend fun createRoom(config: LaunchConfig, host: RoomRequest.Host): MultiplayerHandle =
        launch(config, host)

    suspend fun joinRoom(config: LaunchConfig, guest: RoomRequest.Join): MultiplayerHandle =
        launch(config, guest)

    /** Prepare the room before compiling the JVM plan. Never mutate the caller's config. */
    suspend fun launch(config: LaunchConfig, request: RoomRequest): MultiplayerHandle {
        var opened: MultiplayerRoom? = null
        var started: LaunchHandle? = null
        try {
            return withContext(Dispatchers.IO) {
                val target = target(config.versionId)
                currentCoroutineContext().ensureActive()
                val prepared = provider.open(target, request)
                opened = prepared.room
                val args = prepared.jvmArgs
                require(args.all { option ->
                    (option.startsWith("-javaagent:") || option.startsWith("-D") ||
                        option.isLocalBootstrapPath()) &&
                        option.none { it == '\u0000' || it == '\n' || it == '\r' }
                }) { "Invalid multiplayer JVM option" }
                currentCoroutineContext().ensureActive()
                val game = core.launch(config.copy(jvmArgs = config.jvmArgs + args))
                started = game
                BoundHandle(game, prepared.room)
            }
        } catch (failure: Throwable) {
            // withContext can be cancelled while delivering the result to the caller.
            runCatching { opened?.close() }
            runCatching { started?.requestExit() }
            throw failure
        }
    }
}

// An Android runtime can require bootstrap visibility before premain. Accept
// append-only lists of absolute local JARs, never replace the boot class path.
private fun String.isLocalBootstrapPath(): Boolean {
    val prefix = "-Xbootclasspath/a:"
    return startsWith(prefix) && removePrefix(prefix).split(':').all {
        it.startsWith("/") && it.endsWith(".jar") && "/../" !in it
    }
}

private class BoundHandle(
    private val game: LaunchHandle,
    override val room: MultiplayerRoom,
) : MultiplayerHandle, LaunchHandle by game {
    private val closed = AtomicBoolean()

    private fun release() {
        if (closed.compareAndSet(false, true)) runCatching { room.close() }
    }

    // Observe terminal state even before the host has subscribed to the game.
    private val monitor =
        CoroutineScope(Dispatchers.Default).launch(start = CoroutineStart.UNDISPATCHED) {
            game.state.first { it is LaunchState.Exited || it is LaunchState.Crashed }
            release()
        }

    override fun requestExit() {
        monitor.cancel()
        release()
        game.requestExit()
    }

    override fun kill() {
        monitor.cancel()
        release()
        game.kill()
    }
}
