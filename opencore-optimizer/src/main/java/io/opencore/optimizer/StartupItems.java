package io.opencore.optimizer;

import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.concurrent.atomic.AtomicLong;

/** Reports sampled transforms, but brackets each actual mod initializer. */
final class StartupItems {
    private StartupItems() {}
    static final long PERIOD = Math.max(0, Math.min(5000,
            Integer.getInteger("opencore.startup.sampleMs", 125))) * 1_000_000L;
    static final boolean ENABLED = Boolean.parseBoolean(System.getProperty("opencore.startup.details", "true"));
    private static final AtomicLong next = new AtomicLong(Long.MIN_VALUE);
    private static final ThreadLocal<Long> started = new ThreadLocal<>();

    static void transforming(String name, int count) {
        if (!ENABLED || name == null || name.length() > 200) return;
        long now = System.nanoTime(), due = next.get();
        if (now < due || !next.compareAndSet(due, now + PERIOD)) return;
        System.out.println("[oc-item] CLASS " + count + " " + name);
    }

    private static final class Fabric {
        final Method provider, metadata, id, name, version;
        Fabric() throws ReflectiveOperationException {
            provider = Class.forName("net.fabricmc.loader.api.entrypoint.EntrypointContainer").getMethod("getProvider");
            metadata = provider.getReturnType().getMethod("getMetadata");
            id = metadata.getReturnType().getMethod("getId");
            version = metadata.getReturnType().getMethod("getVersion");
            name = metadata.getReturnType().getMethod("getName");
        }
    }
    private static volatile Fabric methods;

    static void begin(Object container, String stage, int completed, int total) {
        if (!ENABLED) return;
        started.remove();
        try {
            Fabric api = methods;
            if (api == null) methods = api = new Fabric();
            Object data = api.metadata.invoke(api.provider.invoke(container));
            String id = (String) api.id.invoke(data);
            if (id == null || !id.matches("[a-zA-Z0-9_.-]{1,128}")) return;
            String label = (String) api.name.invoke(data);
            if (label == null || label.isBlank() || label.length() > 96) label = id;
            String encoded = Base64.getUrlEncoder().withoutPadding().encodeToString(label.getBytes(StandardCharsets.UTF_8));
            String version = StartupMonitor.version(api.version.invoke(data));
            System.out.println("[oc-item] MOD " + stage + " " + completed + " " + total + " " + id + " " + encoded + " " + version);
            started.set(System.nanoTime());
        } catch (ReflectiveOperationException | RuntimeException | LinkageError ignored) {
            // Loader metadata can be unavailable. Counts remain useful on their own.
        }
    }

    static void done(String stage, int completed) {
        if (!ENABLED) return;
        Long start = started.get();
        if (start == null) return;
        started.remove();
        System.out.println("[oc-item] DONE " + stage + " " + completed + " " + (System.nanoTime() - start) / 1000);
    }
}
