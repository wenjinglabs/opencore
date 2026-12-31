package io.opencore.optimizer;

import org.junit.After;
import org.junit.Before;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.ClassNode;
import java.lang.reflect.Field;
import java.nio.file.Path;
import java.util.*;
import static org.junit.Assert.*;

/** Exercises the real read/need fallback using inert fixtures of the pinned ABI shapes. */
public class MixinFieldLookupTest {
    private static final String PKG = "org.spongepowered.asm.mixin.transformer.";
    private static final String TARGET = "demo.Target";
    private static final byte[] INPUT = bytes(TARGET, "java.lang.Object");
    @Rule public TemporaryFolder temp = new TemporaryFolder();
    private final List<ClassNode> nodes = new ArrayList<>();
    private MixinResults oldStore;
    private boolean oldProcessorReady, oldTransformerReady;
    private Object owner;

    private static byte[] bytes(String name, String parent, String... fields) {
        String superName = parent.replace('.', '/');
        ClassWriter w = new ClassWriter(0);
        w.visit(Opcodes.V17, Opcodes.ACC_PUBLIC, name.replace('.', '/'), null, superName, null);
        for (String field : fields)
            w.visitField(Opcodes.ACC_PRIVATE, field, "Ljava/lang/Object;", null, null).visitEnd();
        MethodVisitor ctor = w.visitMethod(Opcodes.ACC_PUBLIC, "<init>", "()V", null, null);
        ctor.visitCode();
        ctor.visitVarInsn(Opcodes.ALOAD, 0);
        ctor.visitMethodInsn(Opcodes.INVOKESPECIAL, superName, "<init>", "()V", false);
        ctor.visitInsn(Opcodes.RETURN);
        ctor.visitMaxs(1, 1);
        ctor.visitEnd();
        w.visitEnd();
        return w.toByteArray();
    }

    private static final class FixtureLoader extends ClassLoader {
        Class<?> define(String name, String parent, String... fields) {
            byte[] data = bytes(name, parent, fields);
            return defineClass(name, data, 0, data.length);
        }
        Object object(String suffix, String... fields) throws ReflectiveOperationException {
            return define(PKG + suffix, "java.lang.Object", fields).getConstructor().newInstance();
        }
    }
    private static final class Processor {
        private Object coprocessors;
        Processor(Object... members) { coprocessors = List.of(members); }
    }
    private static void set(Object receiver, String key, Object value) throws ReflectiveOperationException {
        Field f = receiver.getClass().getDeclaredField(key);
        f.setAccessible(true);
        f.set(receiver, value);
    }

    @Before public void ready() throws Exception {
        oldStore = MixinReuse.store;
        oldProcessorReady = MixinReuse.processorReady;
        oldTransformerReady = MixinReuse.transformerReady;
        owner = new FixtureLoader().object("MixinTransformer");
        Path index = temp.getRoot().toPath().resolve("fixture.mix");
        MixinResults cache = new MixinResults(index, "unit");
        cache.remember(TARGET, new MixinResults.Entry(MixinResults.digest().digest(INPUT), null, ""));
        cache.publish();
        MixinReuse.store = new MixinResults(index, "unit");
        MixinReuse.processorReady = MixinReuse.transformerReady = true;
    }

    @After public void restore() {
        for (ClassNode node : nodes) MixinReuse.identity(TARGET, INPUT, node);
        MixinReuse.store = oldStore;
        MixinReuse.processorReady = oldProcessorReady;
        MixinReuse.transformerReady = oldTransformerReady;
    }

    private ClassNode deferred() {
        ClassNode node = new ClassNode();
        nodes.add(node);
        MixinReuse.read(new ClassReader(INPUT), node, 0, TARGET, INPUT, owner);
        assertNull("fixture must exercise a deferred cache hit", node.name);
        return node;
    }
    private static void assertMaterialized(ClassNode node) { assertEquals("demo/Target", node.name); }

    @Test public void readsLiveMembershipAndReplacedFieldsOnEveryNeed() throws Exception {
        var loader = new FixtureLoader();
        Object cp = loader.object("MixinCoprocessorAccessor", "accessorMixins");
        Map<String, Object> map = new HashMap<>();
        set(cp, "accessorMixins", map);
        Processor processor = new Processor(cp);
        ClassNode node = deferred();
        MixinReuse.need(node, processor, true);
        assertNull(node.name);
        map.put(TARGET, Boolean.TRUE);
        MixinReuse.need(node, processor, true);
        assertMaterialized(node);

        node = deferred();
        set(cp, "accessorMixins", Map.of());
        MixinReuse.need(node, processor, true);
        assertNull(node.name);
        Object pass = loader.object("MixinCoprocessorPassthrough", "loadable");
        set(pass, "loadable", Set.of(TARGET));
        processor.coprocessors = List.of(pass);
        MixinReuse.need(node, processor, true);
        assertMaterialized(node);
    }

    @Test public void sameNamedClassesFromDistinctLoadersUseSeparateMetadata() throws Exception {
        Object a = new FixtureLoader().object("MixinCoprocessorPassthrough", "loadable");
        Object b = new FixtureLoader().object("MixinCoprocessorPassthrough", "loadable");
        assertNotSame(a.getClass(), b.getClass());
        set(a, "loadable", Set.of());
        set(b, "loadable", Set.of());
        ClassNode node = deferred();
        MixinReuse.need(node, new Processor(a), true);
        assertNull(node.name);
        MixinReuse.need(node, new Processor(b), true);
        assertNull("wrong-loader Field would force materialization", node.name);
        set(b, "loadable", Set.of(TARGET));
        MixinReuse.need(node, new Processor(a), true);
        assertNull(node.name);
        MixinReuse.need(node, new Processor(b), true);
        assertMaterialized(node);
    }

    @Test public void unknownMissingInheritedOrIllTypedMetadataStillMaterializes() throws Exception {
        Object missing = new FixtureLoader().object("MixinCoprocessorNestHost");
        Object wrong = new FixtureLoader().object("MixinCoprocessorSyntheticInner", "syntheticInnerClasses");
        set(wrong, "syntheticInnerClasses", 12);
        var loader = new FixtureLoader();
        String base = PKG + "FieldBase";
        loader.define(base, "java.lang.Object", "loadable");
        Object inherited = loader.define(PKG + "MixinCoprocessorPassthrough", base).getConstructor().newInstance();
        for (Object member : List.of(new Object(), missing, wrong, inherited)) {
            ClassNode node = deferred();
            MixinReuse.need(node, new Processor(member), true);
            assertMaterialized(node);
        }
        ClassNode node = deferred();
        MixinReuse.need(node, new Processor(), false);
        assertMaterialized(node);
    }
}
