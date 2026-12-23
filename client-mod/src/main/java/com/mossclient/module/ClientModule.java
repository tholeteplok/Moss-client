package com.mossclient.module;

import net.minecraft.client.Minecraft;

/**
 * Kontrak dasar setiap modul Moss Client.
 * Modul yang nonaktif tidak dipanggil per tick maupun per frame (lazy execution).
 */
public interface ClientModule {
    String id();

    String name();

    boolean isEnabled();

    void setEnabled(boolean enabled);

    default void onEnable() {
    }

    default void onDisable() {
    }

    default void onClientTick(Minecraft client) {
    }
}
