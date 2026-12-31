package io.opencore.optimizer;

import java.io.PrintStream;
import java.lang.management.GarbageCollectorMXBean;
import java.lang.management.ManagementFactory;
import java.lang.management.MemoryPoolMXBean;
import java.lang.management.MemoryType;
import java.lang.management.RuntimeMXBean;
import java.util.List;
import java.util.Locale;
import java.util.function.Supplier;

/** Opt-in, process-local observations. No allocation tracing or forced collections. */
final class HeapReporter {
    private static final long MIB = 1L << 20;
    private HeapReporter() {}

    static void start() { start(false); }

    static void start(boolean directMemory) {
        // Capture stderr during premain. Minecraft replaces System.err with a
        // logger that prepends timestamps, tags and thread names to each record.
        PrintStream output = System.err;
        Thread thread = new Thread(() -> run(output, directMemory), "OpenCore heap sampler");
        thread.setDaemon(true);
        thread.setPriority(Thread.MIN_PRIORITY);
        thread.start();
    }

    // Separate optional branch, no BufferPoolMXBean lookup unless requested.
    interface DirectSample {
        void sample(PrintStream output, RuntimeMXBean runtime);
    }

    static DirectSample openDirect(boolean enabled, Supplier<DirectSample> testFactory) {
        if (!enabled) return null;
        try {
            // Keep the separate helper lazy; absent trimmed APIs must not
            // disable the original heap sampler.
            return testFactory == null ? DirectPoolReporter.open() : testFactory.get();
        } catch (RuntimeException | LinkageError ignored) { return null; }
    }

    static DirectSample pollDirect(DirectSample direct, PrintStream output, RuntimeMXBean runtime) {
        if (direct == null) return null;
        try {
            direct.sample(output, runtime);
            return direct;
        } catch (RuntimeException | LinkageError ignored) { return null; }
    }

    private static void run(PrintStream output, boolean directMemory) {
        try {
            var pools = ManagementFactory.getMemoryPoolMXBeans().stream()
                .filter(pool -> pool.getType() == MemoryType.HEAP).toList();
            var collectors = ManagementFactory.getGarbageCollectorMXBeans().stream()
                .filter(gc -> !gc.getName().toLowerCase(Locale.ROOT).contains("concurrent")).toList();
            if (pools.isEmpty() || collectors.isEmpty()) return;
            var runtime = ManagementFactory.getRuntimeMXBean();
            DirectSample direct = openDirect(directMemory, null);
            long last = 0;
            while (true) {
                Thread.sleep(10_000L);
                long count = 0;
                long millis = 0;
                for (GarbageCollectorMXBean gc : collectors) {
                    long collections = gc.getCollectionCount();
                    long time = gc.getCollectionTime();
                    if (collections < 0 || time < 0) return;
                    count += collections;
                    millis += time;
                }
                // Same existing sleep cadence, independently of a new GC.
                if (direct != null) direct = pollDirect(direct, output, runtime);
                if (count <= last) continue;
                last = count;
                long used = collectionUsage(pools);
                if (used > 0) {
                    output.println("[opencore-heap] " + runtime.getUptime() + " "
                        + (Runtime.getRuntime().maxMemory() / MIB) + " "
                        + ((used + MIB - 1) / MIB) + " " + millis);
                }
            }
        } catch (InterruptedException ignored) {
            Thread.currentThread().interrupt();
        } catch (RuntimeException | LinkageError ignored) {
            // Trimmed JVMs may not have java.management or support collection usage.
        }
    }

    static long collectionUsage(List<MemoryPoolMXBean> pools) {
        long bytes = 0;
        for (MemoryPoolMXBean pool : pools) {
            var usage = pool.getCollectionUsage();
            if (usage == null) return -1;
            bytes += usage.getUsed();
        }
        return bytes;
    }
}
