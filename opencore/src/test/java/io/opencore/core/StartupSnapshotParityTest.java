package io.opencore.core;

import org.junit.Test;
import java.util.*;
import static org.junit.Assert.*;
import static io.opencore.core.StartupProgress.Phase.*;

public class StartupSnapshotParityTest {
    @Test public void sessionSnapshotCopiesOwnedCollectionsOnceAndPreservesAccumulatedPhaseAge() {
        EnumMap<StartupProgress.Phase, Long> times = new EnumMap<>(StartupProgress.Phase.class);
        times.put(JVM, 12L);
        times.put(MIXINS, 27L);
        ArrayDeque<StartupTask> recent = new ArrayDeque<>();
        StartupTask task = new StartupTask(StartupTask.Kind.CLASS, "example.Mod", "Mod",
                3, -1, MIXINS, 1, 0);
        recent.add(task);

        StartupProgress actual = StartupProgress.sessionSnapshot(MIXINS, 1, 0, 70, 9, 4,
                -1, 0, false, task, recent, times);
        assertEquals(Long.valueOf(36), actual.phaseTimesMs.get(MIXINS));
        assertEquals(Long.valueOf(12), actual.phaseTimesMs.get(JVM));
        assertEquals(Collections.singletonList(task), actual.recent);
        assertSame(task, actual.task);

        times.clear();
        recent.clear();
        assertEquals(Long.valueOf(36), actual.phaseTimesMs.get(MIXINS));
        assertEquals(Collections.singletonList(task), actual.recent);
        assertThrows(UnsupportedOperationException.class, () -> actual.recent.clear());
        assertThrows(UnsupportedOperationException.class, () -> actual.phaseTimesMs.clear());
    }
    @Test public void zeroAgeAddsCurrentPhaseOnlyToSessionSnapshot() {
        Map<StartupProgress.Phase, Long> empty = Collections.emptyMap();
        StartupProgress actual = StartupProgress.sessionSnapshot(CHECKING, 0, 0, 0, 0, 0,
                -1, 0, false, null, Collections.emptyList(), empty);
        assertEquals(Collections.singletonMap(CHECKING, 0L), actual.phaseTimesMs);
        StartupProgress original = new StartupProgress(CHECKING, 0, 0, 0, 0, 0,
                -1, 0, false, null, Collections.emptyList(), empty);
        assertTrue(original.phaseTimesMs.isEmpty());
    }
    @Test public void actualSessionRevisitsPhaseWithoutMutatingPriorSnapshot() throws Exception {
        java.nio.file.Path dir = java.nio.file.Files.createTempDirectory("startup-snapshot-test");
        java.util.concurrent.atomic.AtomicLong now = new java.util.concurrent.atomic.AtomicLong();
        StartupOptions options = StartupOptions.DEFAULT;
        StartupSession session = new StartupSession(options,
                new StartupHistory(dir.toFile(), "demo", null, options), now::get);
        try {
            now.set(10); session.phase(JVM);
            now.set(20); session.accept("Loading Minecraft 1.21.8");
            now.set(30); session.accept("Fabric is preparing JARs");
            now.set(40); session.accept("Loading Minecraft 1.21.8");
            now.set(50);
            StartupProgress before = session.snapshot();
            assertEquals(DISCOVERY, before.phase);
            assertEquals(Long.valueOf(20), before.phaseTimesMs.get(DISCOVERY));
            assertEquals(Long.valueOf(10), before.phaseTimesMs.get(REMAPPING));
            now.set(55); session.accept("[oc-item] CLASS 1 example.Mod");
            StartupProgress later = session.snapshot();
            assertEquals(MIXINS, later.phase);
            assertEquals(Long.valueOf(25), later.phaseTimesMs.get(DISCOVERY));
            assertEquals(Long.valueOf(20), before.phaseTimesMs.get(DISCOVERY));
            assertTrue(before.recent.isEmpty());
            assertEquals("example.Mod", later.recent.get(0).id);
            now.set(60); session.accept("[oc-item] READY");
            assertEquals(READY, session.snapshot().phase);
            now.set(70); session.accept("Starting integrated minecraft server");
            now.set(80); session.accept("[opencore-game] stage=1 applied=1");
            assertEquals(PLAYING, session.snapshot().phase);
            now.set(90); session.finish(false);
            assertEquals(STOPPED, session.snapshot().phase);
            assertEquals(MIXINS, later.phase);
            assertEquals("example.Mod", later.recent.get(0).id);
        } finally {
            session.finish(false);
            java.nio.file.Files.delete(dir);
        }
    }
}
