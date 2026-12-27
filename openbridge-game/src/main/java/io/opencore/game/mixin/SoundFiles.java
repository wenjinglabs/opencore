package io.opencore.game.mixin;

import io.opencore.game.StartupResources;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(targets = "net.minecraft.class_1111", remap = false)
abstract class SoundFiles {
    @Inject(method = "method_4766()Lnet/minecraft/class_2960;", at = @At("RETURN"))
    private void openCoreSoundFiles(CallbackInfoReturnable<?> ci) {
        StartupResources.sound(ci.getReturnValue(), true);
    }
}
