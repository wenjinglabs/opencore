package org.spongepowered.asm.mixin.transformer;
import java.util.*;
// Inert stand-ins for the four pinned field layouts; not the real Mixin implementation.
public final class Fixture {
    public static Object owner() { return new MixinTransformer(); }
    public static Object processor() { return new MixinProcessor(); }
}
final class MixinTransformer {}
final class MixinProcessor {
    private final Iterable<?> coprocessors = List.of(new MixinCoprocessorAccessor(), new MixinCoprocessorNestHost(),
            new MixinCoprocessorSyntheticInner(), new MixinCoprocessorPassthrough());
}
final class MixinCoprocessorAccessor { private final Map<String,Object> accessorMixins = new HashMap<>(); }
final class MixinCoprocessorNestHost { private final Map<String,Object> nestHosts = new HashMap<>(); }
final class MixinCoprocessorSyntheticInner { private final Set<String> syntheticInnerClasses = new HashSet<>(); }
final class MixinCoprocessorPassthrough { private final Set<String> loadable = new HashSet<>(); }
