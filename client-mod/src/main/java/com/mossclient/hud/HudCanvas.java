package com.mossclient.hud;

import net.minecraft.client.gui.Font;
/*? if >=26.1 {*/
import net.minecraft.client.gui.GuiGraphicsExtractor;
/*?} else {*/
/*import net.minecraft.client.gui.GuiGraphics;*/
/*?}*/
import net.minecraft.world.item.ItemStack;

/**
 * Adapter tipis satu file antara `GuiGraphics` (1.21.11 Mojmap) dan
 * `GuiGraphicsExtractor` (26.x unobfuscated).
 * Seluruh modul HUD menggambar lewat pipeline native agar ikut ter-batch ImmediatelyFast.
 */
public final class HudCanvas {
    /*? if >=26.1 {*/
    private final GuiGraphicsExtractor delegate;

    public HudCanvas(GuiGraphicsExtractor delegate) {
        this.delegate = delegate;
    }
    /*?} else {*/
    /*private final GuiGraphics delegate;

    public HudCanvas(GuiGraphics delegate) {
        this.delegate = delegate;
    }*/
    /*?}*/

    public void fill(int x1, int y1, int x2, int y2, int argb) {
        delegate.fill(x1, y1, x2, y2, argb);
    }

    public void drawText(Font font, String text, int x, int y, int argb, boolean shadow) {
        /*? if >=26.1 {*/
        delegate.text(font, text, x, y, argb, shadow);
        /*?} else {*/
        /*delegate.drawString(font, text, x, y, argb, shadow);*/
        /*?}*/
    }

    public void renderItem(ItemStack stack, int x, int y) {
        /*? if >=26.1 {*/
        delegate.item(stack, x, y);
        /*?} else {*/
        /*delegate.renderItem(stack, x, y);*/
        /*?}*/
    }
}
