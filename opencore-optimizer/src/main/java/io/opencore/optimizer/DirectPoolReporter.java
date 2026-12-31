package io.opencore.optimizer;

import java.io.PrintStream;
import java.lang.management.BufferPoolMXBean;
import java.lang.management.ManagementFactory;
import java.lang.management.RuntimeMXBean;
import java.util.List;

/** Optional estimates from the single standard NIO direct buffer pool.
 * Not total native memory, a limit, peak, or allocation trace. */
final class DirectPoolReporter implements HeapReporter.DirectSample {
    private final BufferPoolMXBean pool;

    private DirectPoolReporter(BufferPoolMXBean pool) { this.pool = pool; }

    static HeapReporter.DirectSample open() {
        return select(ManagementFactory.getPlatformMXBeans(BufferPoolMXBean.class));
    }

    static DirectPoolReporter select(List<BufferPoolMXBean> pools) {
        if (pools == null) return null;
        BufferPoolMXBean selected = null;
        for (BufferPoolMXBean candidate : pools) {
            if (candidate == null) return null;
            if (!"direct".equals(candidate.getName())) continue;
            if (selected != null) return null;
            selected = candidate;
        }
        return selected == null ? null : new DirectPoolReporter(selected);
    }

    @Override public void sample(PrintStream output, RuntimeMXBean runtime) {
        long uptime = runtime.getUptime();
        long count = pool.getCount();
        long capacity = pool.getTotalCapacity();
        long used = pool.getMemoryUsed();
        // Independent, estimated reads, not one atomic snapshot. No inferred
        // relationship between capacity, used and count. Skip partial data.
        if (uptime < 0 || count < 0 || capacity < 0 || used < 0) return;
        output.println("[opencore-direct] " + uptime + " " + count + " " + capacity + " " + used);
    }
}
