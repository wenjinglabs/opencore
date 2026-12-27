package io.opencore.openbridge

import io.opencore.openbridge.GameProtocol.*
import org.junit.Assert.*
import org.junit.Test

class GamePerformanceTest {
    private fun state(
        p95: Int = 10000, frames: Int = 80, level: Int = 1, mode: GameMode = GameMode.AUTO,
        stage: GameStage = GameStage.PLAYING, revision: Int = 1, heap: Int = 480,
    ) = GameStatus(stage, mode, revision, level, frames, 500, p95, heap, 1024,
        0, 0, 0, 0, 0, 0, 0, 500L)

    private val cpu = FrameLoad(810, 30, 80, 10, 0)
    private val gpu = FrameLoad(420, 120, 80, 10, 6)

    @Test fun bottleneckRequiresEvidenceAndWaitIsDistinct() {
        assertNull(FrameLoad.read(null))
        assertNull(FrameLoad.read(intArrayOf(400, 10, 60, 10)))
        assertNull(FrameLoad.read(intArrayOf(400, 10, 60, 10, 12, 0)))
        assertNull(FrameLoad.read(intArrayOf(1001, 10, 60, 10, 0, 0)))
        assertEquals(cpu, FrameLoad.read(intArrayOf(810, 30, 80, 10, 0, 0)))
        assertEquals(GameBottleneck.RENDER_CPU, cpu.bottleneck)
        assertEquals(GameBottleneck.GPU_BACKLOG, gpu.bottleneck)
        assertEquals(GameBottleneck.MIXED, gpu.copy(renderThreadPermille = 770).bottleneck)
        assertEquals(GameBottleneck.UNKNOWN, FrameLoad(410, 12, 50, 0, 0).bottleneck)
        assertEquals(GameBottleneck.UNKNOWN, cpu.copy(submissions = 2).bottleneck)
        assertEquals(GameBottleneck.BALANCED, FrameLoad(450, 33, 61, 6, 0).bottleneck)
        assertEquals(GameBottleneck.PRESENT_WAIT, FrameLoad(315, 560, 60, 8, 0).bottleneck)
    }

    @Test fun aTieRollsBackAndCooldownPreventsOscillation() {
        val a = WorkAdvisor()
        repeat(7) { assertEquals(GameTrial.BASELINE, a.decide(state(), cpu).trial) }
        assertEquals(WorkPolicy.LIGHTER_SORTS, a.decide(state(), cpu).policy)
        repeat(5) { assertEquals(GameTrial.TESTING, a.decide(state(), cpu).trial) }
        val rejected = a.decide(state(), cpu)
        assertEquals(GameTrial.COOLDOWN, rejected.trial)
        assertEquals(1, rejected.rollbacks)
        assertEquals(WorkPolicy.DEFAULT, rejected.policy)
        repeat(40) { assertEquals(GameTrial.COOLDOWN, a.decide(state(), cpu).trial) }
        assertEquals(GameTrial.BASELINE, a.decide(state(), cpu).trial)
    }

    @Test fun sustainedGainCanBeKeptAndLaterReversed() {
        val a = WorkAdvisor()
        repeat(7) { a.decide(state(), gpu) }
        assertEquals(WorkPolicy.FEWER_UPLOADS, a.decide(state(), gpu).policy)
        repeat(5) { a.decide(state(8500, 96), gpu) }
        val check = a.decide(state(8500, 96), gpu)
        assertEquals(GameTrial.CONFIRMING, check.trial)
        assertEquals(WorkPolicy.DEFAULT, check.policy)
        repeat(5) { a.decide(state(), gpu) }
        val retained = a.decide(state(), gpu)
        assertEquals(GameTrial.RETAINED, retained.trial)
        assertEquals(10000, retained.baselineP95Us)
        assertEquals(8500, retained.testedP95Us)
        assertEquals(1, retained.accepted)
        assertEquals(GameTrial.RETAINED, a.decide(state(13000), gpu).trial)
        assertEquals(WorkPolicy.DEFAULT, a.decide(state(13000), gpu).policy)
    }

    @Test fun policiesRespectStagePressureManualChoiceAndRevision() {
        for (next in listOf(state(mode = GameMode.RELIEF), state(mode = GameMode.OFF),
                state(stage = GameStage.SCREEN), state(stage = GameStage.MENU),
                state(heap = 990), state(level = 0), state(revision = 2))) {
            val a = WorkAdvisor()
            repeat(8) { a.decide(state(), cpu) }
            assertEquals(WorkPolicy.DEFAULT, a.decide(next, cpu).policy)
        }
        val a = WorkAdvisor()
        repeat(18) {
            assertEquals(WorkPolicy.DEFAULT,
                a.decide(state(), FrameLoad(210, 730, 42, 6, 0)).policy)
        }
    }

    @Test fun slowerAverageCannotHideBehindBetterP95() {
        val a = WorkAdvisor()
        repeat(8) { a.decide(state(), cpu) }
        repeat(6) { a.decide(state(8000, 74), cpu) }
        assertEquals(1, a.decide(state(), cpu).rollbacks)
    }

    @Test fun naturalWorldLoadSettlingIsNotAWin() {
        val a = WorkAdvisor()
        repeat(8) { a.decide(state(), cpu) }
        repeat(6) { a.decide(state(8000, 90), cpu) }
        repeat(6) { a.decide(state(8000, 90), cpu) }
        val after = a.decide(state(), cpu)
        assertEquals(GameTrial.COOLDOWN, after.trial)
        assertEquals(0, after.accepted)
        assertEquals(1, after.rollbacks)
    }

    @Test fun lowMemoryThresholdDoesNotThrash() {
        val s = GameSession(1)
        s.updatePressure(2)
        assertEquals(2, s.pressure)
        repeat(5) {
            s.updatePressure(1)
            assertEquals(2, s.pressure)
            s.updatePressure(2)
        }
        repeat(3) { s.updatePressure(1) }
        assertEquals(1, s.pressure)
        s.updatePressure(0)
        assertEquals(0, s.pressure)
    }

    @Test fun v2BoundsCountersAndNeverChangesV1Shape() {
        val s = GameSession(1)
        val v = intArrayOf(PERF_VERSION, 1, AUTO, PLAYING, 1, 80, 500, 10000, 400, 1024,
            0, 0, 0, 0, 0, 0, 6, 15, 25, 30, 6, 9, 4, 2)
        assertEquals(PERF_REPORT_SIZE, v.size)
        val status = requireNotNull(s.accept(v, 1234))
        val perf = s.measure(v, status, cpu)
        assertEquals(1234L, perf.receivedAtMs)
        assertEquals(25, perf.textureHits)
        assertEquals(4, perf.coalescedDirtyMarks)
        assertEquals(2, perf.duplicateRebuildTasks)
        assertArrayEquals(intArrayOf(PERF_VERSION, 1, AUTO, 0, 0), s.reply(perf.decision))
        assertArrayEquals(intArrayOf(VERSION, 1, AUTO, 0), s.reply())
        for (index in listOf(MODEL_HITS, SHAPE_HITS, TEXTURE_HITS)) {
            assertNull(s.accept(v.copyOf().apply { this[index] = 9999 }, 0))
        }
        assertNull(s.accept(v.copyOf(REPORT_SIZE), 0))
    }
}
