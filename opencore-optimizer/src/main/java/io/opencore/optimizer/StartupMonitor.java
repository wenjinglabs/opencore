package io.opencore.optimizer;

import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.Instrumentation;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.security.ProtectionDomain;
import java.util.Base64;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;

/** Loader-independent class observations. No ASM dependency on the vanilla path. */
public final class StartupMonitor implements ClassFileTransformer {
    static final String FORGE = "net/minecraftforge/fml/javafmlmod/FMLModContainer";
    static final String NEO = "net/neoforged/fml/javafmlmod/FMLModContainer";
    static final String NEO_BASE = "net/neoforged/fml/ModContainer";
    static final String QUILT = "org/quiltmc/loader/impl/entrypoint/EntrypointUtils";
    private static final AtomicInteger ids = new AtomicInteger();
    private static final AtomicBoolean missingMetadata = new AtomicBoolean();
    private static final ThreadLocal<Span> active = new ThreadLocal<>();
    private static final AtomicLong resources = new AtomicLong(Long.MIN_VALUE);
    private static volatile boolean stopped;
    private final AtomicInteger classes = new AtomicInteger();
    private final String family;

    StartupMonitor(String family) { this.family = family; }

    static void install(Instrumentation instrumentation, String family) {
        if (!family.matches("forge|neoforge|quilt|vanilla|fabric")) return;
        StartupMonitor monitor = new StartupMonitor(family);
        instrumentation.addTransformer(monitor);
        System.out.println("[oc-item] AGENT " + family);
        CompletableFuture.delayedExecutor(120, TimeUnit.SECONDS).execute(() -> {
            stopped = true;
            instrumentation.removeTransformer(monitor);
        });
    }

    @Override public byte[] transform(ClassLoader loader, String name, Class<?> prior,
            ProtectionDomain domain, byte[] bytes) {
        if (name == null || loader == null || stopped || prior != null) return null;
        boolean mod = switch (family) {
            case "forge" -> FORGE.equals(name);
            case "neoforge" -> NEO.equals(name) || NEO_BASE.equals(name);
            case "quilt" -> QUILT.equals(name);
            default -> false;
        };
        boolean resource = name.equals("net/minecraft/server/packs/resources/FallbackResourceManager")
                || name.equals("net/minecraft/class_3294");
        try {
            // Fabric already reports transforms before class definition.
            if (!family.equals("fabric") && (name.startsWith("net/minecraft/") || name.startsWith("com/mojang/")
                    || family.equals("vanilla") && name.indexOf('/') < 0 && name.length() <= 64)) {
                StartupItems.transforming(name.replace('/', '.'), classes.incrementAndGet());
            }
            if (!mod && !resource) return null;
            if (Class.forName(StartupMonitor.class.getName(), false, loader) != StartupMonitor.class)
                throw new ClassNotFoundException("Isolated agent");
            byte[] result = LoaderProbes.apply(name, bytes, family, resource);
            if (result != null) return result;
        } catch (ReflectiveOperationException | RuntimeException | LinkageError ignored) {
            // Keep original bytecode in isolated modules or on incompatible loaders.
        }
        if (mod || resource) System.out.println("[oc-item] UNAVAILABLE " + (mod ? "MOD" : "RESOURCE"));
        return null;
    }

    private record Span(int id, long start, Object event) { }

    static String version(Object value) {
        if (value == null) return "-";
        String text = String.valueOf(value);
        return text.matches("[a-zA-Z0-9_.+~-]{1,96}") ? text : "-";
    }

    private static void begin(String family, String stage, String id, String name, Object version, Object event) {
        if (stopped || id == null || !id.matches("[a-zA-Z0-9_.-]{1,128}")) return;
        if (name == null || name.isBlank() || name.length() > 96) name = id;
        String encoded = Base64.getUrlEncoder().withoutPadding().encodeToString(name.getBytes(StandardCharsets.UTF_8));
        int token = ids.incrementAndGet();
        System.out.println("[oc-item] BEGIN " + token + " " + family + " " + stage + " " + id + " " + encoded + " " + version(version));
        active.set(new Span(token, System.nanoTime(), event));
    }

    /** Only public loader metadata APIs are queried. No reflective access to private fields. */
    public static void construct(Object container, String family, Object event) {
        if (stopped) return;
        String stage = "construct";
        if (event != null) {
            stage = switch (event.getClass().getName()) {
                case "net.minecraftforge.fml.event.lifecycle.FMLCommonSetupEvent",
                     "net.neoforged.fml.event.lifecycle.FMLCommonSetupEvent" -> "common_setup";
                case "net.minecraftforge.fml.event.lifecycle.FMLClientSetupEvent",
                     "net.neoforged.fml.event.lifecycle.FMLClientSetupEvent" -> "client_setup";
                default -> null;
            };
            if (stage == null || active.get() != null) return;
        }
        active.remove();
        try {
            Class<?> base = container.getClass();
            while (base != null && !base.getName().endsWith(".fml.ModContainer")) base = base.getSuperclass();
            if (base == null) throw new NoSuchMethodException("ModContainer");
            Method info = base.getMethod("getModInfo");
            Object data = info.invoke(container);
            Class<?> api = info.getReturnType();
            begin(family, stage, (String) base.getMethod("getModId").invoke(container),
                    (String) api.getMethod("getDisplayName").invoke(data), api.getMethod("getVersion").invoke(data), event);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError ignored) { metadataUnavailable(); }
    }

    public static Consumer<Object> quilt(Consumer<Object> action, String stage) {
        if (!"main".equals(stage) && !"client".equals(stage) && !"init".equals(stage)
                && !"client_init".equals(stage)) return action;
        return entry -> {
            active.remove();
            try {
                Method provider = Class.forName("org.quiltmc.loader.api.entrypoint.EntrypointContainer",
                        false, entry.getClass().getClassLoader()).getMethod("getProvider");
                Method metadata = provider.getReturnType().getMethod("metadata");
                Object data = metadata.invoke(provider.invoke(entry));
                Class<?> api = metadata.getReturnType();
                Method version = api.getMethod("version");
                begin("quilt", stage, (String) api.getMethod("id").invoke(data),
                        (String) api.getMethod("name").invoke(data),
                        version.getReturnType().getMethod("raw").invoke(version.invoke(data)), null);
            } catch (ReflectiveOperationException | RuntimeException | LinkageError ignored) { metadataUnavailable(); }
            try {
                action.accept(entry);
            } catch (Throwable error) {
                complete(error, null);
                throw error;
            }
            complete(null, null);
        };
    }

    private static void metadataUnavailable() {
        if (missingMetadata.compareAndSet(false, true)) System.out.println("[oc-item] UNAVAILABLE MOD");
    }

    public static void complete(Throwable error, Object event) {
        Span span = active.get();
        if (span == null || span.event != event) return;
        active.remove();
        long micros = (System.nanoTime() - span.start) / 1000;
        String failure = error == null ? "-" : error.getClass().getName();
        System.out.println("[oc-item] END " + span.id + " " + micros + " " + failure);
    }

    public static void resource(Object key) {
        if (stopped || key == null) return;
        long time = System.nanoTime(), due = resources.get();
        if (time < due) return;
        try {
            String id = key.toString();
            if (!id.matches("[a-z0-9_.-]{1,64}:[a-z0-9_./-]{1,180}") || id.contains("..")) return;
            String kind = id.endsWith(".png") ? "IMAGE" : id.endsWith(".ogg") ? "SOUND" :
                    id.contains(":models/") && id.endsWith(".json") ? "MODEL" : "RESOURCE";
            if (resources.compareAndSet(due, time + StartupItems.PERIOD))
                System.out.println("[oc-item] " + kind + " " + id);
        } catch (RuntimeException | LinkageError ignored) { }
    }
}
