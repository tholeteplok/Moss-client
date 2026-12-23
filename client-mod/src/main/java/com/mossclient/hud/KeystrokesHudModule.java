package com.mossclient.hud;

import com.mossclient.config.ConfigStore;
import net.minecraft.client.Minecraft;

public final class KeystrokesHudModule extends HudModule {
    private static final int KEY_SIZE = 20;
    private static final int GAP = 2;

    public KeystrokesHudModule(ConfigStore configStore) {
        super(configStore, false);
    }

    @Override
    public String id() {
        return "keystrokes";
    }

    @Override
    public String name() {
        return "Keystrokes";
    }

    @Override
    public int defaultX() {
        return 6;
    }

    @Override
    public int defaultY() {
        return 66;
    }

    @Override
    public int width(Minecraft client) {
        return KEY_SIZE * 3 + GAP * 2;
    }

    @Override
    public int height(Minecraft client) {
        return KEY_SIZE * 2 + GAP * 2 + 16;
    }

    @Override
    public void render(HudCanvas canvas, Minecraft client, float partialTick) {
        int x = position().x;
        int y = position().y;
        var opts = client.options;

        drawKey(canvas, client, "W", x + KEY_SIZE + GAP, y, KEY_SIZE, KEY_SIZE, opts.keyUp.isDown());
        int row2 = y + KEY_SIZE + GAP;
        drawKey(canvas, client, "A", x, row2, KEY_SIZE, KEY_SIZE, opts.keyLeft.isDown());
        drawKey(canvas, client, "S", x + KEY_SIZE + GAP, row2, KEY_SIZE, KEY_SIZE, opts.keyDown.isDown());
        drawKey(canvas, client, "D", x + (KEY_SIZE + GAP) * 2, row2, KEY_SIZE, KEY_SIZE, opts.keyRight.isDown());

        int row3 = row2 + KEY_SIZE + GAP;
        int halfW = (KEY_SIZE * 3 + GAP) / 2;
        drawKey(canvas, client, "LMB", x, row3, halfW, 16, opts.keyAttack.isDown());
        drawKey(canvas, client, "RMB", x + halfW + GAP, row3, halfW, 16, opts.keyUse.isDown());
    }

    private static void drawKey(
            HudCanvas canvas,
            Minecraft client,
            String label,
            int x,
            int y,
            int w,
            int h,
            boolean down
    ) {
        int bg = down ? COLOR_BG_ACTIVE : COLOR_BG;
        int fg = down ? COLOR_TEXT_DARK : COLOR_TEXT;
        drawPill(canvas, x, y, w, h, bg);
        int tx = x + (w - client.font.width(label)) / 2;
        int ty = y + (h - 8) / 2;
        canvas.drawText(client.font, label, tx, ty, fg, !down);
    }
}
