package io.opencore.game;

import java.util.ArrayList;
import org.junit.After;
import org.junit.Test;

import static io.opencore.openbridge.GameProtocol.*;
import static org.junit.Assert.*;

public class RuntimePerformanceTest {
    @After public void cleanup() {
        Rebuilds.active = false;
        GameLoop.endScan();
    }

    @Test public void orderedIdentityPairsDistinguishFalseMissAndEqualButDistinctObjects() {
        StaticShapes.Table t = new StaticShapes.Table();
        String a = new String("a"), b = new String("b");
        assertEquals(-1, t.find(a, b));
        t.put(a, b, false);
        assertEquals(0, t.find(a, b));
        assertEquals(-1, t.find(b, a));
        assertEquals(-1, t.find(new String("a"), b));
        t.put(a, b, true);
        assertEquals(1, t.find(a, b));
        assertEquals(-1, StaticShapes.lookup(a, b, new Object()));
    }

    @Test public void collisionsCannotTurnIntoHits() {
        StaticShapes.Table t = new StaticShapes.Table();
        Object[] items = new Object[16384];
        Object b = new Object();
        for (int i = 0; i < items.length; ++i) t.put(items[i] = new Object(), b, (i & 1) != 0);
        int hits = 0;
        for (int i = 0; i < items.length; ++i) {
            int result = t.find(items[i], b);
            if (result == -1) continue;
            assertEquals(i & 1, result);
            ++hits;
        }
        assertTrue(hits > 0 && hits <= 4096);
    }

    @Test public void preserveUrgentUpgradeAndDirtyGeneration() {
        assertFalse(Rebuilds.merge(true, true, true));
        Rebuilds.active = true;
        assertFalse(Rebuilds.merge(false, false, false));
        assertFalse(Rebuilds.merge(false, false, true));
        assertFalse(Rebuilds.merge(true, false, true));
        assertTrue(Rebuilds.merge(true, false, false));
        assertTrue(Rebuilds.merge(true, true, false));
        assertTrue(Rebuilds.merge(true, true, true));
        assertFalse(Rebuilds.merge(false, true, true));
    }

    @Test public void queuesAreIsolatedPerListAndGeneration() {
        Rebuilds.active = true;
        var list = new ArrayList<>();
        Object first = new String("same");
        GameLoop.beginScan();
        assertTrue(GameLoop.queue(list, first));
        assertFalse(GameLoop.queue(list, first));
        assertTrue(GameLoop.queue(list, new String("same")));
        assertEquals(2, list.size());
        assertTrue(GameLoop.queue(new ArrayList<>(), first));
        GameLoop.endScan();
        GameLoop.beginScan();
        assertTrue(GameLoop.queue(list, first));
        Rebuilds.active = false;
        assertTrue(GameLoop.queue(list, first));
    }

    @Test public void protocolIsStrictAndTrialsCannotOverrideUserMode() {
        assertTrue(validReport(new int[]{VERSION,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0}));
        int[] v2 = new int[PERF_REPORT_SIZE];
        v2[0] = VERSION;
        assertFalse(validReport(v2));
        v2[0] = PERF_VERSION;
        assertTrue(validReport(v2));
        assertFalse(validReport(null));
        assertFalse(validReport(new int[0]));
        var c = new LoadController();
        int[] v = {PERF_VERSION, 1, AUTO, 0, 1};
        assertTrue(c.apply(v, PLAYING, 5000, 400, 1000));
        assertEquals(0, c.trial);
        assertTrue(c.apply(v, PLAYING, 5000, 400, 1000));
        assertEquals(1, c.trial);
        v[TRIAL] = 2;
        assertTrue(c.apply(v, PLAYING, 5000, 400, 1000));
        assertEquals(2, c.trial);
        assertTrue(c.apply(v, SCREEN, 5000, 400, 1000));
        assertEquals(0, c.trial);
        v[MODE] = OFF;
        assertTrue(c.apply(v, PLAYING, 5000, 400, 1000));
        assertEquals(0, c.trial);
        v[TRIAL] = 3;
        assertFalse(c.apply(v, PLAYING, 5000, 400, 1000));
    }
}
