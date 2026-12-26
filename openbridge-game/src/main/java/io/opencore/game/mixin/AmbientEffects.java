package io.opencore.game.mixin;

import io.opencore.game.GameLoop;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Constant;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import org.spongepowered.asm.mixin.injection.ModifyConstant;

@Mixin(targets = "net.minecraft.class_638", remap = false, priority = 900)
abstract class AmbientEffects {
    // ClientWorld#doRandomBlockDisplayTicks. This loop samples ambient effects only.
    @ModifyConstant(method = "method_2941", constant = @Constant(intValue = 667))
    private int openCoreAmbientSamples(int original) {
        return GameLoop.ambient(original);
    }

    @Inject(method = "method_2941", at = @At("RETURN"))
    private void openCoreFinishAmbient(CallbackInfo ci) {
        GameLoop.finishAmbientTick();
    }
}
