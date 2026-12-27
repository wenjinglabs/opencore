package io.opencore.game.mixin;

import io.opencore.game.StartupResources;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(targets = "net.minecraft.class_3298", remap = false)
abstract class ResourceReads {
    @Inject(method = "method_14482()Ljava/io/InputStream;", at = @At("HEAD"))
    private void openCoreResourceReads(CallbackInfoReturnable<?> ci) {
        StartupResources.pack(this);
    }
}
