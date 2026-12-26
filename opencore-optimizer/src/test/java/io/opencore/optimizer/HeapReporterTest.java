package io.opencore.optimizer;

import java.lang.management.MemoryPoolMXBean;
import java.lang.management.MemoryUsage;
import java.lang.reflect.Proxy;
import java.util.List;
import org.junit.Test;

import static org.junit.Assert.assertEquals;

public final class HeapReporterTest {
    private static MemoryPoolMXBean pool(long bytes) {
        return (MemoryPoolMXBean) Proxy.newProxyInstance(
            HeapReporterTest.class.getClassLoader(), new Class<?>[]{ MemoryPoolMXBean.class },
            (proxy, method, args) -> {
                if (!method.getName().equals("getCollectionUsage")) throw new AssertionError(method);
                return bytes < 0 ? null : new MemoryUsage(0, bytes, bytes, -1);
            });
    }

    @Test public void combinesPostCollectionUsageWithoutRequestingGc() {
        assertEquals(5_000_000_000L, HeapReporter.collectionUsage(
            List.of(pool(0L), pool(1_000_000_000L), pool(4_000_000_000L))));
    }

    @Test public void refusesAPartialHeapEstimate() {
        assertEquals(-1L, HeapReporter.collectionUsage(List.of(pool(123L), pool(-1L))));
    }
}
