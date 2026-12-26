package io.opencore.optimizer;

import java.io.PrintStream;
import java.lang.management.GarbageCollectorMXBean;
import java.lang.management.ManagementFactory;
import java.lang.management.MemoryPoolMXBean;
import java.lang.management.MemoryType;
import java.util.List;
import java.util.Locale;

/** Opt-in, process-local observations. No allocation tracing or forced collections. */
final class HeapReporter {
    private static final long MIB = 1L << 20;
    private HeapReporter() {}

    static void start() {
        // Capture stderr during premain. Minecraft replaces System.err with a
        // logger that prepends timestamps, tags and thread names to each record.
        PrintStream output = System.err;
        Thread thread = new Thread(() -> run(output), "OpenCore heap sampler");
        thread.setDaemon(true);
        thread.setPriority(Thread.MIN_PRIORITY);
        thread.start();
    }

    private static void run(PrintStream output) {
        try {
            var pools = ManagementFactory.getMemoryPoolMXBeans().stream()
                .filter(pool -> pool.getType() == MemoryType.HEAP).toList();
            var collectors = ManagementFactory.getGarbageCollectorMXBeans().stream()
                .filter(gc -> !gc.getName().toLowerCase(Locale.ROOT).contains("concurrent")).toList();
            if (pools.isEmpty() || collectors.isEmpty()) return;
            var runtime = ManagementFactory.getRuntimeMXBean();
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
