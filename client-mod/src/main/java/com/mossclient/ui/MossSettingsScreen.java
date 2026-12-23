package com.mossclient.ui;

import com.mossclient.config.ConfigStore;
import com.mossclient.hud.HudCanvas;
import com.mossclient.hud.HudModule;
import com.mossclient.module.ClientModule;
import com.mossclient.module.ModuleManager;
import net.minecraft.client.gui.components.Button;
/*? if >=26.1 {*/
import net.minecraft.client.gui.GuiGraphicsExtractor;
/*?} else {*/
/*import net.minecraft.client.gui.GuiGraphics;*/
/*?}*/
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/**
 * Layar pengaturan ringan berbasis widget native Minecraft (tanpa CEF/offscreen framebuffer).
 * Mendukung toggle modul dan drag-to-reposition langsung untuk elemen HUD.
 */
public final class MossSettingsScreen extends Screen {
    private final ModuleManager moduleManager;
    private final ConfigStore configStore;
    private HudModule draggingHud = null;
    private int dragOffsetX = 0;
    private int dragOffsetY = 0;

    public MossSettingsScreen(ModuleManager moduleManager, ConfigStore configStore) {
        super(Component.literal("Moss Client Settings"));
        this.moduleManager = moduleManager;
        this.configStore = configStore;
    }

    @Override
    protected void init() {
        int centerX = this.width / 2;
        int startY = Math.max(42, this.height / 2 - (moduleManager.allModules().size() * 12));
        int y = startY;

        for (ClientModule module : moduleManager.allModules()) {
            addRenderableWidget(
                    Button.builder(moduleLabel(module), btn -> {
                                moduleManager.toggle(module);
                                btn.setMessage(moduleLabel(module));
                            })
                            .bounds(centerX - 105, y, 210, 20)
                            .build()
            );
            y += 24;
        }

        addRenderableWidget(
                Button.builder(Component.literal("Done"), btn -> onClose())
                        .bounds(centerX - 50, y + 10, 100, 20)
                        .build()
        );
    }

    private static Component moduleLabel(ClientModule module) {
        return Component.literal(module.name() + ": " + (module.isEnabled() ? "ON" : "OFF"));
    }

    /*? if >=26.1 {*/
    @Override
    public void extractRenderState(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float partialTick) {
        super.extractRenderState(graphics, mouseX, mouseY, partialTick);
        renderOverlay(new HudCanvas(graphics));
    }
    /*?} else {*/
    /*@Override
    public void render(GuiGraphics graphics, int mouseX, int mouseY, float partialTick) {
        super.render(graphics, mouseX, mouseY, partialTick);
        renderOverlay(new HudCanvas(graphics));
    }*/
    /*?}*/

    private void renderOverlay(HudCanvas canvas) {
        canvas.drawText(this.font, "Moss Client — Drag kotak HUD untuk memindah posisi", this.width / 2 - 125, 16, 0xFF2ED54C, true);
        if (this.minecraft == null) {
            return;
        }
        for (HudModule hud : moduleManager.activeHudModules()) {
            int x = hud.position().x;
            int y = hud.position().y;
            int w = hud.width(this.minecraft);
            int h = hud.height(this.minecraft);
            canvas.fill(x - 1, y - 1, x + w + 1, y, HudModule.COLOR_ACCENT);
            canvas.fill(x - 1, y + h, x + w + 1, y + h + 1, HudModule.COLOR_ACCENT);
            canvas.fill(x - 1, y, x, y + h, HudModule.COLOR_ACCENT);
            canvas.fill(x + w, y, x + w + 1, y + h, HudModule.COLOR_ACCENT);
        }
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
        if (event.button() == 0 && this.minecraft != null) {
            double mx = event.x();
            double my = event.y();
            for (HudModule hud : moduleManager.activeHudModules()) {
                int x = hud.position().x;
                int y = hud.position().y;
                int w = hud.width(this.minecraft);
                int h = hud.height(this.minecraft);
                if (mx >= x && mx <= x + w && my >= y && my <= y + h) {
                    draggingHud = hud;
                    dragOffsetX = (int) mx - x;
                    dragOffsetY = (int) my - y;
                    return true;
                }
            }
        }
        return super.mouseClicked(event, doubleClick);
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
        if (draggingHud != null) {
            draggingHud.setPosition((int) event.x() - dragOffsetX, (int) event.y() - dragOffsetY);
            return true;
        }
        return super.mouseDragged(event, dx, dy);
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent event) {
        if (draggingHud != null) {
            draggingHud = null;
            configStore.save();
            return true;
        }
        return super.mouseReleased(event);
    }

    @Override
    public void onClose() {
        configStore.save();
        if (this.minecraft != null) {
            /*? if >=26.1 {*/
            this.minecraft.gui.setScreen(null);
            /*?} else {*/
            /*this.minecraft.setScreen(null);*/
            /*?}*/
        }
    }
}
