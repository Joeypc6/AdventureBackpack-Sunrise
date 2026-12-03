//! ModWorldGen, the machete's shearing and PlayerEventHandler.playerCraftsBackpack.
//! - ModWorldGen (Java's defaults): a Bat backpack in dungeon and mineshaft chests, an Iron Golem one in the village
//!   blacksmith's (the weaponsmith's in 26.3); Pigman and bonus-chest backpacks and the villager trades are off by
//!   default (allowPigmanGen, allowBonusGen false; disableVillagerTrade true), so they're not added. The type
//!   `adventurebackpack:backpack_loot` adds one backpack of `skin` with `chance` (data/.../loot_modifiers).
//! - ItemMachete.onBlockStartBreak runs ItemShears' (IShearable blocks drop themselves): the type
//!   `adventurebackpack:machete_shear` swaps a shearable block's drops for the block when broken with a machete.
//! - playerCraftsBackpack: with consumeDragonEgg off (the default) crafting a Dragon backpack gives the egg back,
//!   with the dragon's growl.

use crate::core::*;
use crate::types;
use mod_api::*;
use std::sync::Arc;

/// The backpack's key, and the items sheared blocks give, kept at registration (loot callbacks get no host).
static BACKPACK_KEY: std::sync::OnceLock<ItemKey> = std::sync::OnceLock::new();
static SHEAR_KEYS: std::sync::OnceLock<std::collections::HashMap<&'static str, ItemKey>> = std::sync::OnceLock::new();

const SHEAR_ITEMS: &[&str] = &[
    "minecraft:short_grass", "minecraft:fern", "minecraft:vine", "minecraft:dead_bush",
    "minecraft:jungle_leaves", "minecraft:oak_leaves", "minecraft:spruce_leaves", "minecraft:pale_oak_leaves",
    "minecraft:dark_oak_leaves", "minecraft:acacia_leaves", "minecraft:birch_leaves", "minecraft:azalea_leaves",
    "minecraft:flowering_azalea_leaves", "minecraft:mangrove_leaves", "minecraft:cherry_leaves",
    "minecraft:red_poplar_leaves", "minecraft:orange_poplar_leaves", "minecraft:yellow_poplar_leaves",
];

pub(crate) fn register(r: &mut dyn Registrar) {
    let _ = BACKPACK_KEY.set(r.item_key(BACKPACK));
    let _ = SHEAR_KEYS.set(SHEAR_ITEMS.iter().map(|id| (*id, r.item_key(id))).collect());
    r.register_global_loot_modifier_serializer("backpack_loot", BackpackLootSerializer);
    r.register_global_loot_modifier_serializer("machete_shear", MacheteShearSerializer);
}

struct BackpackLootSerializer;
struct BackpackLoot {
    settings: LootModifierSettings,
    meta: u8,
    chance: f32,
}

impl GlobalLootModifierSerializer for BackpackLootSerializer {
    fn decode(&self, data: &serde_json::Value, _load: &dyn DataLoadContext) -> Result<Arc<dyn GlobalLootModifier>, LootModifierError> {
        let settings = LootModifierSettings::decode(data)?;
        let skin = data.get("skin").and_then(|v| v.as_str()).ok_or_else(|| LootModifierError::new("skin", "expected a backpack type id"))?;
        let ty = types::TYPES.iter().find(|t| t.id == skin).ok_or_else(|| LootModifierError::new("skin", format!("no backpack type {skin}")))?;
        let chance = data.get("chance").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
        Ok(Arc::new(BackpackLoot { settings, meta: ty.meta, chance }))
    }
}

/// `BackpackUtils.createBackpackStack(type)`: a backpack whose wearable data names its type.
pub(crate) fn backpack_loot_stack(meta: u8) -> Option<LootStack> {
    let item = *BACKPACK_KEY.get()?;
    let mut data = Compound::new();
    set(&mut data, TAG_TYPE, Tag::Byte(meta as i8));
    let mut stack = LootStack::new(item, 1);
    stack.components.push((COMP_WEARABLE.to_owned(), Some(Tag::Compound(data))));
    Some(stack)
}

impl GlobalLootModifier for BackpackLoot {
    fn priority(&self) -> Result<i32, LootModifierError> {
        Ok(self.settings.priority)
    }
    fn condition(&self) -> Result<Option<serde_json::Value>, LootModifierError> {
        Ok(self.settings.condition.clone())
    }
    fn apply(&self, context: &mut dyn LootModifierContext, generated: &mut LootList<'_>) -> Result<(), LootModifierError> {
        if context.random().next_float() >= self.chance {
            return Ok(());
        }
        if let Some(stack) = backpack_loot_stack(self.meta) {
            generated.push(stack)?;
        }
        Ok(())
    }
}

struct MacheteShearSerializer;
struct MacheteShear {
    settings: LootModifierSettings,
}

impl GlobalLootModifierSerializer for MacheteShearSerializer {
    fn decode(&self, data: &serde_json::Value, _load: &dyn DataLoadContext) -> Result<Arc<dyn GlobalLootModifier>, LootModifierError> {
        Ok(Arc::new(MacheteShear { settings: LootModifierSettings::decode(data)? }))
    }
}

/// The block a sheared IShearable block gives (1.7.10's BlockLeaves, BlockTallGrass, BlockDoublePlant, BlockVine,
/// BlockDeadBush), from its loot table, and how many.
pub(crate) fn sheared_drop(table: &str) -> Option<(String, u32)> {
    let block = table.strip_prefix("minecraft:blocks/")?;
    match block {
        "short_grass" | "fern" | "vine" | "dead_bush" => Some((format!("minecraft:{block}"), 1)),
        "tall_grass" => Some(("minecraft:short_grass".into(), 2)),
        "large_fern" => Some(("minecraft:fern".into(), 2)),
        b if b.ends_with("_leaves") => Some((format!("minecraft:{b}"), 1)),
        _ => None,
    }
}

impl GlobalLootModifier for MacheteShear {
    fn priority(&self) -> Result<i32, LootModifierError> {
        Ok(self.settings.priority)
    }
    fn condition(&self) -> Result<Option<serde_json::Value>, LootModifierError> {
        Ok(self.settings.condition.clone())
    }
    fn apply(&self, context: &mut dyn LootModifierContext, generated: &mut LootList<'_>) -> Result<(), LootModifierError> {
        let params = context.params();
        if params.tool().is_none_or(|t| t.item_id() != MACHETE) {
            return Ok(());
        }
        let Some((id, count)) = sheared_drop(params.queried_table_id()) else { return Ok(()) };
        let Some(item) = SHEAR_KEYS.get().and_then(|m| m.get(id.as_str()).copied()) else { return Ok(()) };
        generated.clear();
        generated.push(LootStack::new(item, count as i32))?;
        Ok(())
    }
}

/// PlayerEventHandler.playerCraftsBackpack.
pub(crate) fn item_crafted(host: &mut dyn ServerHost, event: &ItemCraftedEvent<'_>) {
    if event.stack.item().id(&*host) != Some(BACKPACK) {
        return;
    }
    let Some(data) = event.stack.get(&WearableData) else { return };
    if types::by_meta(get_byte(&data, TAG_TYPE) as u8).id != "dragon" {
        return;
    }
    let Some(player) = host.player(event.player) else { return };
    if let Some(egg) = Identifier::parse("minecraft:dragon_egg").ok().and_then(|i| host.item_key(&i)).and_then(|k| ItemStack::new(k, 1)) {
        let _ = player.drop_stack(host, egg, false);
    }
    // player.playSound("mob.enderdragon.growl", 1.0, 5.0).
    let _ = player.entity().play_sound(host, "minecraft:entity.ender_dragon.growl", 1.0, 5.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shearable_tables() {
        assert_eq!(sheared_drop("minecraft:blocks/oak_leaves"), Some(("minecraft:oak_leaves".into(), 1)));
        assert_eq!(sheared_drop("minecraft:blocks/tall_grass"), Some(("minecraft:short_grass".into(), 2)));
        assert_eq!(sheared_drop("minecraft:blocks/stone"), None);
    }
}
