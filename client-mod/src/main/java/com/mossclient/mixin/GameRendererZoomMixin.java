package com.mossclient.mixin;

import com.mossclient.module.ZoomModule;
/*? if >=26.1 {*/
import net.minecraft.client.Camera;
import net.minecraft.client.Minecraft;
/*?} else {*/
/*import net.minecraft.client.Camera;
import net.minecraft.client.renderer.GameRenderer;*/
/*?}*/
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Mixin minimal untuk efek Zoom halus.
 * - 1.21.11: hook `GameRenderer.getFov(Camera, float, boolean)`
 * - 26.3:    hook `Camera.getFov()` (hasil refactor pipeline kamera 26.x)
 * Return instan dalam 1 branch boolean ketika Zoom tidak aktif.
 */
/*? if >=26.1 {*/
@Mixin(Camera.class)
public abstract class GameRendererZoomMixin {
    @Inject(method = "getFov", at = @At("RETURN"), cancellable = true)
    private void mossclient$applyZoom(CallbackInfoReturnable<Float> cir) {
        ZoomModule zoom = ZoomModule.get();
        if (zoom == null || !zoom.isAdjustingFov()) {
            return;
        }
        float partial = Minecraft.getInstance().getDeltaTracker().getGameTimeDeltaPartialTick(false);
        cir.setReturnValue(cir.getReturnValue() * zoom.interpolatedMultiplier(partial));
    }
}
/*?} else {*/
/*@Mixin(GameRenderer.class)
public abstract class GameRendererZoomMixin {
    @Inject(method = "getFov", at = @At("RETURN"), cancellable = true)
    private void mossclient$applyZoom(
            Camera camera,
            float partialTick,
            boolean useFovSetting,
            CallbackInfoReturnable<Float> cir
    ) {
        ZoomModule zoom = ZoomModule.get();
        if (zoom == null || !zoom.isAdjustingFov()) {
            return;
        }
        cir.setReturnValue(cir.getReturnValue() * zoom.interpolatedMultiplier(partialTick));
    }
}*/
/*?}*/
