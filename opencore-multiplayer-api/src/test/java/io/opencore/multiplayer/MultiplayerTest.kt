package io.opencore.multiplayer

import android.view.Surface
import io.opencore.core.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*
import org.junit.Assert.*
import org.junit.Test
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

class MultiplayerTest {
    private class FakeRoom : MultiplayerRoom {
        val calls = AtomicInteger()
        val released = CompletableDeferred<Unit>()
        override val status = MutableStateFlow(RoomStatus(RoomPhase.WAITING_FOR_LAN))
        override fun invitation(): RoomInvitation? = null
        override suspend fun publishLan(port: Int) {
            status.value = RoomStatus(RoomPhase.READY)
        }
        override fun close() {
            calls.incrementAndGet()
            released.complete(Unit)
        }
    }

    private class FakeGame : LaunchHandle {
        override val state = MutableStateFlow<LaunchState>(LaunchState.PreparingRuntime)
        override val logs = MutableSharedFlow<String>()
        var exits = 0
        var kills = 0
        override fun attachSurface(surface: Surface?) = Unit
        override fun requestExit() { exits++ }
        override fun kill() { kills++ }
    }

    private class Core : OpenCore {
        override val auth: Auth get() = error("unused")
        override val runtimePacks: RuntimePacks get() = error("unused")
        override val installer = object : Installer {
            override fun install(request: InstallRequest): Flow<InstallEvent> = error("unused")
            override fun installModpack(mrpack: File): Flow<InstallEvent> = error("unused")
            override fun remove(versionId: String) = error("unused")
            override fun listInstalled() = listOf(InstalledVersion("game", "1.20.1", ModLoader.Forge, File(".")))
        }
        override val events = MutableSharedFlow<CoreEvent>()
        var launchOptions: LaunchConfig? = null
        var fail = false
        val game = FakeGame()
        override fun launch(config: LaunchConfig): LaunchHandle {
            launchOptions = config
            check(!fail)
            return game
        }
    }

    private val core = Core()
    private val room = FakeRoom()
    private val config = LaunchConfig(Account.offline("Player"), "game", jvmArgs = listOf("-javaagent:existing.jar"))
    private val host = RoomRequest.Host("127.0.0.1", 4)
    private val multiplayer = core.multiplayer { target, _ ->
        assertEquals(GameTarget("1.20.1", "forge"), target)
        PreparedRoom(room, listOf("-javaagent:room.jar"))
    }

    @Test fun routingIsExplicitAndSessionScoped() = runBlocking {
        val selected = mutableListOf<RoomMode>()
        val provider = object : RoutedMultiplayerProvider {
            override fun forHosting(mode: RoomMode) = MultiplayerProvider { _, _ ->
                selected += mode
                PreparedRoom(FakeRoom())
            }
            override fun open(target: GameTarget, request: RoomRequest): PreparedRoom = error("unexpected fallback")
        }
        val direct = core.multiplayer(provider, RoomMode.P2P)
        val relay = core.multiplayer(provider, RoomMode.RELAY)
        assertTrue(selected.isEmpty())
        val first = relay.createRoom(config, host)
        val second = direct.createRoom(config, host)
        assertNotSame(first.room, second.room)
        assertEquals(listOf(RoomMode.RELAY, RoomMode.P2P), selected)
        first.requestExit()
        second.requestExit()
    }

    @Test fun invitationIsBoundedCopiedAndRedacted() {
        val bytes = "secret".toByteArray()
        val invitation = RoomInvitation(bytes)
        bytes.fill(0)
        invitation.export().fill(1)
        assertEquals("secret", String(invitation.export()))
        assertFalse(RoomRequest.Join(invitation).toString().contains("secret"))
        assertThrows(IllegalArgumentException::class.java) { RoomInvitation(ByteArray(8193)) }
        assertThrows(IllegalArgumentException::class.java) { RoomRequest.Host(" ", -1) }
    }

    @Test fun hostPreservesGameAndOtherAgents() = runBlocking {
        val handle = multiplayer.createRoom(config, host)
        assertSame(core.game.state, handle.state)
        assertSame(core.game.logs, handle.logs)
        assertSame(room, handle.room)
        assertEquals(config.jvmArgs + "-javaagent:room.jar", core.launchOptions!!.jvmArgs)
        assertEquals(listOf("-javaagent:existing.jar"), config.jvmArgs)
        assertSame(config.account, core.launchOptions!!.account)
        handle.room.publishLan(25565)
        assertEquals(RoomPhase.READY, room.status.value.phase)
        handle.requestExit()
        handle.kill()
        core.game.state.value = LaunchState.Exited(0)
        assertEquals(1, room.calls.get())
        assertEquals(1, core.game.exits)
        assertEquals(1, core.game.kills)
    }

    @Test fun joinReleasesAfterCrashWithoutSubscriber() = runBlocking {
        val guest = RoomRequest.Join(RoomInvitation(byteArrayOf(2)))
        multiplayer.joinRoom(config, guest)
        core.game.state.value = LaunchState.Crashed("crash")
        withTimeout(2000) { room.released.await() }
        assertEquals(1, room.calls.get())
    }

    @Test fun alreadyExitedGameReleasesRoom() = runBlocking {
        core.game.state.value = LaunchState.Exited(0)
        multiplayer.launch(config, host)
        withTimeout(2000) { room.released.await() }
        assertEquals(1, room.calls.get())
    }

    @Test fun synchronousLaunchFailureRollsBack() = runBlocking {
        core.fail = true
        val result = runCatching { multiplayer.launch(config, host) }
        assertTrue(result.exceptionOrNull() is IllegalStateException)
        assertEquals(1, room.calls.get())
    }

    @Test fun missingInstanceNeverOpensProvider() = runBlocking {
        val result = runCatching { multiplayer.launch(config.copy(versionId = "missing"), host) }
        assertEquals(RoomProblem.GAME_UNAVAILABLE, (result.exceptionOrNull() as RoomException).problem)
        assertEquals(0, room.calls.get())
        assertNull(core.launchOptions)
    }

    @Test fun inspectionDoesNotLaunchOrOpenARoom() = runBlocking {
        val invite = RoomInvitation(byteArrayOf(1))
        val rooms = core.multiplayer(object : MultiplayerProvider {
            override fun inspect(target: GameTarget, invitation: RoomInvitation?): RoomCapabilities {
                assertEquals(GameTarget("1.20.1", "forge"), target)
                assertSame(invite, invitation)
                return RoomCapabilities(true, false)
            }
            override fun open(target: GameTarget, request: RoomRequest): PreparedRoom =
                error("inspection must not open a room")
        })
        assertEquals(RoomCapabilities(true, false), rooms.inspect(config.versionId, invite))
        assertNull(core.launchOptions)
    }

    @Test fun invalidOptionsRollBackBeforeStarting() = runBlocking {
        val result = runCatching {
            core.multiplayer { _, _ -> PreparedRoom(room, listOf("-Xmx100m")) }.launch(config, host)
        }
        assertTrue(result.exceptionOrNull() is IllegalArgumentException)
        assertEquals(1, room.calls.get())
        assertNull(core.launchOptions)
    }

    @Test fun acceptsLocalBootstrapJarsOnly() = runBlocking {
        val prefix = "-Xbootclasspath/a:"
        val args = listOf(prefix + "/app/a.jar:/app/b.jar", "-Droom.enabled=true")
        val handle = core.multiplayer { _, _ -> PreparedRoom(room, args) }.launch(config, host)
        assertEquals(config.jvmArgs + args, core.launchOptions!!.jvmArgs)
        handle.kill()
        for (bad in listOf(prefix + "relative.jar", prefix + "https://host/a.jar",
            prefix + "/app/a.jar:", prefix + "/app/../a.jar", "-Xbootclasspath:/app/a.jar",
            "-Dfoo=bar\n-Xmx2G")) {
            val unused = FakeRoom()
            val failure = runCatching {
                core.multiplayer { _, _ -> PreparedRoom(unused, listOf(bad)) }.launch(config, host)
            }.exceptionOrNull()
            assertTrue(failure is IllegalArgumentException)
            assertEquals(1, unused.calls.get())
        }
    }

    @Test fun cancelledPreparationClosesBeforeGameStarts() = runBlocking {
        val entered = CompletableDeferred<Unit>()
        val resume = CountDownLatch(1)
        val attempt = async {
            core.multiplayer { _, _ ->
                entered.complete(Unit)
                check(resume.await(4, TimeUnit.SECONDS))
                PreparedRoom(room)
            }.launch(config, host)
        }
        withTimeout(2000) { entered.await() }
        attempt.cancel()
        resume.countDown()
        attempt.join()
        assertNull(core.launchOptions)
        assertEquals(1, room.calls.get())
    }
}
