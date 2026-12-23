package com.mossclient.module;

import com.mossclient.config.ConfigStore;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;

/**
 * Modul Zoom dengan interpolasi halus.
 * Ketika tidak zoom dan nilai sudah kembali ke 1.0, hook Mixin FOV langsung bypass tanpa beban.
 */
public final class ZoomModule implements ClientModule {
    private static ZoomModule instance;

    private final ConfigStore configStore;
    private final KeyMapping zoomKey;
    private boolean enabled = true;
    private boolean zooming = false;
    private float currentMultiplier = 1.0f;
    private float prevMultiplier = 1.0f;

    public ZoomModule(ConfigStore configStore, KeyMapping zoomKey) {
        this.configStore = configStore;
        this.zoomKey = zoomKey;
        instance = this;
    }

    public static ZoomModule get() {
        return instance;
    }

    @Override
    public String id() {
        return "zoom";
    }

    @Override
    public String name() {
        return "Zoom";
    }

    @Override
    public boolean isEnabled() {
        return enabled;
    }

    @Override
    public void setEnabled(boolean enabled) {
        this.enabled = enabled;
        if (!enabled) {
            zooming = false;
            currentMultiplier = 1.0f;
            prevMultiplier = 1.0f;
        }
    }

    @Override
    public void onClientTick(Minecraft client) {
        /*? if >=26.1 {*/
        zooming = client.gui.screen() == null && zoomKey.isDown();
        /*?} else {*/
        /*zooming = client.screen == null && zoomKey.isDown();*/
        /*?}*/
        prevMultiplier = currentMultiplier;

        float target = zooming ? configStore.get().zoomFactor : 1.0f;
        float speed = configStore.get().zoomSmoothness;
        currentMultiplier += (target - currentMultiplier) * speed;

        if (!zooming && Math.abs(currentMultiplier - 1.0f) < 0.002f) {
            currentMultiplier = 1.0f;
            prevMultiplier = 1.0f;
        }
    }

    public boolean isAdjustingFov() {
        return enabled && (zooming || currentMultiplier != 1.0f || prevMultiplier != 1.0f);
    }

    public float interpolatedMultiplier(float partialTick) {
        return prevMultiplier + (currentMultiplier - prevMultiplier) * partialTick;
    }
}
