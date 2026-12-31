package io.opencore.core;

import org.junit.Test;
import java.util.*;
import static io.opencore.core.StartupProgress.Phase.*;
import static org.junit.Assert.*;

public class StartupReportTest {
    private static final String CANARY = "private-synthetic-canary";
    private static StartupProgress snapshot(long elapsed, long age, long idle, Map<StartupProgress.Phase, Long> times) {
        StartupTask task = new StartupTask(StartupTask.Kind.MOD, CANARY, CANARY, 1, 2,
                MIXINS, 1, 2, CANARY, 1, CANARY, CANARY, CANARY, CANARY);
        return new StartupProgress(MIXINS, 1, 2, elapsed, age, idle, -1, 0,
                true, task, Collections.singletonList(task), times);
    }

    @Test public void encodesOnlyFixedNumericObservationFields() {
        EnumMap<StartupProgress.Phase, Long> times = new EnumMap<>(StartupProgress.Phase.class);
        times.put(MIXINS, 5L);
        times.put(JVM, 10L);
        String json = StartupReport.encode(snapshot(20, 5, 2, times));
        assertEquals("{\"schema_version\":1,\"kind\":\"startup_observation\","
                + "\"clock\":\"monotonic_elapsed_ms\",\"phase\":\"MIXINS\",\"elapsed_ms\":20,"
                + "\"phase_elapsed_ms\":5,\"idle_ms\":2,\"stalled\":true,"
                + "\"phase_times_ms\":{\"JVM\":10,\"MIXINS\":5}}", json);
        assertFalse(json.contains(CANARY));
        assertFalse(json.contains("completed"));
        assertFalse(json.contains("task"));
    }

    @Test public void emptySnapshotAndLargeNumericValuesAreBounded() {
        assertEquals("{\"schema_version\":1,\"kind\":\"startup_observation\","
                + "\"clock\":\"monotonic_elapsed_ms\",\"phase\":\"CHECKING\",\"elapsed_ms\":0,"
                + "\"phase_elapsed_ms\":0,\"idle_ms\":0,\"stalled\":false,\"phase_times_ms\":{}}",
                StartupReport.encode(new StartupProgress(CHECKING)));
        long safe = 9_007_199_254_740_991L;
        Map<StartupProgress.Phase, Long> times = Collections.singletonMap(MIXINS, safe);
        String json = StartupReport.encode(snapshot(safe, safe, 0, times));
        assertTrue(json.contains("9007199254740991"));
        assertTrue(json.length() < 1024);
        assertFalse(json.contains(CANARY));
    }

    @Test public void rejectsInvalidOrOverflowingExternalObservation() {
        assertThrows(IllegalArgumentException.class, () -> StartupReport.encode(snapshot(-1, 0, 0, Collections.emptyMap())));
        assertThrows(IllegalArgumentException.class, () -> StartupReport.encode(snapshot(3, 4, 0, Collections.emptyMap())));
        assertThrows(IllegalArgumentException.class, () -> StartupReport.encode(snapshot(3, 1, -1, Collections.emptyMap())));
        assertThrows(IllegalArgumentException.class, () -> StartupReport.encode(snapshot(3, 1, 4, Collections.emptyMap())));
        assertThrows(IllegalArgumentException.class, () -> StartupReport.encode(snapshot(3, 1, 1, Collections.singletonMap(MIXINS, -1L))));
        Map<StartupProgress.Phase, Long> times = new EnumMap<>(StartupProgress.Phase.class);
        long safe = 9_007_199_254_740_991L;
        times.put(JVM, safe);
        times.put(MIXINS, 1L);
        assertThrows(IllegalArgumentException.class, () -> StartupReport.encode(snapshot(safe, 1, 1, times)));
        assertThrows(IllegalArgumentException.class, () -> StartupReport.encode(snapshot(Long.MAX_VALUE, 1, 1, Collections.emptyMap())));
        assertThrows(IllegalArgumentException.class, () -> StartupReport.encode(snapshot(8, 5, 1, Collections.singletonMap(MIXINS, 4L))));
        assertTrue(StartupReport.encode(snapshot(8, 5, 1, Collections.emptyMap())).contains("\"phase_times_ms\":{}"));
        times.clear();
        times.put(MIXINS, null);
        assertThrows(IllegalArgumentException.class, () -> StartupReport.encode(snapshot(3, 1, 1, times)));
    }
    @Test public void actualSessionCanExportWithoutSharingItsObservedTask() throws Exception {
        java.nio.file.Path dir = java.nio.file.Files.createTempDirectory("startup-report-test");
        java.util.concurrent.atomic.AtomicLong now = new java.util.concurrent.atomic.AtomicLong();
        StartupOptions options = StartupOptions.DEFAULT;
        StartupSession session = new StartupSession(options,
                new StartupHistory(dir.toFile(), "synthetic-instance", null, options), now::get);
        try {
            now.set(10); session.phase(JVM);
            now.set(20); session.accept("Loading Minecraft 1.21.8");
            now.set(25); session.accept("[oc-item] CLASS 1 example.PrivateCanary");
            now.set(40);
            String json = StartupReport.encode(session.snapshot());
            assertTrue(json.contains("\"phase\":\"MIXINS\""));
            assertTrue(json.contains("\"elapsed_ms\":40"));
            assertFalse(json.contains("PrivateCanary"));
            assertFalse(json.contains("synthetic-instance"));
            now.set(50); session.accept("[oc-item] READY");
            assertTrue(StartupReport.encode(session.snapshot()).contains("\"phase\":\"READY\""));
            now.set(80); session.finish(true);
            assertTrue(StartupReport.encode(session.snapshot()).contains("\"phase\":\"FAILED\""));
        } finally {
            session.finish(false);
            java.nio.file.Files.delete(dir);
        }
    }
}
