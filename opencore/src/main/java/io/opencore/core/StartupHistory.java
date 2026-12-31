package io.opencore.core;

import android.content.Context;
import java.io.*;
import java.nio.ByteBuffer;
import java.nio.channels.SeekableByteChannel;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.MessageDigest;
import java.util.*;
import static io.opencore.core.StartupProgress.Phase;

/** Private, best-effort storage. File operations belong on a worker thread. */
public final class StartupHistory {
    private static final int FORMAT = 0x4f435301, WITH_NAMES = 0x4f435302, WITH_MODS = 0x4f435303, MAX = 256 * 1024;
    private final File root;
    private final String id;
    private final File custom;
    private final StartupOptions options;
    private final List<Map<Phase, Long>> runs = new ArrayList<>();
    private byte[] key;

    StartupHistory(File root, String id, File custom, StartupOptions options) {
        this.root = root;
        this.id = id;
        this.custom = custom;
        this.options = options;
    }

    private static Path path(File root, String id, String suffix, boolean create) throws IOException {
        if (id.isEmpty() || id.equals(".") || id.equals("..") || id.contains("/") || id.contains("\\")
                || id.contains(":") || id.indexOf('\0') >= 0) throw new IOException("Invalid instance");
        Path home = root.getCanonicalFile().toPath();
        for (String part : new String[]{"opencore", "startup"}) {
            home = home.resolve(part);
            if (create && Files.notExists(home, LinkOption.NOFOLLOW_LINKS)) Files.createDirectory(home);
            if (!Files.isDirectory(home, LinkOption.NOFOLLOW_LINKS)) throw new IOException("Missing directory");
        }
        return home.resolve(id + suffix);
    }

    private static DataInputStream input(Path file) throws IOException {
        if (!Files.isRegularFile(file, LinkOption.NOFOLLOW_LINKS)) throw new IOException();
        try (SeekableByteChannel channel = Files.newByteChannel(file, StandardOpenOption.READ,
                LinkOption.NOFOLLOW_LINKS)) {
            return readBounded(channel);
        }
    }

    /** Use the opened file's size and at most one extra byte, even if it changes while read. */
    static DataInputStream readBounded(SeekableByteChannel channel) throws IOException {
        long size = channel.size();
        if (size < 0 || size > MAX) throw new IOException("Invalid startup history size");
        ByteBuffer bytes = ByteBuffer.allocate((int) size + 1);
        while (bytes.hasRemaining()) {
            int count = channel.read(bytes);
            if (count < 0) break;
            if (count == 0) throw new IOException("Incomplete startup history read");
        }
        if (bytes.position() != size) throw new IOException("Startup history changed size");
        return new DataInputStream(new ByteArrayInputStream(bytes.array(), 0, bytes.position()));
    }

    // Count the complete wire (including magic) before forwarding each write.
    private static int boundedSize(int size, int length) throws IOException {
        if (length > MAX - size) throw new IOException("Snapshot too large");
        return size + length;
    }

    private static void checkRange(byte[] data, int offset, int length) {
        int capacity = data.length;
        if (offset < 0 || length < 0 || offset > capacity - length)
            throw new IndexOutOfBoundsException();
    }

    private static final class BoundedOutput extends OutputStream {
        private final OutputStream sink;
        private int size;

        BoundedOutput(OutputStream sink) { this.sink = sink; }

        @Override public void write(int value) throws IOException {
            size = boundedSize(size, 1);
            sink.write(value);
        }

        @Override public void write(byte[] data, int offset, int length) throws IOException {
            checkRange(data, offset, length);
            size = boundedSize(size, length);
            sink.write(data, offset, length);
        }

        @Override public void flush() throws IOException { sink.flush(); }
        @Override public void close() throws IOException { sink.close(); }
    }

    // Unlike an unbounded BAOS, no backing-array growth exceeds the wire limit.
    private static final class CappedBytes extends OutputStream {
        private byte[] bytes = new byte[32];
        private int size;

        private void grow(int required) {
            if (required > bytes.length)
                bytes = Arrays.copyOf(bytes, Math.min(MAX, Math.max(required, bytes.length * 2)));
        }

        @Override public void write(int value) throws IOException {
            int next = boundedSize(size, 1);
            grow(next);
            bytes[size] = (byte) value;
            size = next;
        }

        @Override public void write(byte[] data, int offset, int length) throws IOException {
            checkRange(data, offset, length);
            int next = boundedSize(size, length);
            grow(next);
            System.arraycopy(data, offset, bytes, size, length);
            size = next;
        }

        byte[] toByteArray() { return Arrays.copyOf(bytes, size); }
    }

    private interface Writer { void write(DataOutputStream out) throws IOException; }

    private void save(String suffix, Writer writer) {
        try {
            Path target = path(root, id, suffix, true);
            Path temp = Files.createTempFile(target.getParent(), ".startup", ".tmp");
            try {
                // Limit both logical admission and raw writes, including buffered flush retries.
                try (DataOutputStream out = new DataOutputStream(new BoundedOutput(
                        new BufferedOutputStream(new BoundedOutput(Files.newOutputStream(temp)))))) {
                    out.writeInt(suffix.equals(".last") ? WITH_MODS : FORMAT);
                    writer.write(out);
                }
                if (Files.size(temp) <= MAX)
                    Files.move(temp, target, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            } finally { Files.deleteIfExists(temp); }
        } catch (IOException | RuntimeException ignored) {}
    }

    /** Latest checkpoint, which may be incomplete if the process disappeared. */
    public static StartupProgress last(Context context, String versionId) {
        return last(context.getFilesDir(), versionId);
    }

    static StartupProgress last(File root, String id) {
        try (DataInputStream in = input(path(root, id, ".last", false))) {
            StartupProgress result = readProgress(in);
            return in.available() == 0 ? result : null;
        } catch (IOException | RuntimeException ignored) { return null; }
    }

    /** Call when the instance is idle. Does not affect game files or optimization caches. */
    public static void clear(Context context, String versionId) throws IOException {
        for (String suffix : new String[]{".last", ".eta"}) {
            Path file = path(context.getFilesDir(), versionId, suffix, true);
            Files.deleteIfExists(file);
        }
    }

    void checkpoint(StartupProgress p) {
        if (!options.checkpoints) return;
        save(".last", out -> writeProgress(out, p));
    }

    /** Versioned, self-contained record for host-owned IPC and replay. */
    public static byte[] encode(StartupProgress snapshot) throws IOException {
        CappedBytes bytes = new CappedBytes();
        try (DataOutputStream out = new DataOutputStream(bytes)) {
            out.writeInt(WITH_MODS);
            writeProgress(out, snapshot);
        }
        return bytes.toByteArray();
    }

    /** Returns null for incompatible or truncated host messages. */
    public static StartupProgress decode(byte[] bytes) {
        if (bytes == null || bytes.length > MAX) return null;
        try (DataInputStream in = new DataInputStream(new ByteArrayInputStream(bytes))) {
            StartupProgress p = readProgress(in);
            return in.available() == 0 ? p : null;
        } catch (IOException | RuntimeException ignored) { return null; }
    }

    private static StartupProgress readProgress(DataInputStream in) throws IOException {
        int format = in.readInt();
        if (format != FORMAT && format != WITH_NAMES && format != WITH_MODS) throw new IOException();
        Phase phase = Phase.valueOf(in.readUTF());
        int completed = in.readInt(), total = in.readInt();
        long elapsed = in.readLong(), age = in.readLong(), idle = in.readLong(), remaining = in.readLong();
        int samples = in.readInt();
        boolean stalled = in.readBoolean();
        Map<Phase, Long> times = readTimes(in);
        StartupTask task = in.readBoolean() ? readTask(in, format) : null;
        List<StartupTask> recent = new ArrayList<>();
        int count = in.readUnsignedByte();
        if (count > 128) return null;
        for (int i = 0; i < count; i++) recent.add(readTask(in, format));
        return new StartupProgress(phase, completed, total, elapsed, age, idle, remaining, samples,
                stalled, task, recent, times);
    }

    private static void writeProgress(DataOutputStream out, StartupProgress p) throws IOException {
        if (p.recent.size() > 128) throw new IOException("Too many tasks");
        out.writeUTF(p.phase.name());
        out.writeInt(p.completed);
        out.writeInt(p.total);
        out.writeLong(p.elapsedMs);
        out.writeLong(p.phaseElapsedMs);
        out.writeLong(p.idleMs);
        out.writeLong(p.remainingMs);
        out.writeInt(p.historySamples);
        out.writeBoolean(p.stalled);
        writeTimes(out, p.phaseTimesMs);
        out.writeBoolean(p.task != null);
        if (p.task != null) writeTask(out, p.task);
        out.writeByte(p.recent.size());
        for (StartupTask task : p.recent) writeTask(out, task);
    }

    private static void writeTask(DataOutputStream out, StartupTask t) throws IOException {
        out.writeUTF(t.kind.name());
        out.writeUTF(t.id);
        out.writeUTF(t.displayName);
        out.writeLong(t.startedMs);
        out.writeLong(t.durationUs);
        out.writeUTF(t.phase.name());
        out.writeInt(t.index);
        out.writeInt(t.total);
        out.writeBoolean(t.mappedClassName != null);
        if (t.mappedClassName != null) out.writeUTF(t.mappedClassName);
        out.writeInt(t.token);
        for (String value : new String[]{t.loader, t.stage, t.modVersion, t.errorClass})
            out.writeUTF(value == null ? "" : value);
    }

    private static String optional(DataInputStream in, int format) throws IOException {
        if (format != WITH_MODS) return null;
        String value = in.readUTF();
        return value.isEmpty() ? null : value;
    }

    private static StartupTask readTask(DataInputStream in, int format) throws IOException {
        return new StartupTask(StartupTask.Kind.valueOf(in.readUTF()), in.readUTF(), in.readUTF(),
                in.readLong(), in.readLong(), Phase.valueOf(in.readUTF()), in.readInt(), in.readInt(),
                format != FORMAT && in.readBoolean() ? in.readUTF() : null,
                format == WITH_MODS ? in.readInt() : 0, optional(in, format), optional(in, format),
                optional(in, format), optional(in, format));
    }

    private static void writeTimes(DataOutputStream out, Map<Phase, Long> times) throws IOException {
        out.writeByte(times.size());
        for (Map.Entry<Phase, Long> entry : times.entrySet()) {
            out.writeUTF(entry.getKey().name());
            out.writeLong(entry.getValue());
        }
    }

    private static Map<Phase, Long> readTimes(DataInputStream in) throws IOException {
        Map<Phase, Long> result = new EnumMap<>(Phase.class);
        int count = in.readUnsignedByte();
        if (count > Phase.values().length) throw new IOException("Too many startup phases");
        for (int i = count; i > 0; i--) {
            Phase phase = Phase.valueOf(in.readUTF());
            long duration = in.readLong();
            if (duration < 0 || duration > 31536000000L || result.containsKey(phase))
                throw new IOException("Invalid startup phase duration");
            result.put(phase, duration);
        }
        return result;
    }

    private byte[] fingerprint() throws Exception {
        MessageDigest hash = MessageDigest.getInstance("SHA-256");
        File instance = new File(new File(root, "instances"), id);
        File game = custom == null ? new File(instance, ".minecraft") : custom;
        hash.update((options.historyKey + "\0" + game.getCanonicalPath()).getBytes(StandardCharsets.UTF_8));
        List<File> inputs = new ArrayList<>();
        inputs.add(new File(instance, "launch-profile.json"));
        inputs.add(new File(instance, "instance.json"));
        File[] mods = new File(game, "mods").listFiles((dir, name) -> name.toLowerCase(Locale.ROOT).endsWith(".jar"));
        if (mods != null) {
            Arrays.sort(mods);
            Collections.addAll(inputs, mods);
        }
        for (File f : inputs) hash.update(("\0" + f.getName() + "\0" + f.length() + "\0" +
                f.lastModified()).getBytes(StandardCharsets.UTF_8));
        return hash.digest();
    }

    void load() {
        if (!options.estimates) return;
        try {
            Path file = path(root, id, ".eta", true);
            key = fingerprint();
            try (DataInputStream in = input(file)) {
                if (in.readInt() != FORMAT) return;
                byte[] stored = new byte[32];
                in.readFully(stored);
                if (!Arrays.equals(stored, key)) return;
                int n = in.readUnsignedByte();
                if (n > 5) return;
                List<Map<Phase, Long>> read = new ArrayList<>(n);
                for (int i = 0; i < n; i++) read.add(readTimes(in));
                if (in.available() != 0) throw new IOException("Trailing startup history data");
                runs.addAll(read);
            }
        } catch (Exception ignored) { runs.clear(); }
    }

    int samples() { return runs.size(); }

    /** Median time from this phase to dismissal, excluding all user/menu time. */
    long remaining(Phase phase, long age) {
        if (phase == Phase.READY) return 0;
        if (phase.ordinal() > Phase.READY.ordinal()) return -1;
        long[] predictions = new long[runs.size()];
        int n = 0;
        for (Map<Phase, Long> times : runs) {
            if (!times.containsKey(phase)) continue;
            long duration = 0;
            for (Map.Entry<Phase, Long> item : times.entrySet())
                if (item.getKey().ordinal() >= phase.ordinal()) duration += item.getValue();
            predictions[n++] = duration;
        }
        if (n == 0) return -1;
        Arrays.sort(predictions, 0, n);
        long left = (predictions[(n - 1) / 2] + predictions[n / 2]) / 2 - age;
        return left > 0 ? left : -1;
    }

    void learn(StartupProgress p) {
        if (key == null || p.phase != Phase.READY || p.elapsedMs > 3600000) return;
        List<Map<Phase, Long>> next = new ArrayList<>(runs);
        if (next.size() == 5) next.remove(0);
        next.add(p.phaseTimesMs);
        save(".eta", out -> {
            out.write(key);
            out.writeByte(next.size());
            for (Map<Phase, Long> run : next) writeTimes(out, run);
        });
    }
}
