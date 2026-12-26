package io.opencore.game.mixin;

import io.opencore.game.GameLoop;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(targets = "net.minecraft.class_310", remap = false)
abstract class ClientFrames {
    @Inject(method = "method_1523(Z)V", at = @At("HEAD"))
    private void openCoreFrame(boolean tick, CallbackInfo ci) {
        GameLoop.frame(this);
    }
}
