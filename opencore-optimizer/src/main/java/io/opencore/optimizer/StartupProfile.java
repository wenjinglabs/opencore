package io.opencore.optimizer;

import java.io.BufferedWriter;
import java.io.IOException;
import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.Instrumentation;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.regex.Pattern;

/** Opt-in diagnostic. All timestamps share System.nanoTime and all spans are inclusive. */
public final class StartupProfile {
    private static final long SECOND = 1_000_000_000L;
    private static final Pattern UNSAFE = Pattern.compile("[^A-Za-z0-9_.$:+-]");
    private static final ThreadLocal<ArrayDeque<Start>> STACK = ThreadLocal.withInitial(ArrayDeque::new);
    private static volatile StartupProfile active;
    private final long zero = System.nanoTime();
    private final Path file;
    private final List<Span> spans = new ArrayList<>();
    private final List<Sample> samples = new ArrayList<>();
    private final AtomicInteger missed = new AtomicInteger();
    private volatile Thread client = Thread.currentThread();
    private volatile long report;
    private volatile boolean closed;
    private ClassFileTransformer transformer;
    private Method provider, metadata, id;
    private record Start(String phase, String name, long start) {}
    record Span(long thread, String phase, String name, long start, long end) {}
    private record Sample(long thread, long at, String state, String stack) {}

    StartupProfile(Path file) { this.file = file; }

    static synchronized void start(Instrumentation instrumentation) throws Exception {
        if (active != null) return;
        Path jar = Path.of(StartupProfile.class.getProtectionDomain().getCodeSource().getLocation().toURI());
        Path file = jar.resolveSibling("startup-profile.tsv");
        Files.deleteIfExists(file);
        StartupProfile session = new StartupProfile(file);
        active = session;
        try {
            // Avoid referring to probe classes from a different defining class loader.
            Class.forName("org.objectweb.asm.ClassVisitor", false, StartupProfile.class.getClassLoader());
            session.transformer = new StartupTransformer();
            instrumentation.addTransformer(session.transformer);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError ex) {
            session.transformer = null;
            unavailable();
        }
        Thread sampler = new Thread(() -> session.collect(instrumentation), "OpenCore startup sampler");
        sampler.setDaemon(true);
        sampler.start();
        System.err.println("[opencore-startup] profiling hooks=" + (session.transformer != null));
    }

    static void unavailable() {
        StartupProfile s = active;
        if (s != null) s.missed.incrementAndGet();
    }

    public static void firstReport() {
        StartupProfile s = active;
        if (s != null && s.report == 0) {
            s.client = Thread.currentThread();
            s.report = System.nanoTime();
        }
    }

    public static void enter(String phase, String name) {
        StartupProfile s = active;
        if (s == null) return;
        if (phase.equals("modList") || phase.equals("discover")) s.client = Thread.currentThread();
        ArrayDeque<Start> stack = STACK.get();
        if (stack.size() >= 128) {
            stack.clear();
            s.missed.incrementAndGet();
        }
        stack.push(new Start(phase, name, System.nanoTime()));
    }

    /** Resolve public Fabric interfaces only. Never use a mod object's toString. */
    public static void mod(Object container, String key) {
        StartupProfile s = active;
        if (s == null) return;
        String label;
        try {
            label = s.modId(container);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError failure) {
            label = "unknown";
            s.missed.incrementAndGet();
        }
        enter("mod", key + ":" + label);
    }

    private synchronized String modId(Object container) throws ReflectiveOperationException {
        if (id == null) {
            provider = Class.forName("net.fabricmc.loader.api.entrypoint.EntrypointContainer")
                    .getMethod("getProvider");
            metadata = provider.getReturnType().getMethod("getMetadata");
            id = metadata.getReturnType().getMethod("getId");
        }
        return (String) id.invoke(metadata.invoke(provider.invoke(container)));
    }

    public static void exit(String phase) {
        StartupProfile s = active;
        if (s == null) return;
        long now = System.nanoTime();
        ArrayDeque<Start> stack = STACK.get();
        while (!stack.isEmpty()) {
            Start start = stack.pop();
            if (phase.equals(start.phase())) {
                s.add(new Span(Thread.currentThread().getId(), phase, start.name(), start.start(), now));
                return;
            }
            // A nested call unwound exceptionally. Do not attribute that span to another mod.
            s.missed.incrementAndGet();
        }
        s.missed.incrementAndGet();
    }

    synchronized void add(Span span) {
        if (closed || spans.size() >= 65536) missed.incrementAndGet();
        else spans.add(span);
    }

    private void collect(Instrumentation instrumentation) {
        String reason = "timeout";
        try {
            int tick = 0;
            while (System.nanoTime() - zero < 90 * SECOND) {
                if (report != 0 && System.nanoTime() - report >= 5 * SECOND) {
                    reason = "report";
                    break;
                }
                Thread main = client;
                if (++tick % 10 == 0) {
                    Map<Thread, StackTraceElement[]> all = Thread.getAllStackTraces();
                    long now = System.nanoTime();
                    StackTraceElement[] mainStack = all.get(main);
                    if (mainStack != null) sample(main, mainStack, now);
                    int workers = 0;
                    for (var e : all.entrySet()) {
                        Thread thread = e.getKey();
                        if (thread == main || thread == Thread.currentThread()
                                || thread.getState() != Thread.State.RUNNABLE || !gameStack(e.getValue())) continue;
                        sample(thread, e.getValue(), now);
                        if (++workers == 6) break;
                    }
                } else {
                    StackTraceElement[] stack = main.getStackTrace();
                    sample(main, stack, System.nanoTime());
                }
                Thread.sleep(12);
            }
        } catch (InterruptedException | RuntimeException | LinkageError failure) {
            reason = "partial";
            missed.incrementAndGet();
        } finally {
            active = null;
            if (transformer != null) {
                try { instrumentation.removeTransformer(transformer); }
                catch (RuntimeException ignored) { missed.incrementAndGet(); }
            }
            try { write(reason); }
            catch (IOException | RuntimeException failure) {
                System.err.println("[opencore-startup] report unavailable");
            }
        }
    }

    private static boolean gameStack(StackTraceElement[] trace) {
        for (StackTraceElement frame : trace) {
            String type = frame.getClassName();
            if (type.startsWith("net.minecraft.") || type.startsWith("net.fabricmc.")
                    || type.startsWith("com.mojang.") || type.startsWith("org.spongepowered.")) return true;
        }
        return false;
    }

    static String clean(String s) {
        if (s == null) return "-";
        return UNSAFE.matcher(s.substring(0, Math.min(s.length(), 160))).replaceAll("_");
    }

    private void sample(Thread thread, StackTraceElement[] stack, long now) {
        if (stack.length == 0 || samples.size() >= 4096) return;
        StringBuilder trace = new StringBuilder();
        int kept = 0;
        for (StackTraceElement frame : stack) {
            String owner = frame.getClassName();
            if (kept >= 9 && !(owner.startsWith("net.") || owner.startsWith("com.mojang.")
                    || owner.startsWith("org.spongepowered.") || owner.startsWith("org.lwjgl."))) continue;
            if (trace.length() > 0) trace.append(';');
            trace.append(clean(owner)).append('#').append(clean(frame.getMethodName()));
            if (++kept >= 32 || trace.length() >= 2304) break;
        }
        samples.add(new Sample(thread.getId(), now, thread.getState().name(), trace.toString()));
    }

    synchronized void write(String reason) throws IOException {
        closed = true;
        Path tmp = Files.createTempFile(file.getParent(), "startup-", ".tmp");
        try {
            try (BufferedWriter out = Files.newBufferedWriter(tmp)) {
                out.write("oc-startup-v1\t" + zero + "\t" + client.getId() + "\t" + report
                        + "\t" + reason + "\t" + missed.get() + "\n");
                for (Span e : spans) {
                    out.write("span\t" + e.thread + "\t" + e.start + "\t" + e.end
                            + "\t" + clean(e.phase) + "\t" + clean(e.name) + "\n");
                }
                for (Sample e : samples) {
                    out.write("sample\t" + e.thread + "\t" + e.at + "\t" + e.state + "\t" + e.stack + "\n");
                }
            }
            Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            System.err.println("[opencore-startup] " + reason + " spans=" + spans.size()
                    + " samples=" + samples.size() + " missed=" + missed.get());
        } finally {
            Files.deleteIfExists(tmp);
        }
    }
}
