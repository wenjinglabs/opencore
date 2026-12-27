package io.opencore.game.mixin;

import com.google.gson.Gson;
import io.opencore.game.StartupCache;
import java.io.Reader;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(targets = "net.minecraft.class_3518", remap = false, priority = 900)
abstract class ModelReads {
    // Both the stock JSON model and Fabric's extensible model adapter call this
    // typed reader. Do not intercept other JSON, including pack or user settings.
    @Inject(method = "method_15276", at = @At("HEAD"), cancellable = true)
    private static void openCoreModel(Gson gson, Reader reader, Class<?> type,
            CallbackInfoReturnable<Object> ci) {
        if (!StartupCache.isModel(type)) return;
        Object model = StartupCache.model(reader, gson, type);
        if (model != null) ci.setReturnValue(model);
    }

    @Inject(method = "method_15276", at = @At("RETURN"))
    private static void openCoreRememberModel(Gson gson, Reader reader, Class<?> type,
            CallbackInfoReturnable<Object> ci) {
        if (StartupCache.isModel(type)) StartupCache.modelRead(ci.getReturnValue());
    }
}
