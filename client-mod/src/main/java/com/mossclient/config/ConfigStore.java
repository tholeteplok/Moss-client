package com.mossclient.config;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import net.fabricmc.loader.api.FabricLoader;

import java.io.IOException;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;

/**
 * Penyimpanan JSON atomic untuk ModConfig dengan migrasi schema aman lintas versi.
 */
public final class ConfigStore {
    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();
    private final Path configPath;
    private ModConfig config;

    public ConfigStore() {
        this.configPath = FabricLoader.getInstance().getConfigDir().resolve("mossclient.json");
        this.config = ModConfig.defaults();
    }

    public ModConfig get() {
        return config;
    }

    public void load() {
        if (!Files.isRegularFile(configPath)) {
            this.config = ModConfig.defaults();
            save();
            return;
        }

        try (Reader reader = Files.newBufferedReader(configPath, StandardCharsets.UTF_8)) {
            ModConfig parsed = GSON.fromJson(reader, ModConfig.class);
            this.config = migrate(parsed != null ? parsed : ModConfig.defaults());
        } catch (Exception ignored) {
            this.config = ModConfig.defaults();
        }
    }

    public void save() {
        try {
            Files.createDirectories(configPath.getParent());
            Path tmp = configPath.resolveSibling("mossclient.json.tmp");
            Files.writeString(tmp, GSON.toJson(config), StandardCharsets.UTF_8);
            Files.move(tmp, configPath, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
        } catch (IOException ignored) {
            // Fallback non-atomic bila filesystem tidak mendukung ATOMIC_MOVE
            try {
                Files.writeString(configPath, GSON.toJson(config), StandardCharsets.UTF_8);
            } catch (IOException alsoIgnored) {
                // Diam agar tidak mengganggu gameplay
            }
        }
    }

    private static ModConfig migrate(ModConfig loaded) {
        ModConfig defaults = ModConfig.defaults();
        if (loaded.enabledModules == null) {
            loaded.enabledModules = defaults.enabledModules;
        } else {
            defaults.enabledModules.forEach(loaded.enabledModules::putIfAbsent);
        }
        if (loaded.hudPositions == null) {
            loaded.hudPositions = defaults.hudPositions;
        } else {
            defaults.hudPositions.forEach(loaded.hudPositions::putIfAbsent);
        }
        if (loaded.zoomFactor < 0.05f || loaded.zoomFactor > 0.8f) {
            loaded.zoomFactor = defaults.zoomFactor;
        }
        if (loaded.zoomSmoothness < 0.05f || loaded.zoomSmoothness > 1.0f) {
            loaded.zoomSmoothness = defaults.zoomSmoothness;
        }
        loaded.schemaVersion = ModConfig.CURRENT_SCHEMA_VERSION;
        return loaded;
    }
}
