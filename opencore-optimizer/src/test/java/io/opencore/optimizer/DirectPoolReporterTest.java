package io.opencore.optimizer;

import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.lang.management.BufferPoolMXBean;
import java.lang.management.RuntimeMXBean;
import java.lang.reflect.Proxy;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.Test;
import static org.junit.Assert.*;

/** Authored pure fake-management tests; no actual game/direct allocations. */
public final class DirectPoolReporterTest {
    private static final String NL = System.lineSeparator();

    private static BufferPoolMXBean pool(String name, long[] data,
                                         AtomicInteger names, String failing, Throwable error) {
        return (BufferPoolMXBean) Proxy.newProxyInstance(
            DirectPoolReporterTest.class.getClassLoader(),
            new Class<?>[] { BufferPoolMXBean.class }, (proxy, method, args) -> {
                String call = method.getName();
                if (call.equals(failing)) throw error;
                return switch (call) {
                    case "getName" -> { names.incrementAndGet(); yield name; }
                    case "getCount" -> data[0];
                    case "getTotalCapacity" -> data[1];
                    case "getMemoryUsed" -> data[2];
                    default -> throw new AssertionError("unexpected pool API " + call);
                };
            });
    }
    private static BufferPoolMXBean pool(String name, long... data) {
        return pool(name,data,new AtomicInteger(),null,null);
    }
    private static RuntimeMXBean uptime(long n) {
        return (RuntimeMXBean) Proxy.newProxyInstance(
            DirectPoolReporterTest.class.getClassLoader(),
            new Class<?>[] { RuntimeMXBean.class }, (proxy, method, args) -> {
                if (!method.getName().equals("getUptime")) throw new AssertionError("unexpected runtime API");
                return n;
            });
    }
    private static class LocalLog {
        final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        final PrintStream out = new PrintStream(bytes,true,StandardCharsets.UTF_8);
        String text() { return bytes.toString(StandardCharsets.UTF_8); }
    }

    @Test public void disabledDoesNotLookupOrLog() {
        AtomicInteger lookups = new AtomicInteger();
        HeapReporter.DirectSample d = HeapReporter.openDirect(false, () -> {
            lookups.incrementAndGet();
            throw new AssertionError("disabled must not lookup");
        });
        assertNull(d);
        assertEquals(0,lookups.get());
        assertNull(HeapReporter.openDirect(false,null)); // actual disabled path
        LocalLog log = new LocalLog();
        assertNull(HeapReporter.pollDirect(d,log.out,null));
        assertEquals("",log.text());
    }

    @Test public void requiresExactlyOneStandardDirectPool() {
        assertNull(DirectPoolReporter.select(null));
        assertNull(DirectPoolReporter.select(List.of()));
        assertNull(DirectPoolReporter.select(List.of(pool("mapped",4,8,9),pool("Direct",3,4,5))));
        assertNull(DirectPoolReporter.select(List.of(pool("direct",1,2,3),pool("direct",1,2,3))));
        assertNull(DirectPoolReporter.select(Arrays.asList(pool("direct",1,2,3),null)));
        assertNull(HeapReporter.openDirect(true,() -> null));
        AtomicInteger names = new AtomicInteger();
        var direct = pool("direct",new long[]{7,13,11},names,null,null);
        var mapped = pool("mapped",new long[]{0,0,0},names,"getCount",new AssertionError("not direct"));
        AtomicInteger lookups = new AtomicInteger();
        var sample = HeapReporter.openDirect(true,() -> {
            lookups.incrementAndGet();return DirectPoolReporter.select(List.of(mapped,direct));
        });
        assertNotNull(sample);
        assertEquals(1,lookups.get());
        assertEquals(2,names.get());
        LocalLog log = new LocalLog();
        assertSame(sample,HeapReporter.pollDirect(sample,log.out,uptime(10_000)));
        assertSame(sample,HeapReporter.pollDirect(sample,log.out,uptime(20_000)));
        assertEquals(1,lookups.get()); // select only once, no names/beans retained outside helper
        assertEquals(2,names.get());
        assertEquals("[opencore-direct] 10000 7 13 11"+NL+"[opencore-direct] 20000 7 13 11"+NL,log.text());
    }

    @Test public void exactNonnegativeEstimatesNoInferredRelationship() {
        LocalLog log = new LocalLog();
        var zero = DirectPoolReporter.select(List.of(pool("direct",0,0,0)));
        assertSame(zero,HeapReporter.pollDirect(zero,log.out,uptime(0)));
        var inconsistentButPossible = DirectPoolReporter.select(List.of(pool("direct",0,999,Long.MAX_VALUE)));
        assertSame(inconsistentButPossible,HeapReporter.pollDirect(inconsistentButPossible,log.out,uptime(Long.MAX_VALUE)));
        assertEquals("[opencore-direct] 0 0 0 0"+NL+
            "[opencore-direct] 9223372036854775807 0 999 9223372036854775807"+NL,log.text());
    }

    @Test public void partialOrNegativeSampleSkippedAndNextValidAllowed() {
        for(int field=0;field<4;field++) {
            long[] data={1,2,3};
            var sample=DirectPoolReporter.select(List.of(pool("direct",data,new AtomicInteger(),null,null)));
            LocalLog log=new LocalLog();
            if(field<3)data[field]=-1;
            assertSame(sample,HeapReporter.pollDirect(sample,log.out,uptime(field==3?-9:10000)));
            assertEquals("",log.text());
            if(field<3)data[field]=field+1;
            assertSame(sample,HeapReporter.pollDirect(sample,log.out,uptime(20000)));
            assertEquals("[opencore-direct] 20000 1 2 3"+NL,log.text());
        }
        var sample=DirectPoolReporter.select(List.of(pool("direct",1,2,Long.MIN_VALUE)));
        LocalLog log=new LocalLog();
        assertSame(sample,HeapReporter.pollDirect(sample,log.out,uptime(10000)));
        assertEquals("",log.text());
    }

    @Test public void optionalLookupOrGetterFailureDisablesOnlyTheBranch() {
        for(Throwable failure:List.of(new IllegalStateException("fixture-unsafe-text"),new NoClassDefFoundError("fixture-unsafe-text"))) {
            assertNull(HeapReporter.openDirect(true,() -> {
                if(failure instanceof RuntimeException r)throw r;
                throw (LinkageError)failure;
            }));
            assertNull(HeapReporter.openDirect(true,() -> DirectPoolReporter.select(List.of(
                pool("other",new long[]{1,2,3},new AtomicInteger(),"getName",failure)))));
            for(String api:List.of("getCount","getTotalCapacity","getMemoryUsed")) {
                var sample=DirectPoolReporter.select(List.of(
                    pool("direct",new long[]{1,2,3},new AtomicInteger(),api,failure)));
                LocalLog log=new LocalLog();
                assertNull(HeapReporter.pollDirect(sample,log.out,uptime(10000)));
                assertEquals("",log.text());
                assertNull(HeapReporter.pollDirect(null,log.out,uptime(20000)));
            }
        }
    }

    @Test public void runtimeFailureDoesNotPrintPartialLine() {
        var direct=DirectPoolReporter.select(List.of(pool("direct",1,2,3)));
        RuntimeMXBean runtime=(RuntimeMXBean)Proxy.newProxyInstance(
            DirectPoolReporterTest.class.getClassLoader(),new Class<?>[]{RuntimeMXBean.class},
            (p,m,a)->{throw new SecurityException("fixture-no-log");});
        LocalLog log=new LocalLog();
        assertNull(HeapReporter.pollDirect(direct,log.out,runtime));
        assertEquals("",log.text());
    }
}
