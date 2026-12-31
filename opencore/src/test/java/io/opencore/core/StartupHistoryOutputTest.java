package io.opencore.core;

import java.io.*;
import java.lang.reflect.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.MessageDigest;
import java.util.*;
import java.util.stream.Collectors;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import static io.opencore.core.StartupProgress.Phase.*;
import static org.junit.Assert.*;

public class StartupHistoryOutputTest {
    @Rule public TemporaryFolder temp = new TemporaryFolder();

    private static final int MAX = 256 * 1024;
    private static final int FORMAT = 0x4f435301, WITH_MODS = 0x4f435303;

    // An independent valid-wire reference, using the JDK's ordinary modified UTF encoder.
    private static void referenceTimes(DataOutputStream out, Map<StartupProgress.Phase, Long> times)
            throws IOException {
        out.writeByte(times.size());
        for (Map.Entry<StartupProgress.Phase, Long> time : times.entrySet()) {
            out.writeUTF(time.getKey().name());
            out.writeLong(time.getValue());
        }
    }

    private static void referenceTask(DataOutputStream out, StartupTask task) throws IOException {
        out.writeUTF(task.kind.name());
        out.writeUTF(task.id);
        out.writeUTF(task.displayName);
        out.writeLong(task.startedMs);
        out.writeLong(task.durationUs);
        out.writeUTF(task.phase.name());
        out.writeInt(task.index);
        out.writeInt(task.total);
        out.writeBoolean(task.mappedClassName != null);
        if (task.mappedClassName != null) out.writeUTF(task.mappedClassName);
        out.writeInt(task.token);
        out.writeUTF(task.loader == null ? "" : task.loader);
        out.writeUTF(task.stage == null ? "" : task.stage);
        out.writeUTF(task.modVersion == null ? "" : task.modVersion);
        out.writeUTF(task.errorClass == null ? "" : task.errorClass);
    }

    private static byte[] reference(StartupProgress p) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (DataOutputStream out = new DataOutputStream(bytes)) {
            out.writeInt(WITH_MODS);
            out.writeUTF(p.phase.name());
            out.writeInt(p.completed);
            out.writeInt(p.total);
            out.writeLong(p.elapsedMs);
            out.writeLong(p.phaseElapsedMs);
            out.writeLong(p.idleMs);
            out.writeLong(p.remainingMs);
            out.writeInt(p.historySamples);
            out.writeBoolean(p.stalled);
            referenceTimes(out, p.phaseTimesMs);
            out.writeBoolean(p.task != null);
            if (p.task != null) referenceTask(out, p.task);
            out.writeByte(p.recent.size());
            for (StartupTask t : p.recent) referenceTask(out, t);
        }
        return bytes.toByteArray();
    }

    private static StartupTask item(String id) {
        return new StartupTask(StartupTask.Kind.MOD, id, "Mod", 5, 9, COMMON_MODS,
                1, 2, "example.Mapped", 7, "fabric", "main", "1.0", null);
    }

    private static StartupProgress progress(StartupTask active, List<StartupTask> recent) {
        Map<StartupProgress.Phase, Long> times = new EnumMap<>(StartupProgress.Phase.class);
        times.put(JVM, 12L);
        times.put(COMMON_MODS, 5L);
        return new StartupProgress(COMMON_MODS, 1, 2, 20, 5, 1, -1, 2, true,
                active, recent, times);
    }

    private static StartupProgress atSize(int target) throws IOException {
        List<StartupTask> recent = new ArrayList<>();
        for (int i = 0; i < 5; i++) recent.add(item(""));
        int remaining = target - reference(progress(null, recent)).length;
        if (remaining < 0) throw new AssertionError("Target too small");
        for (int i = 0; i < recent.size(); i++) {
            int count = Math.min(remaining, 65535);
            recent.set(i, item("a".repeat(count)));
            remaining -= count;
        }
        StartupProgress result = progress(null, recent);
        assertEquals(0, remaining);
        assertEquals(target, reference(result).length);
        return result;
    }

    @Test public void completeWireAndRoundTripKeepOriginalModifiedUtfAndOptionalFields() throws Exception {
        String unusual = "latin" + '\0' + "\u4e2d\ud83d\ude00\ud800X\udc00";
        StartupTask active = new StartupTask(StartupTask.Kind.MOD, unusual, unusual, 3, -1,
                CLIENT_MODS, 1, 7, unusual, 19, "forge", "client_setup", unusual, unusual);
        StartupTask quiet = new StartupTask(StartupTask.Kind.RESOURCE, "example:resource", "",
                6, 2, RESOURCES, 0, 0);
        for (StartupProgress p : Arrays.asList(new StartupProgress(CHECKING),
                progress(active, Arrays.asList(quiet, active)),
                progress(null, Collections.singletonList(item("\0".repeat(32767) + "x"))),
                progress(null, Collections.singletonList(item("\u0800".repeat(21845)))))) {
            byte[] actual = StartupHistory.encode(p);
            assertArrayEquals(reference(p), actual);
            StartupProgress decoded = StartupHistory.decode(actual);
            assertNotNull(decoded);
            assertArrayEquals(actual, StartupHistory.encode(decoded));
        }
    }

    @Test public void aggregateLimitIncludesMagicAndEveryField() throws Exception {
        for (int size : new int[]{MAX - 1, MAX}) {
            StartupProgress p = atSize(size);
            byte[] actual = StartupHistory.encode(p);
            assertEquals(size, actual.length);
            assertArrayEquals(reference(p), actual);
            assertNotNull(StartupHistory.decode(actual));
        }
        StartupProgress tooLarge = atSize(MAX + 1);
        assertThrows(IOException.class, () -> StartupHistory.encode(tooLarge));
        StartupTask large = item("a".repeat(65535));
        // The same task object repeated 128 times has a logical wire of over 8 MiB;
        // each individual modified-UTF string remains valid.
        StartupProgress aggregate = progress(null, Collections.nCopies(128, large));
        assertThrows(IOException.class, () -> StartupHistory.encode(aggregate));
        StartupProgress overCount = progress(null, Collections.nCopies(129, item("x")));
        assertThrows(IOException.class, () -> StartupHistory.encode(overCount));
        StartupProgress tooLongUtf = progress(null, Collections.singletonList(item("\u0800".repeat(21846))));
        assertThrows(UTFDataFormatException.class, () -> StartupHistory.encode(tooLongUtf));
    }

    private static void directoryEquals(Path directory, String... names) throws IOException {
        Set<String> expected = new HashSet<>(Arrays.asList(names));
        try (java.util.stream.Stream<Path> paths = Files.list(directory)) {
            assertEquals(expected, paths.map(x -> x.getFileName().toString()).collect(Collectors.toSet()));
        }
    }

    @Test public void oversizedCheckpointNeverReplacesExistingLastAndLeavesNoTemp() throws Exception {
        File root = temp.getRoot();
        StartupHistory history = new StartupHistory(root, "demo", null, StartupOptions.DEFAULT);
        Path directory = root.toPath().resolve("opencore/startup");
        Path latest = directory.resolve("demo.last");
        StartupProgress oversized = atSize(MAX + 1);
        history.checkpoint(oversized);
        directoryEquals(directory);
        assertFalse(Files.exists(latest));
        StartupProgress max = atSize(MAX);
        byte[] last = reference(max);
        history.checkpoint(max);
        assertArrayEquals(last, Files.readAllBytes(latest));
        assertNotNull(StartupHistory.last(root, "demo"));
        directoryEquals(directory, "demo.last");
        for (StartupProgress p : Arrays.asList(oversized,
                progress(null, Collections.nCopies(128, item("a".repeat(65535)))),
                progress(null, Collections.singletonList(item("\u0800".repeat(21846)))),
                progress(null, Collections.nCopies(129, item("x"))))) {
            history.checkpoint(p);
            assertArrayEquals(last, Files.readAllBytes(latest));
            directoryEquals(directory, "demo.last");
        }
        // A later ordinary checkpoint still publishes normally.
        StartupProgress small = new StartupProgress(CHECKING);
        history.checkpoint(small);
        assertArrayEquals(reference(small), Files.readAllBytes(latest));
        directoryEquals(directory, "demo.last");
    }

    @Test public void etaWireAndEstimateRemainUnchanged() throws Exception {
        File root = temp.getRoot();
        StartupOptions options = new StartupOptions.Builder().historyKey("authored-fixture").build();
        StartupHistory history = new StartupHistory(root, "demo", null, options);
        history.load();
        Map<StartupProgress.Phase, Long> times = new EnumMap<>(StartupProgress.Phase.class);
        times.put(JVM, 10L);
        times.put(READY, 0L);
        history.learn(new StartupProgress(READY, 0, 0, 10, 0, 0, -1, 0, false,
                null, Collections.emptyList(), times));

        // Independently reconstruct the unchanged ETA fingerprint for empty authored paths.
        File game = new File(root, "instances/demo/.minecraft");
        MessageDigest hash = MessageDigest.getInstance("SHA-256");
        hash.update((options.historyKey + "\0" + game.getCanonicalPath()).getBytes(StandardCharsets.UTF_8));
        for (String name : Arrays.asList("launch-profile.json", "instance.json"))
            hash.update(("\0" + name + "\0" + 0 + "\0" + 0).getBytes(StandardCharsets.UTF_8));
        ByteArrayOutputStream expected = new ByteArrayOutputStream();
        try (DataOutputStream out = new DataOutputStream(expected)) {
            out.writeInt(FORMAT);
            out.write(hash.digest());
            out.writeByte(1);
            referenceTimes(out, times);
        }
        Path directory = root.toPath().resolve("opencore/startup");
        Path eta = directory.resolve("demo.eta");
        assertArrayEquals(expected.toByteArray(), Files.readAllBytes(eta));
        directoryEquals(directory, "demo.eta");
        StartupHistory reopened = new StartupHistory(root, "demo", null, options);
        reopened.load();
        assertEquals(1, reopened.samples());
        assertEquals(7L, reopened.remaining(JVM, 3));
        history.checkpoint(atSize(MAX + 1));
        assertArrayEquals(expected.toByteArray(), Files.readAllBytes(eta));
        directoryEquals(directory, "demo.eta");
    }

    private static OutputStream output(String nested, Class<?>[] types, Object... args) throws Exception {
        Class<?> type = Class.forName(StartupHistory.class.getName() + "$" + nested);
        Constructor<?> ctor = type.getDeclaredConstructor(types);
        ctor.setAccessible(true);
        return (OutputStream) ctor.newInstance(args);
    }

    private static final class Sink extends OutputStream {
        int bytes, requested, calls, flushes, closes;
        boolean partialFailure;
        @Override public void write(int value) throws IOException {
            calls++;
            requested++;
            bytes++;
            if (partialFailure) throw new IOException("injected");
        }
        @Override public void write(byte[] data, int offset, int length) throws IOException {
            calls++;
            requested += length;
            bytes += partialFailure ? Math.min(1, length) : length;
            if (partialFailure) throw new IOException("injected");
        }
        @Override public void flush() { flushes++; }
        @Override public void close() { closes++; }
    }

    @Test public void fileLimiterRefusesWholeInvalidBulkBeforeForwardIncludingExactMax() throws Exception {
        Sink sink = new Sink();
        OutputStream limited = output("BoundedOutput", new Class<?>[]{OutputStream.class}, sink);
        DataOutputStream out = new DataOutputStream(limited);
        out.writeInt(WITH_MODS);
        assertEquals(4, sink.bytes);
        byte[] data = new byte[MAX - 3];
        out.write(data, 1, MAX - 5);
        assertEquals(MAX - 1, sink.bytes);
        int calls = sink.calls;
        assertThrows(IOException.class, () -> limited.write(data, 0, 2));
        assertThrows(IndexOutOfBoundsException.class, () -> limited.write(data, -1, 1));
        assertThrows(IndexOutOfBoundsException.class, () -> limited.write(data, 0, -1));
        assertThrows(IndexOutOfBoundsException.class, () -> limited.write(data, Integer.MAX_VALUE, 1));
        assertThrows(IndexOutOfBoundsException.class, () -> limited.write(data, 1, Integer.MAX_VALUE));
        assertEquals(calls, sink.calls);
        assertEquals(MAX - 1, sink.bytes);
        out.writeByte(123);
        assertEquals(MAX, sink.bytes);
        limited.write(data, data.length, 0);
        calls = sink.calls;
        assertThrows(IOException.class, () -> limited.write(1));
        assertThrows(IOException.class, () -> limited.write(new byte[]{9}));
        assertEquals(calls, sink.calls);
        assertEquals(MAX, sink.bytes);
        out.flush();
        assertEquals(1, sink.flushes);
        out.close();
        assertEquals(1, sink.closes);
    }

    @Test public void fileLimiterDoesNotRefundBudgetAfterPartiallyFailedSink() throws Exception {
        Sink sink = new Sink();
        OutputStream limited = output("BoundedOutput", new Class<?>[]{OutputStream.class}, sink);
        sink.partialFailure = true;
        assertThrows(IOException.class, () -> limited.write(new byte[MAX], 0, MAX));
        assertEquals(1, sink.calls);
        assertEquals(1, sink.bytes);
        sink.partialFailure = false;
        assertThrows(IOException.class, () -> limited.write(0));
        assertEquals(1, sink.calls);
        assertEquals(1, sink.bytes);
        limited.close();
    }

    @Test public void rawLimitAlsoBoundsBufferedPartialFlushAndCloseRetry() throws Exception {
        // The former single logical limiter is a directed negative control. Both
        // paths use actual JDK stream buffering and the same partial raw failure.
        for (boolean rawGuard : new boolean[]{false, true}) {
            Sink sink = new Sink();
            OutputStream raw = rawGuard
                    ? output("BoundedOutput", new Class<?>[]{OutputStream.class}, sink) : sink;
            DataOutputStream out = new DataOutputStream(output("BoundedOutput",
                    new Class<?>[]{OutputStream.class}, new BufferedOutputStream(raw)));

            out.writeInt(WITH_MODS);
            out.write(new byte[MAX - 8]);
            out.writeInt(7);
            assertEquals(MAX - 4, sink.bytes);
            assertEquals(MAX - 4, sink.requested);

            // Buffer retains its last four bytes on the injected raw failure.
            sink.partialFailure = true;
            assertThrows(IOException.class, out::flush);
            assertEquals(MAX - 3, sink.bytes);
            assertEquals(MAX, sink.requested);
            int calls = sink.calls;
            sink.partialFailure = false;

            if (rawGuard) {
                assertThrows(IOException.class, out::close);
                assertEquals(calls, sink.calls);
                assertEquals(MAX, sink.requested);
                assertEquals(MAX - 3, sink.bytes);
            } else {
                // Close retries below a logical-only cap. The fake raw stream
                // now holds an extra byte despite only MAX logical admission.
                out.close();
                assertEquals(MAX + 4, sink.requested);
                assertEquals(MAX + 1, sink.bytes);
                assertEquals(calls + 1, sink.calls);
            }
            assertEquals(1, sink.closes);
        }
    }

    @Test public void ipcBufferGrowsFromSmallBackingButNeverBeyondMax() throws Exception {
        OutputStream buffer = output("CappedBytes", new Class<?>[]{});
        Field backing = buffer.getClass().getDeclaredField("bytes");
        backing.setAccessible(true);
        assertEquals(32, ((byte[]) backing.get(buffer)).length);
        byte[] payload = new byte[MAX - 1];
        Arrays.fill(payload, (byte) 29);
        buffer.write(7);
        buffer.write(payload, 9, 16);
        assertEquals(32, ((byte[]) backing.get(buffer)).length);
        // Deliberately leave a non-power-of-two capacity before the final grow.
        buffer.write(payload, 0, 1001);
        assertTrue(((byte[]) backing.get(buffer)).length < MAX);
        buffer.write(payload, 1017, MAX - 1018);
        assertEquals(MAX, ((byte[]) backing.get(buffer)).length);
        byte[] actualBacking = (byte[]) backing.get(buffer);
        assertThrows(IOException.class, () -> buffer.write(1));
        assertThrows(IOException.class, () -> buffer.write(new byte[]{9}));
        assertThrows(IndexOutOfBoundsException.class, () -> buffer.write(payload, Integer.MAX_VALUE, 0));
        assertSame(actualBacking, backing.get(buffer));
        buffer.write(payload, payload.length, 0);
        Method copy = buffer.getClass().getDeclaredMethod("toByteArray");
        copy.setAccessible(true);
        byte[] encoded = (byte[]) copy.invoke(buffer);
        assertNotSame(actualBacking, encoded);
        assertEquals(MAX, encoded.length);
        assertEquals(7, encoded[0]);
        for (int i = 1; i < encoded.length; i++) {
            if (encoded[i] != 29) fail("Wrong byte at " + i);
        }
    }
}
