package io.opencore.game.mixin;

import io.opencore.game.StaticShapes;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(targets = "net.minecraft.class_4970$class_4971", remap = false)
abstract class StaticState {
    // Dynamic states skip NEW. Stop immediately after the static shape cache is assigned.
    @Inject(method = "method_26200()V", at = @At(value = "NEW",
            target = "net/minecraft/class_4970$class_4971$class_3752"))
    private void openCoreStaticBegin(CallbackInfo ci) {
        StaticShapes.enter();
    }

    @Inject(method = "method_26200()V", at = @At(value = "FIELD",
            target = "Lnet/minecraft/class_4970$class_4971;field_23166:Lnet/minecraft/class_4970$class_4971$class_3752;",
            opcode = 181, shift = At.Shift.AFTER))
    private void openCoreStaticEnd(CallbackInfo ci) {
        StaticShapes.leave();
    }
}
