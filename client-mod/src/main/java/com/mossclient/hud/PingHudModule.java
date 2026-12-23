package com.mossclient.hud;

import com.mossclient.config.ConfigStore;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.PlayerInfo;

public final class PingHudModule extends HudModule {
    private int lastPing = -1;
    private String cachedLabel = "0 ms";

    public PingHudModule(ConfigStore configStore) {
        super(configStore, true);
    }

    @Override
    public String id() {
        return "ping";
    }

    @Override
    public String name() {
        return "Ping";
    }

    @Override
    public int defaultX() {
        return 6;
    }

    @Override
    public int defaultY() {
        return 22;
    }

    private String label(Minecraft client) {
        int ping = 0;
        if (client.player != null && client.getConnection() != null) {
            PlayerInfo info = client.getConnection().getPlayerInfo(client.player.getUUID());
            if (info != null) {
                ping = info.getLatency();
            }
        }
        if (ping != lastPing) {
            lastPing = ping;
            cachedLabel = ping + " ms";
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
