//! The adventure backpack (worker A): `ItemAdventureBackpack`, `BlockAdventureBackpack` + `TileAdventureBackpack`,
//! `InventoryBackpack` + `ContainerBackpack` + `GuiAdvBackpack` (menu, screen), wearing (equip, unequip, death
//! placement, the worn item's tick), the keys and packets, and the tooltip.
//!
//! - `data`: the backpack's `wearableData` compound, decoded and written back;
//! - `slots`, `fluids`: slot rules and the bucket slots' fluid moves;
//! - `menu`, `screen`: the backpack's menu (server) and screen (client);
//! - `block`: the placed backpack; `wear`: equip / unequip / death; `net`: keys and packets; `tooltip`.

pub(crate) mod block;
pub(crate) mod data;
pub(crate) mod fluids;
pub(crate) mod menu;
pub(crate) mod net;
pub(crate) mod screen;
pub(crate) mod slots;
pub(crate) mod tooltip;
pub(crate) mod wear;

use crate::core::*;
use mod_api::*;

// ---- ConfigHandler's options the backpack uses, at Java's defaults.

/// `backpackAbilities`.
pub(crate) const BACKPACK_ABILITIES: bool = true;
/// `backpackDeathPlace`.
pub(crate) const BACKPACK_DEATH_PLACE: bool = true;
/// `enableToolsCycling`.
pub(crate) const ENABLE_TOOLS_CYCLING: bool = true;
/// `portableSleepingBag`.
pub(crate) const PORTABLE_SLEEPING_BAG: bool = true;
/// `enableFullnessBar` (off by default in Java).
pub(crate) const ENABLE_FULLNESS_BAR: bool = false;
/// `showGuiTooltips`.
pub(crate) const SHOW_GUI_TOOLTIPS: bool = true;

/// The backpack item's Part.
pub(crate) struct PackItem;

#[mod_api::sunrise_part]
impl ItemPart for PackItem {
    /// `onItemRightClick`: the held backpack's GUI (`GUIPacket.FROM_HOLDING`).
    fn use_item(&self, host: HostSide<'_>, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        if event.hand != Hand::Main {
            return None;
        }
        if let HostSide::Server(_) = host {
            net::queue(event.player, net::Action::OpenHolding);
        }
        Some(InteractionResult::Success)
    }

    /// `onItemUse` / `placeBackpack`: on top of a block the backpack goes down as a block (its contents with it).
    /// A side face does nothing, as Java's `canPlaceBlockOnSide` refuses it (and no GUI opens on a block).
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        match host {
            HostSide::Client(h) => {
                let level = h.local_player().and_then(|p| p.level(&*h));
                let ok = level.is_some_and(|l| block::placement_target(&*h, l, event.pos, event.face).is_some());
                Some(if ok { InteractionResult::Success } else { InteractionResult::Fail })
            }
            HostSide::Server(h) => {
                let placed = block::place_from_hand(h, event.player, event.stack, event.pos, event.face);
                if !placed {
                    return Some(InteractionResult::Fail);
                }
                let creative = h.player(event.player).and_then(|p| p.is_creative(&*h)).unwrap_or(false);
                if !creative {
                    let place = ItemPlace::PlayerHand { player: event.player, hand: event.hand };
                    let res = ItemResource::of(event.stack);
                    let _ = h.transaction(|host, tx| place.extract(host, tx, &res, 1).map_err(|_| ()));
                }
                Some(InteractionResult::Success)
            }
        }
    }

    /// `addInformation`.
    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_, '_>) {
        for line in tooltip::lines(host, event.stack) {
            let _ = event.lines.push((tooltip::legacy(&line), u32::MAX));
        }
    }

    /// `showDurabilityBar` / `getDurabilityForDisplay`: with `enableFullnessBar`, how full the 48 main slots are
    /// (1.7.10 draws `13 - 13 * fraction` pixels, green to red).
    fn item_bar(&self, _host: &dyn ClientHost, event: &mut ItemBarEvent<'_>) {
        if !ENABLE_FULLNESS_BAR {
            return;
        }
        let data = data::data_of(event.stack);
        let used = data::saved_slot_numbers(&data).filter(|s| (*s as usize) < INVENTORY_MAIN_SIZE).count();
        if used == 0 {
            *event.bar = None;
            return;
        }
        let f = used as f64 / INVENTORY_MAIN_SIZE as f64;
        let width = (13.0 - f * 13.0).round() as i32;
        let k = (255.0 - f * 255.0).round() as u32;
        *event.bar = Some((width, ((255 - k) << 16) | (k << 8)));
    }
}

/// The backpack menus' Part.
pub(crate) struct PackMenu;

#[mod_api::sunrise_part]
impl MenuPart for PackMenu {
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        menu::slot_rules(host, event);
    }

    fn menu_slot_changed(&self, host: &mut dyn ServerHost, event: &mut MenuSlotChangedEvent<'_>) {
        menu::slot_changed(host, event);
    }

    fn menu_clicked(&self, host: &mut dyn ServerHost, event: &mut MenuClickedEvent<'_>) -> Flow {
        menu::clicked(host, event)
    }

    fn menu_pick_all(&self, _host: &dyn Host, event: &mut MenuPickAllEvent<'_>) {
        menu::pick_all(event);
    }

    fn menu_removed(&self, host: &mut dyn ServerHost, event: &mut MenuRemovedEvent<'_>) {
        menu::removed(host, event);
    }

    fn menu_button_valid(&self, _host: &dyn Host, event: &mut MenuButtonValidEvent<'_>) -> Flow {
        menu::button_valid(event)
    }

    fn menu_button(&self, event: &mut MenuButtonEvent<'_>) {
        menu::button(event);
    }
}

/// `Hooks::register`: the item, the block and its block entity, the menus and their screen, the keys and the
/// packet channel.
pub(crate) fn register(r: &mut dyn Registrar) {
    let item = r.item_key(BACKPACK);
    r.item_part(item, PackItem);
    let ty = r.block_entity_type("block_backpack").blocks(&[BLOCK_BACKPACK]).ticker_when(|_, _, side| side == LogicalSide::Server).build();
    if r.block_entity_part(&ty, block::PackBlock).is_err() {
        eprintln!("[adventurebackpack] the backpack block entity refused its part");
    }
    // The render worker's block entity hooks (block_entity_submit) live on the crate's `Mod` part.
    if r.block_entity_part(&ty, crate::Mod).is_err() {
        eprintln!("[adventurebackpack] the backpack block entity refused the render part");
    }
    let _ = block::TILE_TYPE.set(ty);
    for m in menu::MENUS {
        r.menu_part(m, PackMenu);
    }
    screen::register(r);
    net::register(r);
}

// ---- Hook fan-out (called from lib.rs)

/// `player_tick_pre` on the server: the worn item's `onEquippedUpdate`.
pub(crate) fn player_tick_pre(host: &mut dyn ServerHost, player: PlayerRef) {
    wear::tick(host, player.uuid());
}

/// `player_tick_post` on the server: the waiting key presses, clicks and buttons, then the open menu's checks.
pub(crate) fn player_tick_post(host: &mut dyn ServerHost, player: PlayerRef) {
    let uuid = player.uuid();
    net::run(host, uuid);
    menu::tick(host, uuid);
}

pub(crate) fn client_tick(host: &mut dyn ClientHost) {
    net::client_tick(host);
    screen::client_tick(host);
}

pub(crate) fn mouse_scrolling(host: &mut dyn ClientHost, event: &MouseScrollingEvent) -> Flow {
    if net::scrolled(host, event.scroll[1]) { Flow::Cancel } else { Flow::Continue }
}

pub(crate) fn container_opened(host: &mut dyn ServerHost, event: &PlayerContainerOpenEvent<'_>) {
    if let Some(m) = event.menu {
        menu::opened(host, event.player, event.menu_type, m);
    }
}

/// `ItemAdventureBackpack.getSubItems`: every skin but UNKNOWN, in the enum's order, where the plain backpack
/// stood in the tab (and in Search).
pub(crate) fn creative_tab(host: &dyn Host, event: &mut BuildCreativeModeTabContentsEvent<'_>) {
    if event.tab != "adventurebackpack:main" {
        return;
    }
    let Some(key) = data::item_key(host, BACKPACK) else { return };
    let Some(plain) = ItemStack::new(key, 1) else { return };
    let mut after = plain.clone();
    for t in crate::types::TYPES {
        let Some(stack) = data::backpack_stack(host, t.meta) else { continue };
        if event.output.insert(CreativeTabPlacement::After(after.clone()), stack.clone(), CreativeTabVisibility::Both).is_ok() {
            after = stack;
        }
    }
    let _ = event.output.remove(&plain, CreativeTabVisibility::Both);
}

pub(crate) fn living_death(host: &mut dyn ServerHost, event: &LivingDeathEvent<'_>) {
    wear::living_death(host, event);
}

pub(crate) fn living_drops(host: &mut dyn ServerHost, event: &mut LivingDropsEvent<'_>) {
    wear::living_drops(host, event);
}

/// Login, respawn, dimension change: `BackpackProperty.sync`.
pub(crate) fn resync(host: &mut dyn ServerHost, player: u128) {
    wear::resync(host, player);
}

pub(crate) fn logged_out(player: u128) {
    menu::end_session(player);
}
