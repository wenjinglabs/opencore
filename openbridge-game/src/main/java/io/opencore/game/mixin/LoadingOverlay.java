package io.opencore.game.mixin;

import io.opencore.game.StartupResources;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(targets = "net.minecraft.class_425", remap = false)
abstract class LoadingOverlay {
    @Inject(method = "method_25394(Lnet/minecraft/class_332;IIF)V", at = @At(value = "INVOKE",
            target = "Lnet/minecraft/class_310;method_18502(Lnet/minecraft/class_4071;)V", shift = At.Shift.AFTER))
    private void openCoreLoadingOverlay(CallbackInfo ci) {
        StartupResources.ready();
    }
}
