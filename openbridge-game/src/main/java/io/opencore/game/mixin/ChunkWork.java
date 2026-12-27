package io.opencore.game.mixin;

import io.opencore.game.GameLoop;
import java.util.ArrayList;
import java.util.List;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Constant;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyConstant;
import org.spongepowered.asm.mixin.injection.Redirect;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(targets = "net.minecraft.class_761", remap = false, priority = 900)
abstract class ChunkWork {
    @Inject(method = "method_3269", at = @At("HEAD"))
    private void openCoreStartScan(CallbackInfo ci) {
        GameLoop.beginScan();
    }

    @Inject(method = "method_3269", at = @At("RETURN"))
    private void openCoreFinishScan(CallbackInfo ci) { GameLoop.endScan(); }

    // updateChunks adds deferred rebuilds here. Synchronous rebuilds, uploads
    // and dirty-bit clearing are performed separately by the game.
    @Redirect(method = "method_3269", at = @At(value = "INVOKE",
            target = "Ljava/util/List;add(Ljava/lang/Object;)Z", ordinal = 0))
    private boolean openCoreQueue(List<Object> candidates, Object section) {
        return GameLoop.queue(candidates, section);
    }

    // Rotate through distant transparency sorts more slowly during pressure.
    // Preserve the near-camera pass, the rotating cursor and the minimum batch.
    @ModifyConstant(method = "method_62198", constant = @Constant(intValue = 8))
    private int openCoreDistantSorts(int original) {
        return GameLoop.sortDivisor(original);
    }

    // Ordinal 0 is a draw list owned by the render pass. Only ordinal 1 is scratch.
    @Redirect(method = "method_72157", at = @At(value = "NEW",
            target = "java/util/ArrayList", ordinal = 1))
    private ArrayList<Object> openCoreUniforms() {
        return GameLoop.staging();
    }
}
