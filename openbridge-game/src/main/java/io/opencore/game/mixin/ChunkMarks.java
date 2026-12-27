package io.opencore.game.mixin;

import io.opencore.game.Rebuilds;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(targets = "net.minecraft.class_846$class_851", remap = false, priority = 900)
abstract class ChunkMarks {
    @Shadow private boolean field_4464; // dirty
    @Shadow private boolean field_4463; // important

    @Inject(method = "method_3654(Z)V", at = @At("HEAD"), cancellable = true)
    private void openCoreMergeMark(boolean important, CallbackInfo ci) {
        if (Rebuilds.merge(field_4464, field_4463, important)) ci.cancel();
    }
}
