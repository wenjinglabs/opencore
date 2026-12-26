package io.opencore.optimizer;

import java.lang.instrument.ClassFileTransformer;
import java.security.ProtectionDomain;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassVisitor;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;

/** Optional, stack-neutral probes. No game classes are rewritten or resolved. */
final class StartupTransformer implements ClassFileTransformer, Opcodes {
    private static final String IMPL = "net/fabricmc/loader/impl/";
    private static final String LOADER = IMPL + "FabricLoaderImpl";
    private static final String KNOT = IMPL + "launch/knot/KnotClassDelegate";
    private static final String CONTAINER = "net/fabricmc/loader/api/entrypoint/EntrypointContainer";
    private static final String BRIDGE = "io/opencore/openbridge/SystemBridge";
    private static final String PROBE = "io/opencore/optimizer/StartupProfile";

    @Override public byte[] transform(ClassLoader loader, String owner, Class<?> redefining,
            ProtectionDomain domain, byte[] bytes) {
        if (loader != StartupProfile.class.getClassLoader() || owner == null || redefining != null) return null;
        if (!owner.equals(KNOT) && !owner.equals(LOADER) && !owner.equals(BRIDGE)
                && !owner.equals(IMPL + "game/GameProviderHelper")
                && !owner.equals(IMPL + "launch/FabricMixinBootstrap")
                && !owner.equals(IMPL + "discovery/ModDiscoverer")
                && !owner.equals(IMPL + "discovery/ModResolver")) return null;
        try {
            ClassReader reader = new ClassReader(bytes);
            ClassWriter writer = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
            reader.accept(new ClassVisitor(ASM9, writer) {
                @Override public MethodVisitor visitMethod(int flags, String name, String desc,
                        String signature, String[] exceptions) {
                    MethodVisitor base = super.visitMethod(flags, name, desc, signature, exceptions);
                    if (owner.equals(BRIDGE) && name.equals("gameExchange") && desc.equals("([I)[I")) {
                        return new MethodVisitor(ASM9, base) {
                            @Override public void visitCode() {
                                super.visitCode();
                                mv.visitMethodInsn(INVOKESTATIC, PROBE, "firstReport", "()V", false);
                            }
                        };
                    }
                    if (owner.equals(KNOT) && name.equals("getPostMixinClassByteArray")
                            && desc.equals("(Ljava/lang/String;Z)[B") && (flags & ACC_STATIC) == 0) {
                        return new Probe(base, null) {
                            @Override public void visitMethodInsn(int op, String type, String method,
                                    String descriptor, boolean itf) {
                                String kind = type.equals(KNOT) && method.equals("getPreMixinClassByteArray")
                                        ? "classBytes" : type.equals("org/spongepowered/asm/mixin/transformer/IMixinTransformer")
                                        && method.equals("transformClassBytes") ? "mixin" : null;
                                if (kind != null) {
                                    mv.visitLdcInsn(kind);
                                    mv.visitVarInsn(ALOAD, 1);
                                    call("enter", "(Ljava/lang/String;Ljava/lang/String;)V");
                                }
                                super.visitMethodInsn(op, type, method, descriptor, itf);
                                if (kind != null) end(kind);
                            }
                        };
                    }
                    if (owner.equals(LOADER) && name.equals("invokeEntrypoints")
                            && desc.equals("(Ljava/lang/String;Ljava/lang/Class;Ljava/util/function/Consumer;)V")
                            && (flags & ACC_STATIC) == 0) {
                        return new Probe(base, "entrypoints") {
                            private boolean pending;
                            @Override public void visitMethodInsn(int op, String type, String method,
                                    String descriptor, boolean itf) {
                                if (op == INVOKEINTERFACE && type.equals(CONTAINER) && method.equals("getEntrypoint")
                                        && descriptor.equals("()Ljava/lang/Object;")) {
                                    mv.visitInsn(DUP);
                                    mv.visitVarInsn(ALOAD, 1);
                                    call("mod", "(Ljava/lang/Object;Ljava/lang/String;)V");
                                    pending = true;
                                }
                                super.visitMethodInsn(op, type, method, descriptor, itf);
                                if (pending && type.equals("java/util/function/Consumer") && method.equals("accept")) {
                                    end("mod");
                                    pending = false;
                                }
                            }
                        };
                    }
                    String phase = switch (owner + "." + name) {
                        case LOADER + ".dumpModList" -> "modList";
                        case LOADER + ".freeze" -> "freeze";
                        case LOADER + ".loadAccessWideners" -> "accessWideners";
                        case IMPL + "game/GameProviderHelper.deobfuscate0" -> "remap";
                        case IMPL + "launch/FabricMixinBootstrap.init" -> "mixinInit";
                        case IMPL + "discovery/ModDiscoverer.discoverMods" -> "discover";
                        case IMPL + "discovery/ModResolver.resolve" -> "resolve";
                        default -> null;
                    };
                    return phase == null ? base : new Probe(base, phase);
                }
            }, 0);
            return writer.toByteArray();
        } catch (RuntimeException | LinkageError ex) {
            StartupProfile.unavailable();
            return null;
        }
    }

    private static class Probe extends MethodVisitor {
        final String phase;
        Probe(MethodVisitor base, String phase) {
            super(ASM9, base);
            this.phase = phase;
        }
        void call(String name, String desc) {
            mv.visitMethodInsn(INVOKESTATIC, PROBE, name, desc, false);
        }
        void end(String name) {
            mv.visitLdcInsn(name);
            call("exit", "(Ljava/lang/String;)V");
        }
        @Override public void visitCode() {
            super.visitCode();
            if (phase != null) {
                mv.visitLdcInsn(phase);
                mv.visitLdcInsn("-");
                call("enter", "(Ljava/lang/String;Ljava/lang/String;)V");
            }
        }
        @Override public void visitInsn(int opcode) {
            if (phase != null && opcode >= IRETURN && opcode <= RETURN) end(phase);
            super.visitInsn(opcode);
        }
    }
}
