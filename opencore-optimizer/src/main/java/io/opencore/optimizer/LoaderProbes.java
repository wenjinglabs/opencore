package io.opencore.optimizer;

import org.objectweb.asm.*;

/** Match only Java FML construction, Quilt's consumer and resource lookup signatures. */
final class LoaderProbes implements Opcodes {
    private LoaderProbes() {}
    private static final String CALLBACK = "io/opencore/optimizer/StartupMonitor";

    static byte[] apply(String owner, byte[] bytes, String family, boolean resource) {
        ClassReader reader = new ClassReader(bytes);
        if (!owner.equals(reader.getClassName())) return null;
        ClassWriter writer = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
        int[] matches = {0};
        reader.accept(new ClassVisitor(ASM9, writer) {
            @Override public MethodVisitor visitMethod(int flags, String name, String desc,
                    String sig, String[] exceptions) {
                MethodVisitor base = super.visitMethod(flags, name, desc, sig, exceptions);
                if ((flags & (ACC_NATIVE | ACC_ABSTRACT)) != 0) return base;
                boolean stat = (flags & ACC_STATIC) != 0;
                boolean quilt = owner.equals(StartupMonitor.QUILT);
                boolean setup = name.equals("acceptEvent") && !stat && (
                        owner.equals(StartupMonitor.FORGE) && desc.equals("(Lnet/minecraftforge/eventbus/api/Event;)V")
                        || owner.equals(StartupMonitor.NEO_BASE) && desc.equals("(Lnet/neoforged/bus/api/Event;)V"));
                if (resource) {
                    if (stat || !(desc.equals("(Lnet/minecraft/resources/ResourceLocation;)Ljava/util/Optional;")
                            || desc.equals("(Lnet/minecraft/class_2960;)Ljava/util/Optional;"))) return base;
                } else if (quilt) {
                    if (!stat || !name.equals("invoke0") ||
                            !desc.equals("(Ljava/lang/String;Ljava/lang/Class;Ljava/util/function/Consumer;)V")) return base;
                } else if (!setup && (owner.equals(StartupMonitor.NEO_BASE) || stat ||
                        !name.equals("constructMod") || !desc.equals("()V"))) return base;
                matches[0]++;
                return new MethodVisitor(ASM9, base) {
                    private void event() {
                        if (setup) mv.visitVarInsn(ALOAD, 1);
                        else mv.visitInsn(ACONST_NULL);
                    }
                    private void complete() {
                        event();
                        mv.visitMethodInsn(INVOKESTATIC, CALLBACK, "complete", "(Ljava/lang/Throwable;Ljava/lang/Object;)V", false);
                    }
                    final Label start = new Label(), end = new Label();
                    @Override public void visitCode() {
                        super.visitCode();
                        if (resource) {
                            mv.visitVarInsn(ALOAD, 1);
                            mv.visitMethodInsn(INVOKESTATIC, CALLBACK, "resource", "(Ljava/lang/Object;)V", false);
                        } else if (quilt) {
                            mv.visitVarInsn(ALOAD, 2);
                            mv.visitVarInsn(ALOAD, 0);
                            mv.visitMethodInsn(INVOKESTATIC, CALLBACK, "quilt",
                                    "(Ljava/util/function/Consumer;Ljava/lang/String;)Ljava/util/function/Consumer;", false);
                            mv.visitVarInsn(ASTORE, 2);
                        } else {
                            mv.visitVarInsn(ALOAD, 0);
                            mv.visitLdcInsn(family);
                            event();
                            mv.visitMethodInsn(INVOKESTATIC, CALLBACK, "construct",
                                    "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/Object;)V", false);
                            mv.visitLabel(start);
                        }
                    }
                    @Override public void visitInsn(int op) {
                        if (!resource && !quilt && op == RETURN) {
                            mv.visitInsn(ACONST_NULL);
                            complete();
                        }
                        super.visitInsn(op);
                    }
                    @Override public void visitMaxs(int stack, int locals) {
                        if (!resource && !quilt) {
                            // Append after existing handlers so caught exceptions stay internal.
                            mv.visitTryCatchBlock(start, end, end, "java/lang/Throwable");
                            mv.visitLabel(end);
                            Object[] frame = setup ? new Object[]{owner, Type.getArgumentTypes(desc)[0].getInternalName()}
                                    : new Object[]{owner};
                            mv.visitFrame(F_FULL, frame.length, frame, 1, new Object[]{"java/lang/Throwable"});
                            mv.visitInsn(DUP);
                            complete();
                            mv.visitInsn(ATHROW);
                        }
                        super.visitMaxs(stack, locals);
                    }
                };
            }
        }, 0);
        return matches[0] == 0 || resource && matches[0] != 1 ? null : writer.toByteArray();
    }
}
