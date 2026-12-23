package com.mossclient.hud;

import com.mossclient.config.ConfigStore;
import net.minecraft.client.Minecraft;

public final class FpsHudModule extends HudModule {
    private int lastFps = -1;
    private String cachedLabel = "0 FPS";

    public FpsHudModule(ConfigStore configStore) {
        super(configStore, true);
    }

    @Override
    public String id() {
        return "fps";
    }

    @Override
    public String name() {
        return "FPS Counter";
    }

    @Override
    public int defaultX() {
        return 6;
    }

    @Override
    public int defaultY() {
        return 6;
    }

    private String label(Minecraft client) {
        int fps = client.getFps();
        if (fps != lastFps) {
            lastFps = fps;
            cachedLabel = fps + " FPS";
        }
        return cachedLabel;
    }

    @Override
    public int width(Minecraft client) {
        return client.font.width(label(client)) + 8;
    }

    @Override
    public int height(Minecraft client) {
        return 13;
    }

    @Override
    public void render(HudCanvas canvas, Minecraft client, float partialTick) {
        String text = label(client);
        int x = position().x;
        int y = position().y;
        int w = client.font.width(text) + 8;
        drawPill(canvas, x, y, w, 13, COLOR_BG);
        canvas.drawText(client.font, text, x + 4, y + 3, COLOR_TEXT, true);
    }
}
