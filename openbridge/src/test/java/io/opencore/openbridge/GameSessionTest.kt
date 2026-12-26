package io.opencore.openbridge

import io.opencore.openbridge.GameProtocol.*
import org.junit.Assert.*
import org.junit.Test

class GameSessionTest {
    private val report = intArrayOf(VERSION, 0, OFF, MENU, 0, 60, 500, 9000, 400, 1024, 0, 0, 0, 0, 0, 0)

    @Test fun requestAndAckAreSeparateAndLatestSelectionWins() {
        val channel = GameSession(1)
        val first = checkNotNull(channel.accept(report, 1000))
        assertEquals(0, first.appliedRevision)
        assertEquals(120.0, first.renderFps, 0.01)
        assertArrayEquals(intArrayOf(VERSION, 1, AUTO, 0), channel.reply())
        channel.request(2, GameMode.BALANCED)
        channel.request(3, GameMode.RELIEF)
        channel.pressure = 1
        assertArrayEquals(intArrayOf(VERSION, 3, RELIEF, 1), channel.reply())
        report[REVISION] = 2
        report[MODE] = BALANCED
        assertEquals(2, channel.accept(report, 1500)?.appliedRevision)
        report[REVISION] = 3
        assertNull(channel.accept(report, 2000))
        report[MODE] = RELIEF
        report[STAGE] = PLAYING
        report[LEVEL] = 2
        val ack = checkNotNull(channel.accept(report, 2500))
        assertEquals(GameMode.RELIEF, ack.mode)
        assertEquals(3, ack.appliedRevision)
        assertEquals(GameStage.PLAYING, ack.stage)
        assertEquals(2500L, ack.receivedAtMs)
    }

    @Test fun malformedReportsAreIgnored() {
        val channel = GameSession(1)
        assertNull(channel.accept(intArrayOf(), 0))
        for ((index, value) in listOf(ABI to 2, MODE to 9, STAGE to 4, LEVEL to 3, MILLIS to 0,
            USED_MIB to 1200, REUSES to -1)) {
            assertNull(channel.accept(report.copyOf().apply { this[index] = value }, 0))
        }
        assertNotNull(channel.accept(report, 1))
    }

    @Test fun memorySignalUsesActualPlatformThreshold() {
        val mb = 1024L * 1024
        assertEquals(2, GameSession.pressure(true, 500 * mb, 200 * mb))
        assertEquals(2, GameSession.pressure(false, 180 * mb, 200 * mb))
        assertEquals(1, GameSession.pressure(false, 250 * mb, 200 * mb))
        assertEquals(0, GameSession.pressure(false, 500 * mb, 200 * mb))
    }
}
