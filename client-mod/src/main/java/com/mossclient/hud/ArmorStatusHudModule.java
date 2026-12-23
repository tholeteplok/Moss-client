package com.mossclient.hud;

import com.mossclient.config.ConfigStore;
import net.minecraft.client.Minecraft;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.item.ItemStack;

public final class ArmorStatusHudModule extends HudModule {
    private static final EquipmentSlot[] SLOTS = {
            EquipmentSlot.HEAD,
            EquipmentSlot.CHEST,
            EquipmentSlot.LEGS,
            EquipmentSlot.FEET,
            EquipmentSlot.MAINHAND,
    };

    public ArmorStatusHudModule(ConfigStore configStore) {
        super(configStore, false);
    }

    @Override
    public String id() {
        return "armor_status";
    }

    @Override
    public String name() {
        return "Armor Status";
    }

    @Override
    public int defaultX() {
        return 6;
    }

    @Override
    public int defaultY() {
        return 140;
    }

    @Override
    public int width(Minecraft client) {
        return 56;
    }

    @Override
    public int height(Minecraft client) {
        return SLOTS.length * 18;
    }

    @Override
    public void render(HudCanvas canvas, Minecraft client, float partialTick) {
        if (client.player == null) {
            return;
        }
        int x = position().x;
        int y = position().y;
        int rowY = y;

        for (EquipmentSlot slot : SLOTS) {
            ItemStack stack = client.player.getItemBySlot(slot);
            if (stack.isEmpty()) {
                continue;
            }
            drawPill(canvas, x, rowY, 56, 17, COLOR_BG);
            canvas.renderItem(stack, x + 1, rowY);
            if (stack.isDamageableItem()) {
                int remaining = stack.getMaxDamage() - stack.getDamageValue();
                canvas.drawText(client.font, String.valueOf(remaining), x + 20, rowY + 5, COLOR_TEXT, true);
            }
            rowY += 18;
        }
    }
}
