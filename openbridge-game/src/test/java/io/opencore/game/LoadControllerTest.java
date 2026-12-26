package io.opencore.game;

import org.junit.Test;
import static io.opencore.openbridge.GameProtocol.*;
import static org.junit.Assert.*;

public class LoadControllerTest {
    private final LoadController c = new LoadController();
    private void sample(int p95, int used, int os) {
        assertTrue(c.apply(new int[]{VERSION, 1, AUTO, os}, PLAYING, p95, used, 1000));
    }

    @Test public void slowWindowsAndFastRecoveryHaveDifferentDwellTimes() {
        sample(26000, 510, 0);
        assertEquals(0, c.level);
        sample(26000, 510, 0);
        assertEquals(2, c.level);
        for (int i = 0; i < 7; i++) sample(6700, 560, 0);
        assertEquals(2, c.level);
        sample(6800, 560, 0);
        assertEquals(1, c.level);
        for (int i = 0; i < 8; i++) sample(6800, 560, 0);
        assertEquals(0, c.level);
        assertEquals(3, c.transitions);
    }

    @Test public void transientFramesDoNotOscillate() {
        for (int i = 0; i < 40; i++) {
            sample(25000, 520, 0);
            sample(6500, 460, 0);
        }
        assertEquals(0, c.transitions);
        sample(11500, 510, 0);
        sample(12500, 510, 0);
        assertEquals(1, c.level);
        assertEquals(1, c.transitions);
    }

    @Test public void vmAndAndroidPressureAlsoWorkWithFastFrames() {
        sample(5100, 420, 1);
        sample(5100, 420, 1);
        assertEquals(1, c.level);
        sample(5100, 420, 2);
        assertEquals(2, c.level);
        c.reset();
        sample(4800, 930, 0);
        assertEquals(2, c.level);
        c.reset();
        sample(5500, 750, 0);
        sample(5500, 750, 0);
        assertEquals(1, c.level);
    }

    @Test public void ackAndDisableOnMenusAndBadCommands() {
        assertTrue(c.apply(new int[]{VERSION, 20, RELIEF, 0}, PLAYING, 4000, 200, 1000));
        assertEquals(20, c.revision);
        assertEquals(2, c.level);
        assertTrue(c.apply(new int[]{VERSION, 20, RELIEF, 0}, SCREEN, 4000, 200, 1000));
        assertEquals(0, c.level);
        assertTrue(c.apply(new int[]{VERSION, 21, OFF, 2}, PLAYING, 30000, 990, 1000));
        assertEquals(0, c.level);
        assertEquals(21, c.revision);
        for (int[] bad : new int[][]{null, {}, {2, 22, 1, 1}, {1, 22, 9, 0}, {1, 22, 0, 4}}) {
            assertFalse(c.apply(bad, PLAYING, 26000, 820, 1000));
            assertEquals(OFF, c.mode);
            assertEquals(0, c.revision);
        }
    }

    @Test public void renderIntervalsArePerWindowAndIncludeTheTail() {
        FrameWindow w = new FrameWindow();
        long time = 0;
        assertFalse(w.record(time));
        for (int i = 0; i < 80; ++i) assertFalse(w.record(time += 5000000));
        for (int i = 0; i < 4; ++i) assertFalse(w.record(time += 20000000));
        assertTrue(w.record(time += 20000000));
        assertEquals(85, w.frames);
        assertEquals(20000, w.p95Micros);
        assertEquals(500, w.millis);
        w.clear();
        assertTrue(w.record(time + 500000000L));
        assertEquals(1, w.frames);
        assertEquals(100000, w.p95Micros);
    }

    @Test public void deferredChunksAlwaysHaveAnUnrestrictedScan() {
        for (int pass = 1; pass <= 8; pass++) {
            assertFalse(GameLoop.defer(0, pass, 999));
            assertFalse(GameLoop.defer(2, pass, 7));
            assertEquals(pass != 8, GameLoop.defer(2, pass, 8));
            assertFalse(GameLoop.defer(1, pass, 19));
            assertEquals(pass != 8, GameLoop.defer(1, pass, 20));
        }
    }

    @Test public void scratchIsExclusiveClearedAndBounded() {
        StagingList first = StagingList.acquire();
        assertNotSame(first, StagingList.acquire());
        first.add("one");
        String[] result = first.toArray(new String[0]);
        StagingList next = StagingList.acquire();
        assertSame(first, next);
        assertTrue(next.isEmpty());
        next.add("two");
        assertArrayEquals(new String[]{"one"}, result);
        for (int i = 0; i < 4096; i++) next.add("three");
        assertEquals(4097, next.toArray(new String[0]).length);
        assertNotSame(next, StagingList.acquire());
    }
}
