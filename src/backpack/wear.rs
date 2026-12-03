//! Wearing: `BackpackUtils.equipWearable` / `unequipWearable`, `EquipUnequipBackWearablePacket`, the
//! `IBackWearableItem` callbacks (`onEquipped`, `onEquippedUpdate`, `onUnequipped`), and `PlayerEventHandler`'s
//! death handling (`playerDies`, `playerDeathDrop`, `ItemAdventureBackpack.onPlayerDeath` / `tryPlace`) and syncs.
//! The worn stack itself lives in the core's `adventurebackpack:wearable` attachment (`crate::wearing`).

use crate::core::*;
use crate::wearing::{self, WearableKind};
use mod_api::*;

/// The worn item's kind and, for a backpack, its skin, read from the attachment without decoding the stack (each
/// tick's question).
pub(crate) fn worn_brief(host: &mut dyn ServerHost, player: u128) -> Option<(WearableKind, u8)> {
    let k = wearable_key()?;
    k.get_existing(host, Holder::Player(player), |v| {
        let nbt = v?;
        let id = match nbt.get(&key("id")) {
            Some(Tag::String(s)) => s.to_string_lossy(),
            _ => return None,
        };
        let kind = wearing::kind_of_id(&id)?;
        let meta = match nbt.get(&key("components")) {
            Some(Tag::Compound(c)) => match c.get(&key(COMP_WEARABLE)) {
                Some(Tag::Compound(w)) => get_byte(w, TAG_TYPE) as u8,
                _ => 0,
            },
            _ => 0,
        };
        Some((kind, meta))
    })
    .ok()
    .flatten()
}

fn kind_word(kind: WearableKind) -> &'static str {
    match kind {
        WearableKind::Backpack => "backpack",
        WearableKind::Copter => "copterpack",
        WearableKind::Jetpack => "jetpack",
    }
}

pub(crate) fn tell(host: &mut dyn ServerHost, player: u128, key: &str) {
    if let Some(p) = host.player(player) {
        let _ = p.tell(host, Text::translate(key, Vec::new()));
    }
}

/// `adventurebackpack:messages.already.equipped.<kind>`.
pub(crate) fn tell_already_equipped(host: &mut dyn ServerHost, player: u128) {
    if let Some(kind) = wearing::worn_kind(host, player) {
        tell(host, player, &format!("adventurebackpack:messages.already.equipped.{}", kind_word(kind)));
    }
}

/// `IBackWearableItem.onUnequipped` of what `player` wears, while it is still worn: a backpack's
/// `executeRemoval` (the abilities module), the copter pack and coal jetpack switching off (the flight module).
fn on_unequipped(host: &mut dyn ServerHost, player: u128) {
    match worn_brief(host, player) {
        Some((WearableKind::Backpack, meta)) => crate::abilities::removal(host, player, meta),
        Some((WearableKind::Copter, _)) => crate::flight::copter_unequipped(host, player),
        Some((WearableKind::Jetpack, _)) => crate::flight::jetpack_unequipped(host, player),
        None => {}
    }
}

fn sync(host: &mut dyn ServerHost, player: u128) {
    if let Some(k) = wearable_key() {
        let _ = k.sync_data(host, Holder::Player(player));
    }
}

/// `BackpackUtils.equipWearable`: `stack` goes on the player's back unless something is worn already. False then.
/// The caller takes the stack from wherever it was.
pub(crate) fn equip_stack(host: &mut dyn ServerHost, player: u128, mut stack: ItemStack) -> bool {
    if wearing::worn_kind(host, player).is_some() {
        return false;
    }
    super::menu::close_for(host, player);
    let _ = stack.set_count(1);
    let kind = wearing::kind_of_id(stack.item().id(&*host).unwrap_or(""));
    if !wearing::set_worn(host, player, Some(&stack)) {
        return false;
    }
    // IBackWearableItem.onEquipped (the backpack's does nothing).
    match kind {
        Some(WearableKind::Copter) => crate::flight::copter_equipped(host, player),
        Some(WearableKind::Jetpack) => crate::flight::jetpack_equipped(host, player),
        _ => {}
    }
    sync(host, player);
    true
}

/// `EquipUnequipBackWearablePacket` EQUIP_WEARABLE: the held wearable goes on the back.
pub(crate) fn equip_held(host: &mut dyn ServerHost, player: u128) {
    // A held backpack's menu writes back and closes first (Java's onContainerClosed).
    super::menu::close_for(host, player);
    let Some(p) = host.player(player) else { return };
    let Some(slot) = p.selected_slot(&*host) else { return };
    let place = ItemPlace::PlayerSlot { player, slot: slot as i32 };
    let Some(held) = place.with_stack(host, |v| v.project()).flatten() else { return };
    match wearing::kind_of_id(held.item().id(&*host).unwrap_or("")) {
        None => return,
        Some(WearableKind::Copter | WearableKind::Jetpack) => {
            crate::flight::equip_from_hand(host, player);
            return;
        }
        Some(WearableKind::Backpack) => {}
    }
    if wearing::worn_kind(host, player).is_some() {
        tell_already_equipped(host, player);
        return;
    }
    let rest = held.clone().shrink(1);
    if equip_stack(host, player, held) {
        let _ = p.set_inventory_slot(host, slot as u32, rest);
    }
}

/// `BackpackUtils.unequipWearable` (`DelayUnequipTask`): the worn item back into the inventory, or dropped.
pub(crate) fn unequip(host: &mut dyn ServerHost, player: u128) {
    super::menu::close_for(host, player);
    if wearing::worn_kind(host, player).is_none() {
        tell(host, player, "adventurebackpack:messages.already.impossibru");
        return;
    }
    on_unequipped(host, player);
    // What the callbacks left in it.
    let Some(stack) = wearing::worn(host, player) else { return };
    if !wearing::set_worn(host, player, None) {
        return;
    }
    sync(host, player);
    let Some(p) = host.player(player) else { return };
    if let Ok(Some(rest)) = p.give_stack(host, stack) {
        let _ = p.drop_stack(host, rest, false);
    }
}

// ---- Each tick: PlayerEventHandler.tickPlayer -> BackpackProperty.executeWearableUpdateProtocol

/// `onEquippedUpdate` of the worn item, on the server at the start of the player's tick.
pub(crate) fn tick(host: &mut dyn ServerHost, player: u128) {
    let Some((kind, meta)) = worn_brief(host, player) else { return };
    match kind {
        // ItemAdventureBackpack.onEquippedUpdate (the abilities module checks SPECIAL and backpackAbilities).
        WearableKind::Backpack => {
            let _ = meta;
            crate::abilities::backpack_tick(host, player);
        }
        WearableKind::Copter => crate::flight::copter_tick(host, player),
        WearableKind::Jetpack => crate::flight::jetpack_tick(host, player),
    }
}

// ---- Death

fn keep_inventory(host: &dyn Host, level: LevelRef) -> bool {
    for rule in ["minecraft:keep_inventory", "keepInventory"] {
        if let Ok(Some(GameRuleValue::Bool(v))) = level.game_rule(host, rule) {
            return v;
        }
    }
    false
}

fn player_of_entity(host: &mut dyn ServerHost, entity: u32) -> Option<u128> {
    let e = host.entity(entity)?;
    let uuid = e.uuid(host)?;
    host.player(uuid).map(|_| uuid)
}

/// `playerDies`: a creeper backpack goes off as its wearer dies (the abilities module's explosion).
pub(crate) fn living_death(host: &mut dyn ServerHost, event: &LivingDeathEvent<'_>) {
    if event.kind != "minecraft:player" {
        return;
    }
    let Some(player) = player_of_entity(host, event.entity) else { return };
    crate::abilities::on_player_death(host, player);
}

/// `playerDeathDrop` and `onPlayerDeath`: a worn backpack is placed as a block near where its wearer died (or
/// dropped where there's no room); a worn copter pack or jetpack drops with the rest. With keepInventory the
/// wearable stays worn (the attachment is copied to the respawned player).
pub(crate) fn living_drops(host: &mut dyn ServerHost, event: &mut LivingDropsEvent<'_>) {
    let Some(player) = event.player else { return };
    let Some((kind, _)) = worn_brief(host, player) else { return };
    let Some(p) = host.player(player) else { return };
    let Some(level) = p.level(&*host) else { return };
    if keep_inventory(&*host, level) {
        return;
    }
    // An open backpack menu writes nothing more: what it showed is in the stack already.
    super::menu::end_session(player);
    if kind != WearableKind::Backpack {
        // A copter pack or jetpack stops (its sounds too) before it drops.
        on_unequipped(host, player);
    }
    let Some(stack) = wearing::worn(host, player) else { return };
    let at = p.entity().position(&*host).unwrap_or([0.0; 3]);
    if kind == WearableKind::Backpack && super::BACKPACK_DEATH_PLACE {
        if !super::block::place_on_death(host, player, super::data::data_of(&stack)) {
            event.drops.push(ItemDrop::new(stack, at, [0.0, 0.2, 0.0], 40));
        }
    } else {
        event.drops.push(ItemDrop::new(stack, at, [0.0, 0.2, 0.0], 40));
    }
    wearing::set_worn(host, player, None);
    sync(host, player);
}

/// `playerLogsIn` / `playerRespawn` / `playerTravelsAcrossDimensions`: `BackpackProperty.sync`.
pub(crate) fn resync(host: &mut dyn ServerHost, player: u128) {
    sync(host, player);
}
