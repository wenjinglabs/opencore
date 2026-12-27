package io.opencore.game.mixin;

import io.opencore.game.StartupResources;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(targets = "net.minecraft.class_1144$class_4009", remap = false)
abstract class SoundEvents {
    @Inject(method = "method_18187(Lnet/minecraft/class_2960;Lnet/minecraft/class_1110;)V", at = @At("HEAD"))
    private void openCoreSoundEvents(@Coerce Object id, @Coerce Object entry, CallbackInfo ci) {
        StartupResources.sound(id, false);
    }
}
