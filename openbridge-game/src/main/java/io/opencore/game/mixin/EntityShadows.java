package io.opencore.game.mixin;

import io.opencore.game.GameLoop;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.Constant;
import org.spongepowered.asm.mixin.injection.ModifyConstant;

@Mixin(targets = "net.minecraft.class_898", remap = false, priority = 900)
abstract class EntityShadows {
    // Adjust only the squared fade radius of blob shadows. Entity visibility is unchanged.
    @ModifyConstant(method = "method_68834", constant = @Constant(doubleValue = 256.0))
    private double openCoreShadowRadius(double original) {
        return GameLoop.shadow(original);
    }
}
