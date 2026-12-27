package io.opencore.optimizer;

import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.Instrumentation;
import java.nio.file.Path;
import java.security.ProtectionDomain;
import java.util.*;
import java.util.concurrent.atomic.*;
import org.objectweb.asm.*;

/** Narrow call-site adapters for Fabric 0.16.14 and Mixin 0.15.5+0.8.7. */
public final class StartupHooks implements ClassFileTransformer, Opcodes {
    private static final String HOOK = "io/opencore/optimizer/StartupHooks";
    private static final String REUSE = "io/opencore/optimizer/MixinReuse";
    private static final String NODE = "Lorg/objectweb/asm/tree/ClassNode;";
    private static final String LOADER = "net/fabricmc/loader/impl/FabricLoaderImpl";
    private static final String BRIDGE = "io/opencore/openbridge/SystemBridge";
    private static final String MIXIN = "org/spongepowered/asm/mixin/transformer/";
    private static final String TREE = "org/spongepowered/asm/transformers/TreeTransformer";
    private static final String PROCESSOR = MIXIN + "MixinProcessor";
    private static final String TRANSFORMER = MIXIN + "MixinTransformer";
    private static final Map<String, String> PINS = Map.of(
        "net/fabricmc/loader/impl/FabricLoaderImpl", "5d6678f02850de9dae135522a56791063cbccf03a8973ceead5f37919edbbb5f",
        MIXIN + "MixinProcessor", "d9372130e8fce5621ffda053ffebc975c160b1245ac328c5b2be8e5f7d708cd0",
        MIXIN + "MixinCoprocessorNestHost", "4748d6480507ca56920643b1b5354d8b4e0383f40c34deb09302d93bc904dd58",
        MIXIN + "MixinCoprocessor", "bce03130c1e534d13e46458920d269ce4444b554287fee917fb7c9fc169cb29a",
        MIXIN + "MixinCoprocessors", "58f6eab40784d6fae52f81cc33c4b39eb289cbdd2c135b6a0d56b64618de646e",
        MIXIN + "MixinCoprocessorSyntheticInner", "f8eee26f3c77a93bb68246ff6c41b562721799ab7308ad8425fb2489ad48bd4a",
        MIXIN + "MixinTransformer", "260ef4af14680359feec2948a26a801376e247f585eb29b19f4324d0a5ce0912",
        MIXIN + "MixinCoprocessorPassthrough", "662f35e6fbb2e7c059340fe2c7135603ff8f8a8e05ec411fc930007ffee28ad7",
        MIXIN + "MixinCoprocessorAccessor", "9fbe8ad6fd3cffcfd6350ea2db2010d2983d52808f53de064d36bae4fb188a99",
        "org/spongepowered/asm/transformers/TreeTransformer", "994a2d5cd9be1b6161f0d5152b65049b94a2daf6632835770171045f541fc710"
    );
    private static final AtomicBoolean ended = new AtomicBoolean();
    private static final AtomicInteger classes = new AtomicInteger();
    private final boolean reuse;

    private StartupHooks(boolean reuse) { this.reuse = reuse; }

    private static boolean supported() throws Exception {
        for (var item : PINS.entrySet()) {
            try (var stream = StartupHooks.class.getClassLoader().getResourceAsStream(item.getKey() + ".class")) {
                if (stream == null || !matches(item.getKey(), stream.readAllBytes())) return false;
            }
        }
        return true;
    }

    private static boolean matches(String name, byte[] bytes) {
        return MixinResults.hex(MixinResults.digest().digest(bytes)).equals(PINS.get(name));
    }

    static void install(Instrumentation instrumentation, boolean allowCache) {
        boolean reuse = false;
        try {
            if (allowCache && Boolean.parseBoolean(System.getProperty("opencore.mixinCache", "true")) && supported()) {
                MixinResults cache = MixinResults.open(Path.of(System.getProperty("opencore.startup.instance")).toRealPath());
                if (cache != null) {
                    MixinReuse.store = cache;
                    reuse = true;
                    System.out.println("[oc-mixin] ready entries=" + cache.size());
                }
            }
        } catch (Exception | LinkageError failure) {
            System.err.println("[oc-mixin] unavailable " + failure.getClass().getSimpleName());
        }
        instrumentation.addTransformer(new StartupHooks(reuse));
        // Hosts without the game status bridge still release startup data.
        if (reuse && StartupHooks.class.getClassLoader().getResource(BRIDGE + ".class") == null)
            java.util.concurrent.CompletableFuture.delayedExecutor(60, java.util.concurrent.TimeUnit.SECONDS)
                    .execute(StartupHooks::finish);
    }

    private static final class Count {
        final String stage;
        final int total;
        int done;
        Count(String stage, int total) { this.stage = stage; this.total = total; }
        void report() { System.out.println("[oc-progress] " + stage + " " + done + " " + total); }
    }
    private static final ThreadLocal<Count> progress = new ThreadLocal<>();

    public static void begin(List<?> entries, String stage) {
        if (!"client".equals(stage) && !"main".equals(stage)) return;
        Count count = new Count(stage, entries.size());
        progress.set(count);
        count.report();
    }

    public static void initializing(Object container, String stage) {
        Count count = progress.get();
        if (count != null && count.stage.equals(stage))
            StartupItems.begin(container, stage, count.done, count.total);
    }

    public static void step(String stage) {
        Count count = progress.get();
        if (count == null || !count.stage.equals(stage)) return;
        StartupItems.done(stage, count.done + 1);
        if (++count.done == count.total || count.done % Math.max(1, count.total / 10) == 0) count.report();
        if (count.done >= count.total) progress.remove();
    }

    public static void classSeen(String name) {
        if (ended.get()) return;
        int n = classes.incrementAndGet();
        if (progress.get() == null) StartupItems.transforming(name, n);
        if (n % 1000 == 0) System.out.println("[oc-progress] classes " + n + " 0");
    }

    public static void finish() {
        if (!ended.compareAndSet(false, true)) return;
        MixinResults cache = MixinReuse.store;
        MixinReuse.store = null;
        if (cache == null) return;
        Thread worker = new Thread(() -> {
            try {
                cache.publish();
                System.out.println("[oc-mixin] unchanged=" + cache.unchanged + " compiled=" + cache.compiled
                        + " materialized=" + cache.materialized);
            } catch (Exception ignored) { System.err.println("[oc-mixin] publish failed"); }
        }, "OpenCore-cache");
        worker.setDaemon(true);
        worker.start();
    }

    @Override public byte[] transform(ClassLoader loader, String name, Class<?> prior, ProtectionDomain domain, byte[] bytes) {
        if (name == null || loader != StartupHooks.class.getClassLoader()) return null;
        boolean bridge = reuse && BRIDGE.equals(name);
        if (!bridge && !LOADER.equals(name) && !TRANSFORMER.equals(name)
                && !(reuse && (PROCESSOR.equals(name) || TREE.equals(name)))) return null;
        if (!bridge && !matches(name, bytes)) return null;
        ClassReader reader = new ClassReader(bytes);
        ClassWriter writer = new ClassWriter(reader, (TREE.equals(name) || TRANSFORMER.equals(name)) ? ClassWriter.COMPUTE_FRAMES : ClassWriter.COMPUTE_MAXS);
        int[] loads = {0}, edits = {0};
        reader.accept(new ClassVisitor(ASM9, writer) {
            @Override public MethodVisitor visitMethod(int flags, String method, String desc, String sig, String[] exceptions) {
                MethodVisitor target = super.visitMethod(flags, method, desc, sig, exceptions);
                boolean transform = TRANSFORMER.equals(name) && method.equals("transformClass") && desc.endsWith(";[B)[B");
                boolean apply = PROCESSOR.equals(name) && method.equals("applyMixins");
                boolean entry = LOADER.equals(name) && method.equals("invokeEntrypoints");
                boolean read = TREE.equals(name) && method.equals("readClass") && desc.contains("[BZ)");
                boolean end = bridge && method.equals("gameExchange") && desc.equals("([I)[I");
                if (!transform && !apply && !entry && !read && !end) return target;
                return new MethodVisitor(ASM9, target) {
                    int returns;
                    void call(String owner, String fn, String type) {
                        mv.visitMethodInsn(INVOKESTATIC, owner, fn, type, false);
                        edits[0]++;
                    }
                    @Override public void visitCode() {
                        super.visitCode();
                        if (end) call(HOOK, "finish", "()V");
                        if (transform) {
                            mv.visitVarInsn(ALOAD, 2);
                            call(HOOK, "classSeen", "(Ljava/lang/String;)V");
                        }
                    }
                    @Override public void visitVarInsn(int op, int slot) {
                        super.visitVarInsn(op, slot);
                        if (apply && op == ALOAD && slot == 3) {
                            // Pinned processor: process(), postProcess() on both paths.
                            int n = ++loads[0];
                            mv.visitInsn(DUP);
                            mv.visitVarInsn(ALOAD, 0);
                            mv.visitInsn(n == 1 || n == 8 || n == 10 ? ICONST_1 : ICONST_0);
                            call(REUSE, "need", "(" + NODE + "Ljava/lang/Object;Z)V");
                        }
                    }
                    @Override public void visitInsn(int op) {
                        if (transform && reuse && op == ARETURN && ++returns == 2) {
                            mv.visitVarInsn(ALOAD, 2);
                            mv.visitVarInsn(ALOAD, 3);
                            mv.visitVarInsn(ALOAD, 4);
                            call(REUSE, "identity", "(Ljava/lang/String;[B" + NODE + ")V");
                        }
                        super.visitInsn(op);
                    }
                    @Override public void visitMethodInsn(int op, String owner, String fn, String type, boolean itf) {
                        if (read && fn.equals("accept")) {
                            mv.visitVarInsn(ALOAD, 1);
                            mv.visitVarInsn(ALOAD, 2);
                            mv.visitVarInsn(ALOAD, 0);
                            call(REUSE, "read", "(Lorg/objectweb/asm/ClassReader;Lorg/objectweb/asm/ClassVisitor;ILjava/lang/String;[BLjava/lang/Object;)V");
                            return;
                        }
                        if (transform && reuse && fn.equals("writeClass")) {
                            call(REUSE, "write", "(Ljava/lang/Object;" + NODE + ")[B");
                            return;
                        }
                        if (entry && fn.equals("getEntrypoint")
                                && owner.equals("net/fabricmc/loader/api/entrypoint/EntrypointContainer")) {
                            mv.visitInsn(DUP);
                            mv.visitVarInsn(ALOAD, 1);
                            call(HOOK, "initializing", "(Ljava/lang/Object;Ljava/lang/String;)V");
                        }
                        super.visitMethodInsn(op, owner, fn, type, itf);
                        if (entry && fn.equals("getEntrypointContainers")) {
                            mv.visitInsn(DUP);
                            mv.visitVarInsn(ALOAD, 1);
                            call(HOOK, "begin", "(Ljava/util/List;Ljava/lang/String;)V");
                        }
                        if (entry && owner.equals("java/util/function/Consumer") && fn.equals("accept")) {
                            mv.visitVarInsn(ALOAD, 1);
                            call(HOOK, "step", "(Ljava/lang/String;)V");
                        }
                    }
                };
            }
        }, 0);
        if (edits[0] == 0 || PROCESSOR.equals(name) && loads[0] != 12) return null;
        byte[] result = writer.toByteArray();
        if (PROCESSOR.equals(name)) MixinReuse.processorReady = true;
        if (TRANSFORMER.equals(name) && edits[0] == 3) MixinReuse.transformerReady = true;
        return result;
    }
}
