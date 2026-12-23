package com.mossclient.module;

import net.minecraft.client.Minecraft;

/**
 * Modul ToggleSprint ringan: hanya berjalan saat enabled & pemain bergerak maju.
 */
public final class ToggleSprintModule implements ClientModule {
    private boolean enabled = true;

    @Override
    public String id() {
        return "toggle_sprint";
    }

    @Override
    public String name() {
        return "Toggle Sprint";
    }

    @Override
    public boolean isEnabled() {
        return enabled;
    }

    @Override
    public void setEnabled(boolean enabled) {
        this.enabled = enabled;
    }

    @Override
    public void onClientTick(Minecraft client) {
        /*? if >=26.1 {*/
        if (client.player == null || client.gui.screen() != null) {
            return;
        }
        /*?} else {*/
        /*if (client.player == null || client.screen != null) {
            return;
        }*/
        /*?}*/
        if (client.options.keyUp.isDown() && !client.player.isShiftKeyDown() && !client.player.isUsingItem()) {
            client.player.setSprinting(true);
        }
    }
}
