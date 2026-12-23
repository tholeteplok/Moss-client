package com.mossclient.module;

import com.mossclient.config.ConfigStore;
import com.mossclient.hud.HudModule;
import net.minecraft.client.Minecraft;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * Manajer modul lazy: menjaga daftar pre-filtered (`activeModules` & `activeHudModules`)
 * agar loop tick dan render HUD tidak melakukan filtering atau alokasi per frame.
 */
public final class ModuleManager {
    private final ConfigStore configStore;
    private final List<ClientModule> allModules = new ArrayList<>();
    private final List<ClientModule> activeTickModules = new ArrayList<>();
    private final List<HudModule> allHudModules = new ArrayList<>();
    private final List<HudModule> activeHudModules = new ArrayList<>();

    public ModuleManager(ConfigStore configStore) {
        this.configStore = configStore;
    }

    public void register(ClientModule module) {
        boolean enabled = configStore.get().isModuleEnabled(module.id(), module.isEnabled());
        module.setEnabled(enabled);
        allModules.add(module);
        if (module instanceof HudModule hud) {
            allHudModules.add(hud);
        }
        if (enabled) {
            module.onEnable();
        }
        rebuildActiveLists();
    }

    public void toggle(ClientModule module) {
        boolean next = !module.isEnabled();
        module.setEnabled(next);
        if (next) {
            module.onEnable();
        } else {
            module.onDisable();
        }
        configStore.get().enabledModules.put(module.id(), next);
        configStore.save();
        rebuildActiveLists();
    }

    public void tickActive(Minecraft client) {
        for (int i = 0; i < activeTickModules.size(); i++) {
            activeTickModules.get(i).onClientTick(client);
        }
    }

    public List<ClientModule> allModules() {
        return Collections.unmodifiableList(allModules);
    }

    public List<HudModule> allHudModules() {
        return Collections.unmodifiableList(allHudModules);
    }

    public List<HudModule> activeHudModules() {
        return activeHudModules;
    }

    private void rebuildActiveLists() {
        activeTickModules.clear();
        activeHudModules.clear();
        for (ClientModule module : allModules) {
            if (!module.isEnabled()) {
                continue;
            }
            activeTickModules.add(module);
            if (module instanceof HudModule hud) {
                activeHudModules.add(hud);
            }
        }
    }
}
