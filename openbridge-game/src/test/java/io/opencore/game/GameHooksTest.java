package io.opencore.game;

import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.List;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;
import static io.opencore.openbridge.GameProtocol.*;
import static org.junit.Assert.*;

/** Exercise the methods called by production hooks without loading Minecraft. */
public class GameHooksTest {
    private LoadController controller;
    private int[] report;

    @Before public void enter() throws ReflectiveOperationException {
        Field c = GameLoop.class.getDeclaredField("control");
        Field r = GameLoop.class.getDeclaredField("report");
        c.setAccessible(true);
        r.setAccessible(true);
        controller = (LoadController) c.get(null);
        report = (int[]) r.get(null);
        mode(RELIEF);
    }

    private void mode(int code) {
        assertTrue(controller.apply(new int[]{VERSION, 1, code, 0}, PLAYING, 6500, 400, 1024));
    }

    @After public void leave() {
        GameLoop.finishAmbientTick();
        controller.reset();
    }

    @Test public void countsAmbientWorkPerTickRatherThanPerBoundCheck() {
        int initial = report[AMBIENT_SAVED];
        for (int tick = 0; tick < 291; tick++) {
            int sampled = 0;
            while (sampled < GameLoop.ambient(667)) sampled++;
            GameLoop.finishAmbientTick();
            assertEquals(334, sampled);
        }
        assertEquals(291 * 333, report[AMBIENT_SAVED] - initial);
        mode(OFF);
        assertEquals(667, GameLoop.ambient(667));
        GameLoop.finishAmbientTick();
        assertEquals(291 * 333, report[AMBIENT_SAVED] - initial);
    }

    @Test public void crowdedSceneEventuallySchedulesAllSectionsAndManualOffRestoresBudgets() {
        int deferred = report[DEFERRED];
        List<Object> dirty = new ArrayList<>();
        for (int i = 0; i < 4096; ++i) dirty.add(new Object());
        for (int scan = 0; scan < 8 && !dirty.isEmpty(); ++scan) {
            GameLoop.beginScan();
            List<Object> batch = new ArrayList<>();
            for (Object entry : dirty) GameLoop.queue(batch, entry);
            assertTrue(batch.size() == 8 || batch.size() == dirty.size());
            dirty.removeAll(batch);
        }
        assertTrue(dirty.isEmpty());
        assertTrue(report[DEFERRED] > deferred);
        assertEquals(144.0, GameLoop.shadow(256.0), 0);
        assertEquals(24, GameLoop.sortDivisor(8));
        mode(BALANCED);
        assertEquals(256.0, GameLoop.shadow(256.0), 0);
        assertEquals(16, GameLoop.sortDivisor(8));
        mode(OFF);
        assertEquals(256.0, GameLoop.shadow(256.0), 0);
        assertEquals(8, GameLoop.sortDivisor(8));
        for (int i = 0; i < 256; ++i) assertTrue(GameLoop.queue(dirty, new Object()));
        assertEquals(256, dirty.size());
    }
}
