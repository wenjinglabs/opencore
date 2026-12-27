package io.opencore.optimizer;

import java.util.jar.JarFile;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.analysis.Analyzer;
import org.objectweb.asm.tree.analysis.BasicVerifier;

/** Apply the shipped observer to actual loader bytes without defining any loader class. */
public final class CheckLoaderHooks {
    public static void main(String[] args) throws Exception {
        String family = args[0];
        try (JarFile jar = new JarFile(args[1])) {
            switch (family) {
                case "forge" -> {
                    check(jar, family, StartupMonitor.FORGE, "constructMod", "construct");
                    check(jar, family, StartupMonitor.FORGE, "acceptEvent", "construct");
                }
                case "neoforge" -> {
                    check(jar, family, StartupMonitor.NEO, "constructMod", "construct");
                    check(jar, family, StartupMonitor.NEO_BASE, "acceptEvent", "construct");
                }
                case "quilt" -> check(jar, family, StartupMonitor.QUILT, "invoke0", "quilt");
                default -> throw new IllegalArgumentException("unsupported loader");
            }
        }
    }

    private static void check(JarFile jar, String family, String owner, String target, String hook) throws Exception {
        var entry = jar.getJarEntry(owner + ".class");
        if (entry == null || entry.getSize() > 2_000_000) throw new AssertionError(owner);
        byte[] raw;
        try (var input = jar.getInputStream(entry)) { raw = input.readAllBytes(); }
        byte[] edited = new StartupMonitor(family).transform(CheckLoaderHooks.class.getClassLoader(),
                owner, null, null, raw);
        if (edited == null) throw new AssertionError("unmatched " + owner);
        ClassNode node = new ClassNode();
        new ClassReader(edited).accept(node, ClassReader.EXPAND_FRAMES);
        for (var method : node.methods) {
            if (!method.name.equals(target)) continue;
            int starts = 0, ends = 0;
            for (var insn : method.instructions) {
                if (insn instanceof MethodInsnNode call &&
                        call.owner.equals("io/opencore/optimizer/StartupMonitor")) {
                    if (call.name.equals(hook)) starts++;
                    if (call.name.equals("complete")) ends++;
                }
            }
            if (starts == 0) continue;
            if (starts != 1 || !family.equals("quilt") && ends < 2) throw new AssertionError(target);
            new Analyzer<>(new BasicVerifier()).analyze(owner, method);
            System.out.println(family + " verified " + target);
            return;
        }
        throw new AssertionError("missing hook in " + target);
    }
}
