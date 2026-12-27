package io.opencore.game.mixin;

import io.opencore.game.StartupCache;
import java.nio.ByteBuffer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Coerce;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(targets = "net.minecraft.class_1011", remap = false, priority = 900)
abstract class TextureReads {
    @Inject(method = "method_4303", at = @At("HEAD"), cancellable = true)
    private static void openCoreTexture(@Coerce Object format, ByteBuffer bytes,
            CallbackInfoReturnable<Object> ci) {
        Object image = StartupCache.image(format, bytes);
        if (image != null) ci.setReturnValue(image);
    }

    @Inject(method = "method_4303", at = @At("RETURN"))
    private static void openCoreRememberTexture(@Coerce Object format, ByteBuffer bytes,
            CallbackInfoReturnable<Object> ci) {
        StartupCache.imageRead(ci.getReturnValue());
    }
}
