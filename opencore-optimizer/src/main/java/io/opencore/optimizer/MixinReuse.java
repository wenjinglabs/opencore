package io.opencore.optimizer;

import org.objectweb.asm.*;
import org.objectweb.asm.tree.ClassNode;

import java.lang.reflect.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Never bypass MixinProcessor. It still selects targets and runs plugin,
 * accessor, postprocessor and synthetic-class logic on every load.
 */
public final class MixinReuse {
    private MixinReuse() {}
    private record Deferred(ClassReader reader, int flags, String name) {}
    private static final Map<ClassNode, Deferred> pending = Collections.synchronizedMap(new WeakHashMap<>());
    static volatile boolean processorReady, transformerReady;
    static volatile MixinResults store;
    private static final ThreadLocal<MessageDigestHolder> hashes = ThreadLocal.withInitial(MessageDigestHolder::new);
    private static final class MessageDigestHolder {
        final java.security.MessageDigest sha = MixinResults.digest();
    }
    private static byte[] hash(byte[] bytes) { return hashes.get().sha.digest(bytes); }

    /** Called only at the pinned loader's ClassReader.accept site. */
    public static void read(ClassReader reader, ClassVisitor visitor, int flags, String name, byte[] input, Object owner) {
        MixinResults cache = store;
        if (cache != null && processorReady && transformerReady && cache.size() > 0 && name != null && visitor instanceof ClassNode node
                && owner.getClass().getName().equals("org.spongepowered.asm.mixin.transformer.MixinTransformer")
                && cache.match(name, hash(input), false) != null) {
            pending.put(node, new Deferred(reader, flags, name));
            return;
        }
        reader.accept(visitor, flags);
    }

    // Metadata only; keys are the fixed field names at our pinned call sites.
    // ClassValue separates loaders and does not keep obsolete classes alive.
    private static final ClassValue<ConcurrentHashMap<String, Field>> declared = new ClassValue<>() {
        @Override protected ConcurrentHashMap<String, Field> computeValue(Class<?> type) {
            return new ConcurrentHashMap<>();
        }
    };

    private static Field accessibleField(Class<?> type, String name) throws ReflectiveOperationException {
        Field field = type.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }

    @SuppressWarnings("removal")
    private static Object field(Object object, String name) throws ReflectiveOperationException {
        Class<?> type = object.getClass();
        // On older runtimes preserve the original per-call permission check.
        if (System.getSecurityManager() != null) return accessibleField(type, name).get(object);
        var fields = declared.get(type);
        Field found = fields.get(name);
        if (found == null) {
            found = accessibleField(type, name); // Do not cache lookup or access failures.
            Field raced = fields.putIfAbsent(name, found);
            if (raced != null) found = raced;
        }
        return found.get(object); // Always read the current object's current field.
    }

    // The four built-in coprocessors test class names before touching a node.
    // Unknown extensions always receive a fully parsed node.
    private static boolean untouched(Object processor, String name) {
        try {
            for (Object cp : (Iterable<?>) field(processor, "coprocessors")) {
                String key = switch (cp.getClass().getName()) {
                    case "org.spongepowered.asm.mixin.transformer.MixinCoprocessorAccessor" -> "accessorMixins";
                    case "org.spongepowered.asm.mixin.transformer.MixinCoprocessorNestHost" -> "nestHosts";
                    case "org.spongepowered.asm.mixin.transformer.MixinCoprocessorSyntheticInner" -> "syntheticInnerClasses";
                    case "org.spongepowered.asm.mixin.transformer.MixinCoprocessorPassthrough" -> "loadable";
                    default -> null;
                };
                if (key == null) return false;
                Object value = field(cp, key);
                if (value instanceof Map<?, ?> m ? m.containsKey(name) : ((Set<?>) value).contains(name)) return false;
            }
            return true;
        } catch (ReflectiveOperationException | RuntimeException ignored) { return false; }
    }

    public static void need(ClassNode node, Object processor, boolean coprocessorsOnly) {
        if (pending.isEmpty()) return;
        Deferred d = pending.get(node);
        if (d == null || (coprocessorsOnly && untouched(processor, d.name))) return;
        materialize(node);
    }

    private static void materialize(ClassNode node) {
        Deferred d = pending.remove(node);
        if (d == null) return;
        d.reader.accept(node, d.flags);
        MixinResults cache = store;
        if (cache != null) cache.materialized.incrementAndGet();
    }

    public static void identity(String name, byte[] input, ClassNode node) {
        Deferred d = pending.remove(node);
        MixinResults cache = store;
        if (cache == null || name == null) return;
        if (d != null) cache.unchanged.incrementAndGet();
        cache.remember(name, new MixinResults.Entry(hash(input), null, ""));
    }

    // Session IDs on @MixinMerged are process-local. Only rewrite exact
    // CONSTANT_Utf8 entries, never arbitrary byte sequences or code operands.
    static void session(byte[] bytes, String from, String to) {
        if (from.length() != 36 || to.length() != 36) throw new IllegalArgumentException();
        byte[] search = from.getBytes(StandardCharsets.US_ASCII);
        byte[] replacement = to.getBytes(StandardCharsets.US_ASCII);
        ClassReader reader = new ClassReader(bytes);
        for (int i = 1; i < reader.getItemCount(); i++) {
            int at = reader.getItem(i);
            if (at > 0 && bytes[at - 1] == 1 && reader.readUnsignedShort(at) == 36
                    && Arrays.equals(bytes, at + 2, at + 38, search, 0, 36)) {
                System.arraycopy(replacement, 0, bytes, at + 2, 36);
            }
        }
    }

    private static final String CANONICAL = "------------------------------------";

    /** Cache the expensive frame-computed output, keyed by the freshly transformed tree. */
    public static byte[] write(Object owner, ClassNode node) throws Throwable {
        materialize(node);
        MixinResults cache = store;
        String session = null;
        byte[] key = null;
        if (cache != null && node.name != null && node.attrs == null) {
            try {
                session = (String) field(field(owner, "processor"), "sessionId");
                ClassWriter snapshot = new ClassWriter(0);
                node.accept(snapshot);
                byte[] shape = snapshot.toByteArray();
                session(shape, session, CANONICAL);
                key = hash(shape);
                MixinResults.Entry entry = cache.match(node.name, key, true);
                if (entry != null) {
                    byte[] result = entry.output().clone();
                    session(result, entry.session(), session);
                    if (node.name.equals(new ClassReader(result).getClassName())) {
                        cache.remember(node.name, entry);
                        cache.compiled.incrementAndGet();
                        return result;
                    }
                }
            } catch (ReflectiveOperationException | RuntimeException | LinkageError ignored) {
                key = null;
            }
        }
        byte[] output;
        try {
            Method writer = owner.getClass().getSuperclass().getDeclaredMethod("writeClass", ClassNode.class);
            writer.setAccessible(true);
            output = (byte[]) writer.invoke(owner, node);
        } catch (InvocationTargetException failure) { throw failure.getCause(); }
        if (key != null && output != null && output.length <= MixinResults.CLASS_LIMIT)
            cache.remember(node.name, new MixinResults.Entry(key, output.clone(), session));
        return output;
    }
}
