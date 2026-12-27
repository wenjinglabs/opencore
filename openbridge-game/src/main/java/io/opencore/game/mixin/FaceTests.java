package io.opencore.game.mixin;

import io.opencore.game.StaticShapes;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Coerce;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(targets = "net.minecraft.class_259", remap = false, priority = 900)
abstract class FaceTests {
    @Inject(method = "method_1074", at = @At("HEAD"), cancellable = true)
    private static void openCoreFaceLookup(@Coerce Object a, @Coerce Object b,
            @Coerce Object rule, CallbackInfoReturnable<Boolean> ci) {
        int result = StaticShapes.lookup(a, b, rule);
        if (result >= 0) ci.setReturnValue(result != 0);
    }

    @Inject(method = "method_1074", at = @At("RETURN"))
    private static void openCoreFaceRemember(@Coerce Object a, @Coerce Object b,
            @Coerce Object rule, CallbackInfoReturnable<Boolean> ci) {
        StaticShapes.remember(a, b, rule, ci.getReturnValueZ());
    }
}
