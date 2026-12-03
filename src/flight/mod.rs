//! Worker D: the copter pack and the coal jetpack (ItemCopterPack, ItemCoalJetpack, their inventories, containers
//! and GUIs, ServerActions.toggleCopterPack / toggleCoalJetpack), their sounds and particles (EntitySoundPacket,
//! EntityParticlePacket, SteamFX), and the HUD overlay (GuiOverlay, DashboardHud).
//!
//! The API the other modules call (all server side):
//! - [`copter_tick`] / [`jetpack_tick`]: `onEquippedUpdate`, each server tick of a player wearing one (the backpack
//!   module's equip ticking). The client's half (the flight itself) runs from this module's own `player_tick_pre`.
//! - [`toggle_copter`] (`WearableModePacket.COPTER_ON_OFF` = 0 / `COPTER_TOGGLE` = 1) / [`toggle_jetpack`].
//! - [`open_copter_gui`] / [`open_jetpack_gui`] (`GUIPacket` COPTER_GUI / JETPACK_GUI, from wearing or holding).
//! - [`copter_equipped`] / [`copter_unequipped`] / [`jetpack_equipped`] / [`jetpack_unequipped`]: `onEquipped`,
//!   `onUnequipped` (and `onPlayerDeath`), called while the item is worn (after setting it, before clearing it).
//! - [`send_entity_sound`] / [`send_entity_particle`]: `EntitySoundPacket` NYAN_SOUND and `EntityParticlePacket`
//!   NYAN_PARTICLE / SLIME_PARTICLE for the abilities module.

mod copter;
mod fluid_io;
pub(crate) mod fuel;
mod fx;
mod gui;
mod hud;
mod jetpack;
mod state;
mod tips;
mod worn;

use crate::core;
use crate::wearing::{self, WearableKind};
use mod_api::*;
use std::collections::HashMap;
use std::sync::Mutex;

#[allow(unused_imports)]
pub(crate) use fx::{NYAN_PARTICLE, NYAN_SOUND, SLIME_PARTICLE};

// ---- The API

/// `ItemCopterPack.onEquippedUpdate` (server half).
pub(crate) fn copter_tick(host: &mut dyn ServerHost, player: u128) {
    copter::tick(host, player);
}

/// `ItemCoalJetpack.onEquippedUpdate` (server half).
pub(crate) fn jetpack_tick(host: &mut dyn ServerHost, player: u128) {
    jetpack::tick(host, player);
}

/// `ServerActions.toggleCopterPack(player, copter, mode)`: `mode` 0 on/off, 1 normal/hover.
pub(crate) fn toggle_copter(host: &mut dyn ServerHost, player: u128, mode: u8) {
    copter::toggle(host, player, mode);
}

/// `ServerActions.toggleCoalJetpack`.
pub(crate) fn toggle_jetpack(host: &mut dyn ServerHost, player: u128) {
    jetpack::toggle(host, player);
}

/// `GUIPacket.COPTER_GUI`: the copter's screen, from the back (`from_wearing`) or the main hand.
pub(crate) fn open_copter_gui(host: &mut dyn ServerHost, player: u128, from_wearing: bool) -> bool {
    gui::open(host, player, WearableKind::Copter, from_wearing)
}

/// `GUIPacket.JETPACK_GUI`.
pub(crate) fn open_jetpack_gui(host: &mut dyn ServerHost, player: u128, from_wearing: bool) -> bool {
    gui::open(host, player, WearableKind::Jetpack, from_wearing)
}

/// `ItemCopterPack.onEquipped`: the status starts off.
pub(crate) fn copter_equipped(host: &mut dyn ServerHost, player: u128) {
    worn::forget(player);
    worn::edit_now(host, player, copter::set_off);
}

/// `ItemCopterPack.onUnequipped` / `onPlayerDeath`.
pub(crate) fn copter_unequipped(host: &mut dyn ServerHost, player: u128) {
    close_wearing_menu(host, player);
    worn::edit_now(host, player, copter::set_off);
    worn::forget(player);
    fx::send(host, player, fx::COPTER, 0, false);
}

/// `ItemCoalJetpack.onEquipped`.
pub(crate) fn jetpack_equipped(host: &mut dyn ServerHost, player: u128) {
    worn::forget(player);
    jetpack::equipped(host, player);
}

/// `ItemCoalJetpack.onUnequipped` / `onPlayerDeath`.
pub(crate) fn jetpack_unequipped(host: &mut dyn ServerHost, player: u128) {
    close_wearing_menu(host, player);
    worn::edit_now(host, player, jetpack::set_unequipped);
    worn::forget(player);
    fx::forget_jumping(player);
    fx::send(host, player, fx::JETPACK, 0, false);
    fx::send(host, player, fx::BOILING_BUBBLES, 0, true);
    fx::send(host, player, fx::LEAKING_STEAM, 0, true);
}

/// `ModNetwork.sendToNearby(new EntitySoundPacket.Message(code, player))` (NYAN_SOUND).
#[allow(dead_code)]
pub(crate) fn send_entity_sound(host: &mut dyn ServerHost, player: u128, code: u8) {
    fx::send(host, player, code, 1, false);
}

/// `ModNetwork.sendToNearby(new EntityParticlePacket.Message(code, player))` (NYAN_PARTICLE, SLIME_PARTICLE).
#[allow(dead_code)]
pub(crate) fn send_entity_particle(host: &mut dyn ServerHost, player: u128, code: u8) {
    fx::send(host, player, code, 1, false);
}

/// Before the worn item changes (Java's `player.openContainer.onContainerClosed`): a screen of the worn copter or
/// jetpack closes, so its slots go back into it first.
fn close_wearing_menu(host: &mut dyn ServerHost, player: u128) {
    if gui::open_menu(player).is_some_and(|o| o.wearing)
        && let Some(p) = host.player(player)
        && let Some(menu) = p.container_menu(&*host)
    {
        let _ = menu.close_container(host);
    }
}

/// The equip button of a held copter or jetpack (`EquipUnequipBackWearablePacket.EQUIP_WEARABLE` ->
/// `BackpackUtils.equipWearable`). The backpack module owns the full flow; this is its copter/jetpack case.
pub(crate) fn equip_from_hand(host: &mut dyn ServerHost, player: u128) {
    let Some((slot, stack)) = worn::held(host, player) else { return };
    let Some(kind) = wearing::kind_of_id(&fluid_io::id_of(&*host, stack.item())) else { return };
    if wearing::worn(host, player).is_some() {
        if let Some(p) = host.player(player) {
            let key = match kind {
                WearableKind::Copter => "adventurebackpack:messages.already.equipped.copterpack",
                WearableKind::Jetpack => "adventurebackpack:messages.already.equipped.jetpack",
                WearableKind::Backpack => "adventurebackpack:messages.already.equipped",
            };
            let _ = p.tell(host, Text::translate(key, Vec::new()));
        }
        return;
    }
    let Some(one) = ItemStack::new(stack.item(), 1).map(|mut s| {
        s.copy_component_from(&stack, core::COMP_WEARABLE);
        s
    }) else {
        return;
    };
    if !wearing::set_worn(host, player, Some(&one)) {
        return;
    }
    match kind {
        WearableKind::Copter => copter_equipped(host, player),
        WearableKind::Jetpack => jetpack_equipped(host, player),
        WearableKind::Backpack => {}
    }
    if let Some(p) = host.player(player) {
        let _ = p.set_inventory_slot(host, slot as u32, stack.shrink(1));
    }
}

// ---- Fall damage: the jetpack's `fallDistance -= 1` a tick of thrust while falling

static FALL_CUT: Mutex<Option<HashMap<u32, f64>>> = Mutex::new(None);

pub(crate) fn fall_reduce(entity: u32, by: f64) {
    *FALL_CUT.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).entry(entity).or_insert(0.0) += by;
}

pub(crate) fn fall_clear(entity: u32) {
    if let Some(m) = FALL_CUT.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        m.remove(&entity);
    }
}

/// `living_fall`: the fall the jetpack cut short lands softer.
pub(crate) fn living_fall(event: &mut LivingFallEvent<'_>) {
    let cut = FALL_CUT.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|m| m.remove(&event.entity));
    if let Some(cut) = cut {
        event.distance = (event.distance - cut).max(0.0);
    }
}

// ---- Client input (the local player's keys, sampled each tick)

/// The local player's movement keys: jump, sneak and the move vector (`moveStrafing`, `moveForward`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct InputState {
    pub jump: bool,
    pub sneak: bool,
    pub strafe: f32,
    pub forward: f32,
}

static INPUT: Mutex<InputState> = Mutex::new(InputState { jump: false, sneak: false, strafe: 0.0, forward: 0.0 });

/// `movement_input_update`: remember this tick's keys for the next player tick.
pub(crate) fn movement_input(event: &mut MovementInputUpdateEvent<'_>) {
    let i = &event.input;
    *INPUT.lock().unwrap_or_else(|e| e.into_inner()) = InputState {
        jump: i.key_presses.jump,
        sneak: i.key_presses.sneak,
        // 1.7.10's moveStrafing / moveForward are the keys times 0.98.
        strafe: i.move_vector[0] * 0.98,
        forward: i.move_vector[1] * 0.98,
    };
}

/// The local player's worn compound (the synced attachment).
fn client_worn(host: &mut dyn ClientHost, player: PlayerRef) -> Compound {
    let Some(key) = core::wearable_key() else { return Compound::new() };
    key.get_existing(&mut *host, Holder::Player(player.uuid()), |v| v.cloned()).ok().flatten().unwrap_or_default()
}

/// `player_tick_pre` on the client: the local player's copter or jetpack flight.
pub(crate) fn client_player_tick(host: &mut dyn ClientHost, player: PlayerRef) {
    if host.local_player().is_none_or(|p| p.uuid() != player.uuid()) {
        return;
    }
    let nbt = client_worn(host, player);
    let kind = wearing::kind_of_id(&wearing::worn_id_of(&nbt));
    let input = *INPUT.lock().unwrap_or_else(|e| e.into_inner());
    match kind {
        Some(WearableKind::Copter) => copter::client_tick(host, player, &wearing::wearable_data_of(&nbt), input),
        Some(WearableKind::Jetpack) => jetpack::client_tick(host, player, &wearing::wearable_data_of(&nbt), input),
        _ => fx::send_jump(host, false),
    }
}

/// `client_tick_post`: the HUD's copy of the worn item, and the sounds and particles.
pub(crate) fn client_tick(host: &mut dyn ClientHost) {
    match host.local_player() {
        Some(p) => {
            let nbt = client_worn(host, p);
            hud::client_tick(&*host, p, &nbt);
        }
        None => hud::clear(),
    }
    fx::client_tick(host);
}

// ---- Registration and hook fan-out

pub(crate) fn register(r: &mut dyn Registrar) {
    fx::register(r);
    fx::register_particles(r);
    gui::register(r);
    let copter_item = r.item_key(core::COPTER_PACK);
    r.item_part(copter_item, FlightItem(WearableKind::Copter));
    let jetpack_item = r.item_key(core::COAL_JETPACK);
    r.item_part(jetpack_item, FlightItem(WearableKind::Jetpack));
}

pub(crate) fn register_gui_layers(event: &mut RegisterGuiLayersEvent<'_>) {
    event.layers.register("adventurebackpack:tanks".to_owned(), GuiLayerPlacement::AboveAll, Box::new(hud::draw));
}

/// `player_container_open`.
pub(crate) fn container_opened(host: &mut dyn ServerHost, event: &mut PlayerContainerOpenEvent<'_>) {
    if let Some(menu) = event.menu {
        gui::opened(host, event.player, event.menu_type, menu);
    }
}

/// `player_logged_out`: the exact state is written, the caches dropped.
pub(crate) fn logged_out(host: &mut dyn ServerHost, player: u128) {
    worn::flush(host, player);
    worn::forget(player);
    fx::forget_jumping(player);
}

/// `ItemCopterPack` / `ItemCoalJetpack`: right-click opens the screen from the hand (`GUIPacket ... FROM_HOLDING`),
/// and their tooltips.
struct FlightItem(WearableKind);

#[mod_api::sunrise_part]
impl ItemPart for FlightItem {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        match host {
            HostSide::Server(host) => {
                if event.hand == Hand::Main {
                    gui::open(host, event.player, self.0, false);
                }
                Some(InteractionResult::Success)
            }
            HostSide::Client(_) => Some(InteractionResult::Success),
        }
    }

    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_, '_>) {
        match self.0 {
            WearableKind::Copter => tips::copter(host, event),
            WearableKind::Jetpack => tips::jetpack(host, event),
            WearableKind::Backpack => {}
        }
    }
}
