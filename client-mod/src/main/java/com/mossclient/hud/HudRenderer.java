package com.mossclient.hud;

import com.mossclient.module.ModuleManager;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.fabricmc.fabric.api.client.rendering.v1.hud.VanillaHudElements;
import net.minecraft.client.Minecraft;
import net.minecraft.resources.Identifier;

import java.util.List;

/**
 * Satu callback HUD terpusat via `HudElementRegistry`.
 * Tidak melakukan iterasi atau alokasi bila seluruh modul HUD nonaktif.
 */
public final class HudRenderer {
    private static final Identifier LAYER_ID = Identifier.fromNamespaceAndPath("mossclient", "hud");

    private HudRenderer() {
    }

    public static void register(ModuleManager moduleManager) {
        HudElementRegistry.attachElementAfter(
                VanillaHudElements.CHAT,
                LAYER_ID,
                (graphics, deltaTracker) -> {
                    List<HudModule> active = moduleManager.activeHudModules();
                    if (active.isEmpty()) {
                        return;
                    }
                    Minecraft client = Minecraft.getInstance();
                    /*? if >=26.1 {*/
                    if (client.player == null || client.gui.hud.isHidden()) {
                        return;
                    }
                    /*?} else {*/
                    /*if (client.player == null || client.options.hideGui) {
                        return;
                    }*/
                    /*?}*/
                    float partial = deltaTracker.getGameTimeDeltaPartialTick(false);
                    HudCanvas canvas = new HudCanvas(graphics);
                    for (int i = 0; i < active.size(); i++) {
                        active.get(i).render(canvas, client, partial);
                    }
                }
        );
    }
}
