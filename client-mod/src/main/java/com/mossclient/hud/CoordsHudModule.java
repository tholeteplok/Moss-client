package com.mossclient.hud;

import com.mossclient.config.ConfigStore;
import net.minecraft.client.Minecraft;

public final class CoordsHudModule extends HudModule {
    private int lastX = Integer.MIN_VALUE;
    private int lastY = Integer.MIN_VALUE;
    private int lastZ = Integer.MIN_VALUE;
    private String cachedLabel = "0 0 0";

    public CoordsHudModule(ConfigStore configStore) {
        super(configStore, true);
    }

    @Override
    public String id() {
        return "coords";
    }

    @Override
    public String name() {
        return "Coordinates";
    }

    @Override
    public int defaultX() {
        return 6;
    }

    @Override
    public int defaultY() {
        return 38;
    }

    private String label(Minecraft client) {
        if (client.player == null) {
            return cachedLabel;
        }
        int bx = client.player.getBlockX();
        int by = client.player.getBlockY();
        int bz = client.player.getBlockZ();
        if (bx != lastX || by != lastY || bz != lastZ) {
            lastX = bx;
            lastY = by;
            lastZ = bz;
            cachedLabel = "XYZ: " + bx + " / " + by + " / " + bz;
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
