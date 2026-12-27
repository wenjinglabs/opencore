package io.opencore.optimizer;

import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.lang.reflect.InvocationTargetException;
import java.nio.charset.StandardCharsets;
import org.junit.Test;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;
import static org.junit.Assert.*;

public class StartupMonitorTest implements Opcodes {
    public static class Metadata {
        public Metadata getModInfo() { return this; }
        public String getModId() { return "example"; }
        public String getDisplayName() { return "Example"; }
        public String getVersion() { return "1.2.3"; }
    }

    static final class Fixture extends ClassLoader {
        Fixture() { super(StartupMonitorTest.class.getClassLoader()); }
        Class<?> load(byte[] bytes) { return defineClass(null, bytes, 0, bytes.length); }
    }

    private static byte[] fixture(String owner, String parent, boolean target, boolean fail) {
        ClassWriter w = new ClassWriter(ClassWriter.COMPUTE_MAXS);
        w.visit(V17, ACC_PUBLIC, owner, null, parent, null);
        MethodVisitor mv = w.visitMethod(ACC_PUBLIC, "<init>", "()V", null, null);
        mv.visitCode();
        mv.visitVarInsn(ALOAD, 0);
        mv.visitMethodInsn(INVOKESPECIAL, parent, "<init>", "()V", false);
        mv.visitInsn(RETURN);
        mv.visitMaxs(0, 0);
        mv.visitEnd();
        if (target) {
            mv = w.visitMethod(ACC_PUBLIC, "constructMod", "()V", null, null);
            mv.visitCode();
            if (fail) {
                mv.visitTypeInsn(NEW, "java/lang/IllegalStateException");
                mv.visitInsn(DUP);
                mv.visitLdcInsn("private detail");
                mv.visitMethodInsn(INVOKESPECIAL, "java/lang/IllegalStateException", "<init>", "(Ljava/lang/String;)V", false);
                mv.visitInsn(ATHROW);
            } else mv.visitInsn(RETURN);
            mv.visitMaxs(0, 0);
            mv.visitEnd();
        }
        w.visitEnd();
        return w.toByteArray();
    }

    @Test public void fmlPreservesReturnAndThrowAndOmitsExceptionMessages() throws Exception {
        PrintStream original = System.out;
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        try {
            System.setOut(new PrintStream(output));
            for (String family : new String[]{"forge", "neoforge"}) {
                boolean fail = family.equals("neoforge");
                String owner = fail ? StartupMonitor.NEO : StartupMonitor.FORGE;
                String parent = "fixture/fml/ModContainer";
                Fixture loader = new Fixture();
                loader.load(fixture(parent, Metadata.class.getName().replace('.', '/'), false, false));
                StartupMonitor monitor = new StartupMonitor(family);
                byte[] raw = fixture(owner, parent, true, fail);
                byte[] data = monitor.transform(loader, owner, null, null, raw);
                assertNotNull(data);
                Class<?> type = loader.load(data);
                try {
                    type.getMethod("constructMod").invoke(type.getConstructor().newInstance());
                    assertFalse(fail);
                } catch (InvocationTargetException error) {
                    assertTrue(fail);
                    assertTrue(error.getCause() instanceof IllegalStateException);
                    assertEquals("private detail", error.getCause().getMessage());
                }
                assertNull(monitor.transform(loader, owner, null, null, fixture(owner, parent, false, false)));
            }
        } finally { System.setOut(original); }
        String text = output.toString(StandardCharsets.UTF_8);
        assertTrue(text.contains(" forge construct example RXhhbXBsZQ 1.2.3"));
        assertTrue(text.contains(" neoforge construct example RXhhbXBsZQ 1.2.3"));
        assertEquals(2, text.lines().filter(l -> l.startsWith("[oc-item] END ")).count());
        assertTrue(text.contains("java.lang.IllegalStateException"));
        assertFalse(text.contains("private detail"));
    }

    @Test public void classSamplesDoNotNeedAsmOrModifyTheGameClass() {
        StartupMonitor monitor = new StartupMonitor("vanilla");
        assertNull(monitor.transform(getClass().getClassLoader(), "enn", null, null, new byte[0]));
        assertNull(monitor.transform(getClass().getClassLoader(), StartupMonitor.FORGE, null, null, new byte[0]));
    }
}
