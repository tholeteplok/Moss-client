package com.mossclient.config;

import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Skema konfigurasi JSON untuk Moss Client Mod.
 * Disimpan per versi di `versions/<ver>/config/mossclient.json`.
 */
public final class ModConfig {
    public static final int CURRENT_SCHEMA_VERSION = 1;

    public int schemaVersion = CURRENT_SCHEMA_VERSION;
    public float zoomFactor = 0.25f;
    public float zoomSmoothness = 0.22f;
    public Map<String, Boolean> enabledModules = new LinkedHashMap<>();
    public Map<String, HudPosition> hudPositions = new LinkedHashMap<>();

    public static ModConfig defaults() {
        ModConfig cfg = new ModConfig();
        cfg.enabledModules.put("fps", true);
        cfg.enabledModules.put("ping", true);
        cfg.enabledModules.put("coords", true);
        cfg.enabledModules.put("keystrokes", false);
        cfg.enabledModules.put("armor_status", false);
        cfg.enabledModules.put("toggle_sprint", true);
        cfg.enabledModules.put("zoom", true);

        cfg.hudPositions.put("fps", new HudPosition(6, 6));
        cfg.hudPositions.put("ping", new HudPosition(6, 22));
        cfg.hudPositions.put("coords", new HudPosition(6, 38));
        cfg.hudPositions.put("keystrokes", new HudPosition(6, 70));
        cfg.hudPositions.put("armor_status", new HudPosition(6, 150));
        return cfg;
    }

    public boolean isModuleEnabled(String id, boolean fallback) {
        return enabledModules.getOrDefault(id, fallback);
    }

    public HudPosition getHudPosition(String id, int defaultX, int defaultY) {
        return hudPositions.computeIfAbsent(id, k -> new HudPosition(defaultX, defaultY));
    }

    public static final class HudPosition {
        public int x;
        public int y;

        public HudPosition() {
        }

        public HudPosition(int x, int y) {
            this.x = x;
            this.y = y;
        }
    }
}
