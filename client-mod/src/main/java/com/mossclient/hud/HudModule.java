package com.mossclient.hud;

import com.mossclient.config.ConfigStore;
import com.mossclient.config.ModConfig;
import com.mossclient.module.ClientModule;
import net.minecraft.client.Minecraft;

/**
 * Base class modul HUD minimalis dengan posisi tersimpan di ConfigStore.
 */
public abstract class HudModule implements ClientModule {
    public static final int COLOR_BG = 0x90181B19;
    public static final int COLOR_BG_ACTIVE = 0xC02ED54C;
    public static final int COLOR_TEXT = 0xFFFFFFFF;
    public static final int COLOR_ACCENT = 0xFF2ED54C;
    public static final int COLOR_TEXT_DARK = 0xFF08140B;

    private final ConfigStore configStore;
    private boolean enabled;

    protected HudModule(ConfigStore configStore, boolean defaultEnabled) {
        this.configStore = configStore;
        this.enabled = defaultEnabled;
    }

    @Override
    public boolean isEnabled() {
        return enabled;
    }

    @Override
    public void setEnabled(boolean enabled) {
        this.enabled = enabled;
    }

    public ModConfig.HudPosition position() {
        return configStore.get().getHudPosition(id(), defaultX(), defaultY());
    }

    public void setPosition(int x, int y) {
        ModConfig.HudPosition pos = position();
        pos.x = Math.max(0, x);
        pos.y = Math.max(0, y);
    }

    public abstract int defaultX();

    public abstract int defaultY();

    public abstract int width(Minecraft client);

    public abstract int height(Minecraft client);

    public abstract void render(HudCanvas canvas, Minecraft client, float partialTick);

    protected static void drawPill(HudCanvas canvas, int x, int y, int w, int h, int bg) {
        canvas.fill(x, y, x + w, y + h, bg);
    }
}
