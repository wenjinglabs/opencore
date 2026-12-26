package io.opencore.optimizer;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassVisitor;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;

import static org.junit.Assert.*;

public class StartupProfileTest implements Opcodes {
    @Rule public TemporaryFolder temp = new TemporaryFolder();

    @Test public void reportIsBoundedAndEscapesUntrustedNames() throws Exception {
        Path file = temp.getRoot().toPath().resolve("profile.tsv");
        StartupProfile session = new StartupProfile(file);
        session.add(new StartupProfile.Span(1, "mod", "main:demo\n\t" + "a".repeat(200), 2, 7));
        session.write("partial");
        List<String> lines = Files.readAllLines(file);
        assertEquals(2, lines.size());
        assertTrue(lines.get(0).startsWith("oc-startup-v1\t"));
        String[] fields = lines.get(1).split("\t");
        assertEquals(6, fields.length);
        assertEquals(160, fields[5].length());
        assertTrue(fields[5].startsWith("main:demo__"));
    }

    @Test public void skipsGameClassesAndUnrelatedClassLoaders() {
        StartupTransformer transformer = new StartupTransformer();
        assertNull(transformer.transform(getClass().getClassLoader(), "net/minecraft/class_310", null, null, null));
        assertNull(transformer.transform(null, "net/fabricmc/loader/impl/FabricLoaderImpl", null, null, null));
        assertNull(transformer.transform(getClass().getClassLoader(), null, null, null, null));
    }

    @Test public void bracketsOnlyTheKnownKnotByteReadAndPreservesReturnValue() throws Exception {
        String owner = "net/fabricmc/loader/impl/launch/knot/KnotClassDelegate";
        String type = "(Ljava/lang/String;Z)[B";
        ClassWriter w = new ClassWriter(ClassWriter.COMPUTE_MAXS);
        w.visit(V17, ACC_PUBLIC, owner, null, "java/lang/Object", null);
        MethodVisitor m = w.visitMethod(ACC_PUBLIC, "<init>", "()V", null, null);
        m.visitCode();
        m.visitVarInsn(ALOAD, 0);
        m.visitMethodInsn(INVOKESPECIAL, "java/lang/Object", "<init>", "()V", false);
        m.visitInsn(RETURN);
        m.visitMaxs(0, 0);
        m.visitEnd();
        m = w.visitMethod(ACC_PRIVATE, "getPreMixinClassByteArray", type, null, null);
        m.visitCode();
        m.visitInsn(ICONST_2);
        m.visitIntInsn(NEWARRAY, T_BYTE);
        m.visitInsn(ARETURN);
        m.visitMaxs(0, 0);
        m.visitEnd();
        m = w.visitMethod(ACC_PUBLIC, "getPostMixinClassByteArray", type, null, null);
        m.visitCode();
        m.visitVarInsn(ALOAD, 0);
        m.visitVarInsn(ALOAD, 1);
        m.visitVarInsn(ILOAD, 2);
        m.visitMethodInsn(INVOKESPECIAL, owner, "getPreMixinClassByteArray", type, false);
        m.visitInsn(ARETURN);
        m.visitMaxs(0, 0);
        m.visitEnd();
        w.visitEnd();
        byte[] data = new StartupTransformer().transform(getClass().getClassLoader(), owner, null, null, w.toByteArray());
        int[] calls = {0};
        new ClassReader(data).accept(new ClassVisitor(ASM9) {
            @Override public MethodVisitor visitMethod(int flags, String name, String desc,
                    String signature, String[] exceptions) {
                return new MethodVisitor(ASM9) {
                    @Override public void visitMethodInsn(int op, String owner, String name, String desc, boolean itf) {
                        if (owner.equals("io/opencore/optimizer/StartupProfile")) calls[0]++;
                    }
                };
            }
        }, 0);
        assertEquals(2, calls[0]);
        class FixtureLoader extends ClassLoader {
            FixtureLoader() { super(StartupProfile.class.getClassLoader()); }
            Class<?> load() { return defineClass(null, data, 0, data.length); }
        }
        Class<?> fixture = new FixtureLoader().load();
        assertArrayEquals(new byte[2], (byte[]) fixture.getMethod("getPostMixinClassByteArray", String.class, boolean.class)
                .invoke(fixture.getConstructor().newInstance(), "foo", true));
    }
}
