package com.mossclient;

import com.mojang.blaze3d.platform.InputConstants;
import com.mossclient.config.ConfigStore;
import com.mossclient.hud.ArmorStatusHudModule;
import com.mossclient.hud.CoordsHudModule;
import com.mossclient.hud.FpsHudModule;
import com.mossclient.hud.HudRenderer;
import com.mossclient.hud.KeystrokesHudModule;
import com.mossclient.hud.PingHudModule;
import com.mossclient.module.ModuleManager;
import com.mossclient.module.ToggleSprintModule;
import com.mossclient.module.ZoomModule;
import com.mossclient.ui.MossSettingsScreen;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
/*? if >=26.1 {*/
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
/*?} else {*/
/*import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper;
import org.lwjgl.glfw.GLFW;*/
/*?}*/
import net.minecraft.client.KeyMapping;
import net.minecraft.resources.Identifier;

/**
 * Entrypoint Fabric Moss Client Mod (zero-bloat, lazy module dispatch).
 */
public final class MossClientEntry implements ClientModInitializer {
    private static final KeyMapping.Category MOSS_CATEGORY =
            KeyMapping.Category.register(Identifier.fromNamespaceAndPath("mossclient", "controls"));

    @Override
    public void onInitializeClient() {
        ConfigStore configStore = new ConfigStore();
        configStore.load();

        ModuleManager moduleManager = new ModuleManager(configStore);

        /*? if >=26.1 {*/
        KeyMapping menuKey = KeyMappingHelper.registerKeyMapping(new KeyMapping(
                "key.mossclient.settings",
                InputConstants.Type.KEYBOARD,
                InputConstants.KEY_RSHIFT,
                MOSS_CATEGORY
        ));
        KeyMapping zoomKey = KeyMappingHelper.registerKeyMapping(new KeyMapping(
                "key.mossclient.zoom",
                InputConstants.Type.KEYBOARD,
                InputConstants.KEY_C,
                MOSS_CATEGORY
        ));
        /*?} else {*/
        /*KeyMapping menuKey = KeyBindingHelper.registerKeyBinding(new KeyMapping(
                "key.mossclient.settings",
                InputConstants.Type.KEYSYM,
                GLFW.GLFW_KEY_RIGHT_SHIFT,
                MOSS_CATEGORY
        ));
        KeyMapping zoomKey = KeyBindingHelper.registerKeyBinding(new KeyMapping(
                "key.mossclient.zoom",
                InputConstants.Type.KEYSYM,
                GLFW.GLFW_KEY_C,
                MOSS_CATEGORY
        ));*/
        /*?}*/

        moduleManager.register(new FpsHudModule(configStore));
        moduleManager.register(new PingHudModule(configStore));
        moduleManager.register(new CoordsHudModule(configStore));
        moduleManager.register(new KeystrokesHudModule(configStore));
        moduleManager.register(new ArmorStatusHudModule(configStore));
        moduleManager.register(new ToggleSprintModule());
        moduleManager.register(new ZoomModule(configStore, zoomKey));

        HudRenderer.register(moduleManager);

        ClientTickEvents.END_CLIENT_TICK.register(client -> {
            while (menuKey.consumeClick()) {
                /*? if >=26.1 {*/
                if (client.gui.screen() == null) {
                    client.gui.setScreen(new MossSettingsScreen(moduleManager, configStore));
                }
                /*?} else {*/
                /*if (client.screen == null) {
                    client.setScreen(new MossSettingsScreen(moduleManager, configStore));
                }*/
                /*?}*/
            }
            moduleManager.tickActive(client);
        });
    }
}
