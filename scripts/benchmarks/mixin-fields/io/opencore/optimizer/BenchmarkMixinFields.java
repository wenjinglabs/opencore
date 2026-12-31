package io.opencore.optimizer;
import java.lang.management.ManagementFactory;
import java.nio.file.*;
import java.util.*;
import org.objectweb.asm.*;
import org.objectweb.asm.tree.ClassNode;
import org.spongepowered.asm.mixin.transformer.Fixture;

/** Host synthetic startup transaction; no game or mod classes are defined or run. */
public final class BenchmarkMixinFields {
    private static final int N = 7998;
    private static final int COPROCESSOR_PROBES = 3;
    private static byte[] sample(String name, int i) {
        ClassWriter w = new ClassWriter(0);
        w.visit(Opcodes.V17, Opcodes.ACC_PUBLIC, name.replace('.', '/'), null, "java/lang/Object", null);
        var field = w.visitField(Opcodes.ACC_STATIC | Opcodes.ACC_FINAL, "TEXT", "Ljava/lang/String;", null,
                ("sample" + i + "_").repeat(32 + i % 31));
        field.visitEnd();
        for (int j = 0; j < 4 + i % 11; j++) {
            var m = w.visitMethod(Opcodes.ACC_PUBLIC | Opcodes.ACC_STATIC, "f" + j, "()I", null, null);
            m.visitCode(); m.visitLdcInsn(i * 31 + j); m.visitInsn(Opcodes.IRETURN);
            m.visitMaxs(1, 0); m.visitEnd();
        }
        w.visitEnd();
        return w.toByteArray();
    }
    public static void main(String[] args) throws Exception {
        int rounds = args.length == 0 ? 8 : Integer.parseInt(args[0]);
        if (rounds < 1 || rounds > 20) throw new IllegalArgumentException("rounds");
        String[] names = new String[N]; byte[][] bytes = new byte[N][];
        Path dir = Files.createTempDirectory("oc-mixin-bench-");
        Path file = dir.resolve("fixture.mix");
        String scope = "synthetic-unchanged";
        long inputBytes = 0;
        try {
            MixinResults seed = new MixinResults(file, scope);
            for (int i = 0; i < N; i++) {
                names[i] = "demo.Class" + i;
                bytes[i] = sample(names[i], i);
                inputBytes += bytes[i].length;
                seed.remember(names[i], new MixinResults.Entry(MixinResults.digest().digest(bytes[i]), null, ""));
            }
            seed.publish();
            MixinReuse.processorReady = true; MixinReuse.transformerReady = true;
            Object p = Fixture.processor(), owner = Fixture.owner();
            var threads = ManagementFactory.getThreadMXBean();
            if (!threads.isCurrentThreadCpuTimeSupported()) throw new AssertionError("no thread CPU time");
            if (!threads.isThreadCpuTimeEnabled()) threads.setThreadCpuTimeEnabled(true);
            if (!(threads instanceof com.sun.management.ThreadMXBean heap) || !heap.isThreadAllocatedMemorySupported())
                throw new AssertionError("no allocation counter");
            if (!heap.isThreadAllocatedMemoryEnabled()) heap.setThreadAllocatedMemoryEnabled(true);
            long tid = Thread.currentThread().getId();
            System.out.printf(Locale.ROOT,"fixture,%d,%d,%d%n", N, inputBytes, COPROCESSOR_PROBES);
            for (int r = 0; r < rounds; r++) {
                // Reopen the same immutable hash index each round, avoiding accumulated result budgets.
                MixinResults cache = new MixinResults(file, scope);
                if (cache.size() != N) throw new AssertionError("fixture not complete");
                MixinReuse.store = cache;
                long a = heap.getThreadAllocatedBytes(tid), cpu = threads.getCurrentThreadCpuTime();
                long start = System.nanoTime();
                for (int i = 0; i < N; i++) {
                    ClassNode node = new ClassNode();
                    MixinReuse.read(new ClassReader(bytes[i]), node, 0, names[i], bytes[i], owner);
                    if (node.name != null) throw new AssertionError("not deferred");
                    for (int x = 0; x < COPROCESSOR_PROBES; x++) {
                        MixinReuse.need(node, p, true);
                        if (node.name != null) throw new AssertionError("unexpected materialization");
                    }
                    MixinReuse.identity(names[i], bytes[i], node);
                }
                long elapsed = System.nanoTime() - start;
                long cpuUsed = threads.getCurrentThreadCpuTime() - cpu;
                long allocated = heap.getThreadAllocatedBytes(tid) - a;
                if (cache.unchanged.get() != N || cache.materialized.get() != 0 || cache.compiled.get() != 0)
                    throw new AssertionError("counter mismatch");
                if (r == rounds - 1) {
                    cache.publish();
                    if (new MixinResults(file, scope).size() != N) throw new AssertionError("result count");
                }
                System.out.printf(Locale.ROOT,"sample,%d,%d,%d,%d,%d%n",r,elapsed,cpuUsed,allocated,cache.unchanged.get());
            }
        } finally { MixinReuse.store = null; Files.deleteIfExists(file); Files.deleteIfExists(dir); }
    }
}
