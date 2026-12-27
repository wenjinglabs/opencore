package io.opencore.game;

import java.lang.reflect.Method;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicLong;

/** Startup-only samples. Resource workers may be running concurrently. */
public final class StartupResources {
    private StartupResources() {}
    private static final AtomicBoolean finished = new AtomicBoolean();
    private static final boolean enabled = Boolean.parseBoolean(System.getProperty("opencore.startup.details", "true"));
    private static final long interval = Math.max(0, Math.min(5000,
            Integer.getInteger("opencore.startup.sampleMs", 125))) * 1_000_000L;
    private static final AtomicLong packs = new AtomicLong(Long.MIN_VALUE);
    private static final AtomicLong events = new AtomicLong(Long.MIN_VALUE);
    private static final AtomicLong sounds = new AtomicLong(Long.MIN_VALUE);
    private static volatile Method packId;

    private static boolean sample(AtomicLong gate) {
        if (!enabled || finished.get()) return false;
        long time = System.nanoTime(), due = gate.get();
        return time >= due && gate.compareAndSet(due, time + interval);
    }

    public static void pack(Object resource) {
        StartupCache.start();
        if (!sample(packs)) return;
        try {
            Method method = packId;
            if (method == null) packId = method = resource.getClass().getMethod("method_14480");
            String id = (String) method.invoke(resource);
            if (id != null && id.matches("[a-zA-Z0-9_.-][a-zA-Z0-9_.: -]{0,126}"))
                System.out.println("[oc-item] PACK " + id);
            else if (id != null && id.matches("file/[^/\\\\\\p{Cntrl}]{1,96}"))
                System.out.println("[oc-item] PACK " + id);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError ignored) {}
    }

    public static void sound(Object id, boolean file) {
        if (id == null || !sample(file ? sounds : events)) return;
        String value = id.toString();
        if (value.matches("[a-z0-9_.-]+:[a-z0-9_./-]{1,180}"))
            System.out.println("[oc-item] " + (file ? "SOUND " : "SOUND_EVENT ") + value);
    }

    public static void ready() {
        if (finished.compareAndSet(false, true)) {
            System.out.println("[oc-item] READY");
            StaticShapes.finish();
            StartupCache.finish();
        }
    }
}
