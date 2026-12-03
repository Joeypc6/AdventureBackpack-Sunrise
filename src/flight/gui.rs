//! `ContainerCopter` + `GuiCopterPack`, `ContainerJetpack` + `GuiCoalJetpack`, the `GUIPacket` COPTER/JETPACK opens
//! (from the back or the hand) and `GuiWithTanks`' equip / unequip button.
//!
//! The menus are blockless mod menus with owned slots: the bucket-in and bucket-out slots (and the jetpack's fuel
//! slot), filled from the item's slot list when it opens. A slot change runs `updateTankSlots` at once, as
//! `SlotFluid.onSlotChanged` did, and writes the tank back into the item. On close the bucket slots drop at the
//! player (`ContainerAdventure.dropContentOnClose`) and the fuel slot goes back into the jetpack. The gauges' exact
//! numbers come in data slots; the fluid names from the client's copy of the item.

use super::fluid_io;
use super::fuel;
use super::state::{Copter, Jetpack};
use super::worn;
use crate::core::{self, copter, jetpack, Tank};
use crate::wearing::{self, WearableKind};
use mod_api::*;
use mod_api::client::hud_layout::Blend;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub(crate) const MENU_COPTER: &str = "adventurebackpack:copter_pack";
pub(crate) const MENU_JETPACK: &str = "adventurebackpack:coal_jetpack";
const TEX_COPTER: &str = "adventurebackpack:gui/gui_copter_pack";
const TEX_JETPACK: &str = "adventurebackpack:gui/gui_coal_jetpack";
const TEXT: u32 = 0xFF37_3737;
/// The equip / unequip button (`GuiImageButtonNormal(150, 64, 18, 18)`); its id to `menu_button`.
const BUTTON: [f32; 4] = [150.0, 64.0, 18.0, 18.0];
const BUTTON_ID: i32 = 0;
/// `ConfigHandler.showGuiTooltips` (on by default).
const SHOW_GUI_TOOLTIPS: bool = true;

/// A player's open copter or jetpack menu.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Open {
    pub menu: MenuRef,
    pub kind: WearableKind,
    /// `Source.WEARING` (else `HOLDING`).
    pub wearing: bool,
}

static OPEN: Mutex<Option<HashMap<u128, Open>>> = Mutex::new(None);
/// Opens asked for, by player: (kind, wearing), consumed by `player_container_open`.
static ASKED: Mutex<Option<HashMap<u128, (WearableKind, bool)>>> = Mutex::new(None);

pub(crate) fn open_menu(player: u128) -> Option<Open> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(&player).copied()
}

fn menu_key(host: &dyn Host, id: &str) -> Option<MenuKey> {
    host.menu_keys().into_iter().find(|k| k.id(host).is_some_and(|n| n == id))
}

/// The data the menu shows: the worn item's (cached exact) or the held one's.
fn source_data(host: &mut dyn ServerHost, player: u128, kind: WearableKind, wearing: bool) -> Option<Compound> {
    if wearing {
        worn::with_worn(host, player, |_, c| (c.kind == kind).then(|| c.data.clone())).flatten()
    } else {
        let (_, stack) = worn::held(host, player)?;
        (wearing::kind_of_id(&fluid_io::id_of(&*host, stack.item())) == Some(kind)).then(|| stack.get(&core::WearableData).unwrap_or_default())
    }
}

/// Writes the menu's edit of the data back where it came from.
fn store_data(host: &mut dyn ServerHost, player: u128, kind: WearableKind, wearing: bool, data: Compound) {
    if wearing {
        worn::edit_now(host, player, |d| *d = data);
    } else if let Some((slot, stack)) = worn::held(host, player)
        && wearing::kind_of_id(&fluid_io::id_of(&*host, stack.item())) == Some(kind)
    {
        worn::write_held(host, player, slot, stack, data);
    }
}

fn gauges(kind: WearableKind, data: &Compound) -> Vec<i32> {
    match kind {
        WearableKind::Copter => vec![Copter::read(data).fuel.amount],
        _ => {
            let j = Jetpack::read(data);
            vec![j.water.amount, j.steam.amount, j.temperature, j.burn_ticks, j.current_burn, i32::from(j.boiling)]
        }
    }
}

/// `GUIPacket` COPTER_GUI / JETPACK_GUI (FROM_WEARING or FROM_HOLDING), the server's open.
pub(crate) fn open(host: &mut dyn ServerHost, player: u128, kind: WearableKind, wearing: bool) -> bool {
    let Some(p) = host.player(player) else { return false };
    if wearing {
        worn::flush(host, player);
    }
    let Some(data) = source_data(host, player, kind, wearing) else { return false };
    let (id, title) = match kind {
        WearableKind::Copter => (MENU_COPTER, "item.adventurebackpack.copter_pack"),
        WearableKind::Jetpack => (MENU_JETPACK, "item.adventurebackpack.coal_jetpack"),
        WearableKind::Backpack => return false,
    };
    let Some(key) = menu_key(&*host, id) else { return false };
    let mut request = ModMenuOpen::new(key, Text::translate(title, Vec::new()));
    request.extra = vec![u8::from(wearing)];
    request.data = gauges(kind, &data);
    if !wearing {
        request.opening_hand = Some(Hand::Main);
    }
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(player, (kind, wearing));
    p.open_mod_menu(host, request).is_ok_and(|m| m.is_some())
}

/// `player_container_open` for our menus: remember it and fill its slots from the item's slot list.
pub(crate) fn opened(host: &mut dyn ServerHost, player: u128, menu_type: &str, menu: MenuRef) {
    let kind = match menu_type {
        MENU_COPTER => WearableKind::Copter,
        MENU_JETPACK => WearableKind::Jetpack,
        _ => return,
    };
    let asked = ASKED.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|m| m.remove(&player));
    let wearing = asked.map_or(true, |(_, w)| w);
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(player, Open { menu, kind, wearing });
    let Some(data) = source_data(host, player, kind, wearing) else { return };
    let size = if kind == WearableKind::Copter { copter::INVENTORY_SIZE } else { jetpack::INVENTORY_SIZE };
    for slot in 0..size {
        if let Some(stack) = super::jetpack::inv_get(&*host, &data, slot) {
            set_menu_slot(host, menu, slot, Some(stack));
        }
    }
}

/// Replaces what owned slot `slot` of `menu` holds (`ItemPlace::MenuSlot`, in one transaction).
pub(crate) fn set_menu_slot(host: &mut dyn ServerHost, menu: MenuRef, slot: usize, stack: Option<ItemStack>) {
    let place = ItemPlace::MenuSlot { menu, slot };
    let _ = host.transaction(|host, tx| {
        if let Some(old) = place.resource(host) {
            let n = place.amount(host);
            if place.extract(host, tx, &old, n).map_err(|_| ())? != n {
                return Err(());
            }
        }
        if let Some(s) = &stack
            && place.insert(host, tx, &ItemResource::of(s), s.count()).map_err(|_| ())? != s.count()
        {
            return Err(());
        }
        Ok::<(), ()>(())
    });
}

pub(crate) fn send_copter_gauges(host: &mut dyn ServerHost, menu: MenuRef, fuel_amount: i32) {
    let _ = menu.set_data_slot(host, 0, fuel_amount);
}

pub(crate) fn send_jetpack_gauges(host: &mut dyn ServerHost, menu: MenuRef, values: [i32; 6]) {
    for (i, v) in values.into_iter().enumerate() {
        let _ = menu.set_data_slot(host, i, v);
    }
}

/// The menu's slot changes (`SlotFluid.onSlotChanged` -> `updateTankSlots`; the fuel slot into the slot list).
pub(crate) fn slot_changed(host: &mut dyn ServerHost, event: &mut MenuSlotChangedEvent<'_>) {
    let Some(player) = event.context.player else { return };
    let Some(open) = open_menu(player) else { return };
    let Some(mut data) = source_data(host, player, open.kind, open.wearing) else { return };
    let mut slot_in = event.context.slot(MenuContainer::Main, 0);
    let mut slot_out = event.context.slot(MenuContainer::Main, 1);
    let (before_in, before_out) = (slot_in.clone(), slot_out.clone());
    let mut gauge = Vec::new();
    match open.kind {
        WearableKind::Copter => {
            let mut inv = Copter::read(&data);
            if fluid_io::update_tank_slots(&*host, &mut inv.fuel, &mut slot_in, &mut slot_out) {
                inv.write_into(&mut data);
            }
            gauge.push(inv.fuel.amount);
        }
        _ => {
            let mut inv = Jetpack::read(&data);
            if fluid_io::update_tank_slots(&*host, &mut inv.water, &mut slot_in, &mut slot_out) {
                inv.write_into(&mut data);
            }
            let fuel = event.context.slot(MenuContainer::Main, jetpack::FUEL_SLOT);
            super::jetpack::inv_set(&*host, &mut data, jetpack::FUEL_SLOT, fuel.as_ref());
            gauge = gauges(WearableKind::Jetpack, &data);
        }
    }
    // The bucket slots as the item saves them (Java keeps the whole slot list).
    super::jetpack::inv_set(&*host, &mut data, 0, slot_in.as_ref());
    super::jetpack::inv_set(&*host, &mut data, 1, slot_out.as_ref());
    if slot_in != before_in {
        event.outputs.push(MenuSlotWrite::new(MenuContainer::Main, 0, slot_in));
    }
    if slot_out != before_out {
        event.outputs.push(MenuSlotWrite::new(MenuContainer::Main, 1, slot_out));
    }
    store_data(host, player, open.kind, open.wearing, data);
    for (i, v) in gauge.into_iter().enumerate() {
        let _ = open.menu.set_data_slot(host, i, v);
    }
}

/// `ContainerAdventure.onContainerClosed` -> `dropContentOnClose`: the bucket slots drop at the player; the fuel slot
/// stays in the jetpack.
pub(crate) fn removed(host: &mut dyn ServerHost, event: &mut MenuRemovedEvent<'_>) {
    let player = event.uuid;
    let open = OPEN.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|m| m.remove(&player));
    let kind = if event.menu == MENU_COPTER { WearableKind::Copter } else { WearableKind::Jetpack };
    let wearing = open.map_or(event.opening_hand.is_none(), |o| o.wearing);
    if let Some(mut data) = source_data(host, player, kind, wearing) {
        super::jetpack::inv_set(&*host, &mut data, 0, None);
        super::jetpack::inv_set(&*host, &mut data, 1, None);
        if kind == WearableKind::Jetpack {
            let fuel = event.owned_slots.get(jetpack::FUEL_SLOT).cloned().flatten();
            super::jetpack::inv_set(&*host, &mut data, jetpack::FUEL_SLOT, fuel.as_ref());
        }
        store_data(host, player, kind, wearing, data);
    }
    let drops: Vec<ItemStack> = event.owned_slots.iter().take(2).flatten().cloned().collect();
    if drops.is_empty() {
        return;
    }
    let p = event.player.or_else(|| host.player(player));
    for stack in drops {
        let left = match p {
            Some(p) => p.drop_stack(host, stack.clone(), false).ok().flatten().or(None),
            None => Some(stack.clone()),
        };
        if let (Some(left), Some(p)) = (left, p) {
            let _ = p.give_stack(host, left);
        }
    }
}

/// `SlotFluidFuel` / `SlotFluidWater` / `SlotFuel` `isItemValid` and stack limits; the held item's own slot locked
/// (`ContainerAdventure.slotClick` refuses the held stack).
pub(crate) fn slot_rules(host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
    let copter_menu = event.menu == MENU_COPTER;
    match event.container {
        MenuContainer::Main => {
            let stack = event.stack;
            let hose = fluid_io::id_of(host, stack.item()) == core::HOSE;
            let valid = match (copter_menu, event.slot) {
                (true, 0 | 1) => {
                    hose || fluid_io::is_empty_container(host, stack)
                        || fluid_io::filled_fluid(host, stack).is_some_and(|(f, _)| fuel::is_valid(&f))
                }
                (false, 0 | 1) => {
                    hose || fluid_io::is_empty_container(host, stack)
                        || fluid_io::filled_fluid(host, stack).is_some_and(|(f, _)| fuel::java_name(&f).contains("water"))
                }
                (false, 2) => super::jetpack::is_solid_fuel(host, stack),
                _ => false,
            };
            event.may_place &= valid;
            event.max_stack = event.max_stack.min(match (copter_menu, event.slot) {
                (true, _) => (copter::FUEL_CAPACITY / core::BUCKET) as u32,
                (false, 0 | 1) => (jetpack::WATER_CAPACITY / core::BUCKET) as u32,
                _ => 64,
            });
        }
        MenuContainer::Player => {
            let Some(player) = event.context.player else { return };
            if open_menu(player).is_some_and(|o| !o.wearing)
                && host.player(player).and_then(|p| p.selected_slot(host)) == Some(event.slot)
            {
                event.may_place = false;
                event.may_pickup = false;
            }
        }
        _ => {}
    }
}

/// `GuiWithTanks.mouseClicked` -> `EquipUnequipBackWearablePacket`: unequip from the back, equip from the hand.
pub(crate) fn button(host: &mut dyn ServerHost, player: u128, id: i32) {
    if id != BUTTON_ID {
        return;
    }
    let Some(open) = open_menu(player) else { return };
    if let Some(p) = host.player(player)
        && let Some(menu) = p.container_menu(&*host)
    {
        let _ = menu.close_container(host);
    }
    if open.wearing {
        // The backpack module's BackpackUtils.unequipWearable (calls our onUnequipped).
        crate::backpack::wear::unequip(host, player);
    } else {
        super::equip_from_hand(host, player);
    }
}

// ---- Client: the screens

/// The client's copy of the item the screen shows: the worn one's data (the HUD's cache) or the held stack's.
fn client_data(host: &dyn ClientHost, wearing: bool) -> Compound {
    if wearing {
        return super::hud::worn_data().unwrap_or_default();
    }
    host.local_player()
        .and_then(|p| {
            let slot = p.selected_slot(host)? as u32;
            p.with_inventory(host, |view| view.get(slot).and_then(|s| s.project())).flatten()
        })
        .and_then(|s| s.get(&core::WearableData))
        .unwrap_or_default()
}

fn capitalize(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn in_button(frame: &MenuScreenFrame<'_>) -> bool {
    let [x, y] = frame.at;
    x >= BUTTON[0] && x <= BUTTON[0] + BUTTON[2] && y >= BUTTON[1] && y <= BUTTON[1] + BUTTON[3]
}

fn sprite(draw: &mut dyn DrawContext, tex: &str, o: [f32; 2], at: [f32; 2], uv: [f32; 4]) {
    draw.sprite(tex, uv, [o[0] + at[0], o[1] + at[1], uv[2], uv[3]], None);
}

/// The equip (holding) or unequip (wearing) button, lit when the pointer is on it.
fn draw_button(draw: &mut dyn DrawContext, tex: &str, frame: &MenuScreenFrame<'_>, wearing: bool) {
    let u = if in_button(frame) { 20.0 } else { 1.0 };
    let v = if wearing { 186.0 } else { 167.0 };
    sprite(draw, tex, frame.origin, [BUTTON[0], BUTTON[1]], [u, v, BUTTON[2], BUTTON[3]]);
}

/// `GuiTank.draw` (typeTankRender 2: the fluid's still texture in columns from the bottom), in `rect`.
pub(crate) fn draw_tank(draw: &mut dyn DrawContext, tank: &Tank, rect: [f32; 4]) {
    if tank.is_empty() || tank.capacity <= 0 {
        return;
    }
    let per_px = (tank.capacity as f32 / rect[3]).max(1.0);
    let h = ((tank.amount as f32 / per_px).floor()).min(rect[3]);
    if h <= 0.0 {
        return;
    }
    let fill = [rect[0], rect[1] + rect[3] - h, rect[2], h];
    let fluid = tank.fluid.clone();
    let (tex, color) = match fuel::java_name(&fluid) {
        "water" if fluid.starts_with("minecraft:") => (Some(("block/water_still", 512)), 0xFF3F_76E4u32),
        "lava" if fluid.starts_with("minecraft:") => (Some(("block/lava_still", 320)), 0xFFFF_FFFF),
        _ => (None, 0xFFFF_FFFF),
    };
    if let Some((tex, tex_h)) = tex {
        let drawn = draw.draw_gui(&mut |c: &mut dyn GuiCanvas| {
            let mut y = fill[1] + fill[3];
            while y > fill[1] {
                let piece = (y - fill[1]).min(16.0);
                let mut x = fill[0];
                while x < fill[0] + fill[2] {
                    let w = (fill[0] + fill[2] - x).min(16.0);
                    c.blit(
                        tex,
                        [x, y - piece, w, piece],
                        GuiBlitRegion::new([0.0, 16.0 - piece], [w as i32, piece as i32], [16, tex_h]),
                        color,
                        Blend::Textured,
                    )?;
                    x += w;
                }
                y -= piece;
            }
            Ok(())
        });
        if drawn.is_ok() {
            return;
        }
    }
    // A mod fluid: its sprite squares, cut to the tank.
    let size = rect[2].min(16.0);
    let _ = draw.with_scissor(fill, &mut |d: &mut dyn DrawContext| {
        let mut y = fill[1] + fill[3] - size;
        while y + size > fill[1] {
            let mut x = fill[0];
            while x < fill[0] + fill[2] {
                d.fluid(&fluid, [x, y], size);
                x += size;
            }
            y -= size;
        }
    });
}

fn fluid_label(host: &dyn ClientHost, tank: &Tank) -> String {
    if tank.is_empty() { "None".to_owned() } else { capitalize(&host.fluid_name(&tank.fluid)) }
}

/// `GuiCopterPack`.
pub(crate) fn copter_screen(_host: &dyn ClientHost, open: MenuScreenOpen<'_>) -> Option<MenuScreen> {
    if open.menu != MENU_COPTER {
        return None;
    }
    let wearing = open.extra.first().is_none_or(|b| *b != 0);
    let layout = MenuScreenLayout {
        width: 176.0,
        height: 166.0,
        slots: vec![
            Some(ScreenSlot { position: [44.0, 23.0], no_item_icon: None }),
            Some(ScreenSlot { position: [44.0, 53.0], no_item_icon: None }),
        ],
        inventory_x: 8.0,
        inventory_y: 84.0,
        title_label: None,
        inventory_label: None,
        own_background: true,
        ..MenuScreenLayout::default()
    };
    Some(
        MenuScreen::new(layout)
            .with_draw(move |host, frame, draw| {
                let o = frame.origin;
                sprite(draw, TEX_COPTER, o, [0.0, 0.0], [0.0, 0.0, 176.0, 166.0]);
                draw_button(draw, TEX_COPTER, &frame, wearing);
                let mut inv = Copter::read(&client_data(host, wearing));
                if let Some(&amount) = frame.data.first() {
                    inv.fuel.amount = amount;
                }
                // GuiTank(8, 8, 72 high, 32 wide).
                draw_tank(draw, &inv.fuel, [o[0] + 8.0, o[1] + 8.0, 32.0, 72.0]);
                let filled = !inv.fuel.is_empty();
                let (x, mut y) = (o[0] + 71.0, o[1] + 8.0);
                for chunk in wrap(draw, &fluid_label(host, &inv.fuel), 100.0) {
                    draw.text(&chunk, [x, y], TEXT, false);
                    y += 10.0;
                }
                draw.text(&if filled { inv.fuel.amount.to_string() } else { "0".to_owned() }, [x, y], TEXT, false);
                y += 10.0;
                draw.text(&inv.fuel.capacity.to_string(), [x, y], TEXT, false);
                y += 10.0;
                if filled {
                    let rate = fuel::rate(&inv.fuel.fluid).map_or("0".to_owned(), |r| format!("{r:?}"));
                    draw.text(&format!("Consumption: {rate}"), [x, y + 5.0], TEXT, false);
                }
            })
            .with_click(|_, frame, right| (!right && in_button(&frame)).then_some(BUTTON_ID))
            .with_tooltip(move |_, frame, slot, lines| {
                if SHOW_GUI_TOOLTIPS && slot.is_none() && lines.is_empty() && in_button(&frame) {
                    let key = if wearing { "copter.unequip" } else { "copter.equip" };
                    lines.push((Text::translate(format!("adventurebackpack:tooltips.{key}"), Vec::new()), u32::MAX));
                }
            }),
    )
}

/// `FontRenderer.listFormattedStringToWidth`: words wrapped to `width`.
fn wrap(draw: &dyn DrawContext, text: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let candidate = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
        if !line.is_empty() && draw.text_width(&candidate) > width {
            lines.push(std::mem::take(&mut line));
            line = word.to_owned();
        } else {
            line = candidate;
        }
    }
    lines.push(line);
    lines
}

/// `GuiCoalJetpack`.
pub(crate) fn jetpack_screen(_host: &dyn ClientHost, open: MenuScreenOpen<'_>) -> Option<MenuScreen> {
    if open.menu != MENU_JETPACK {
        return None;
    }
    let wearing = open.extra.first().is_none_or(|b| *b != 0);
    let layout = MenuScreenLayout {
        width: 176.0,
        height: 166.0,
        slots: vec![
            Some(ScreenSlot { position: [30.0, 22.0], no_item_icon: None }),
            Some(ScreenSlot { position: [30.0, 52.0], no_item_icon: None }),
            Some(ScreenSlot { position: [77.0, 64.0], no_item_icon: None }),
        ],
        inventory_x: 8.0,
        inventory_y: 84.0,
        title_label: None,
        inventory_label: None,
        own_background: true,
        ..MenuScreenLayout::default()
    };
    // GuiCoalJetpack.boiling: the bubbles' width, one pixel a frame.
    let mut boiling_px = 0.0f32;
    Some(
        MenuScreen::new(layout)
            .with_draw(move |host, frame, draw| {
                let o = frame.origin;
                sprite(draw, TEX_JETPACK, o, [0.0, 0.0], [0.0, 0.0, 176.0, 166.0]);
                draw_button(draw, TEX_JETPACK, &frame, wearing);
                let mut inv = Jetpack::read(&client_data(host, wearing));
                if let &[water, steam, temperature, burn, current, boiling, ..] = frame.data {
                    inv.water.amount = water;
                    inv.steam.amount = steam;
                    inv.temperature = temperature;
                    inv.burn_ticks = burn;
                    inv.current_burn = current;
                    inv.boiling = boiling != 0;
                }
                if inv.boiling && inv.steam.amount < inv.steam.capacity && inv.water.amount > 0 {
                    if boiling_px < 83.0 {
                        sprite(draw, TEX_JETPACK, o, [28.0, 40.0], [50.0, 172.0, boiling_px, 37.0]);
                        boiling_px += 1.0;
                    } else {
                        boiling_px = 0.0;
                    }
                }
                if inv.burn_ticks > 0 {
                    let i1 = Jetpack::burn_scaled(inv.burn_ticks, inv.current_burn, 13) as f32;
                    sprite(draw, TEX_JETPACK, o, [78.0, 48.0 + 12.0 - i1], [176.0, 12.0 - i1, 14.0, i1 + 1.0]);
                }
                let h = ((72.0 / jetpack::MAX_TEMPERATURE as f32) * inv.temperature as f32).round().clamp(0.0, 72.0);
                sprite(draw, TEX_JETPACK, o, [139.0, 8.0 + (72.0 - h)], [40.0, 167.0 + (72.0 - h), 5.0, h]);
                // GuiTank(8, 8, 72, 16) and (116, 8, 72, 16).
                draw_tank(draw, &inv.water, [o[0] + 8.0, o[1] + 8.0, 16.0, 72.0]);
                let mut steam_shown = inv.steam.clone();
                if !steam_shown.is_empty() {
                    steam_shown.fluid = super::jetpack::steam_fluid(host).to_owned();
                }
                draw_tank(draw, &steam_shown, [o[0] + 116.0, o[1] + 8.0, 16.0, 72.0]);
                let water = format!("{}-{}", if inv.water.amount > 0 { capitalize(fuel::java_name(&inv.water.fluid)) } else { "None".to_owned() }, inv.water.amount);
                draw.text_scaled(&water, [o[0] + 70.0, o[1] + 10.0], 0.7, TEXT, false);
                let steam = format!("{}-{}", if inv.steam.amount > 0 { capitalize(fuel::java_name(&inv.steam.fluid)) } else { "None".to_owned() }, inv.steam.amount);
                draw.text_scaled(&steam, [o[0] + 70.0, o[1] + 20.0], 0.7, TEXT, false);
                draw.text_scaled(&format!("{} C", inv.temperature), [o[0] + 145.0, o[1] + 8.0], 0.9, TEXT, false);
            })
            .with_click(|_, frame, right| (!right && in_button(&frame)).then_some(BUTTON_ID))
            .with_tooltip(move |_, frame, slot, lines| {
                if SHOW_GUI_TOOLTIPS && slot.is_none() && lines.is_empty() && in_button(&frame) {
                    let key = if wearing { "jetpack.unequip" } else { "jetpack.equip" };
                    lines.push((Text::translate(format!("adventurebackpack:tooltips.{key}"), Vec::new()), u32::MAX));
                }
            }),
    )
}

pub(crate) fn register(r: &mut dyn Registrar) {
    r.menu_part(MENU_COPTER, FlightMenu);
    r.menu_part(MENU_JETPACK, FlightMenu);
    let _ = r.register_menu_screen(MENU_COPTER, Arc::new(copter_screen));
    let _ = r.register_menu_screen(MENU_JETPACK, Arc::new(jetpack_screen));
}

pub(crate) struct FlightMenu;

#[mod_api::sunrise_part]
impl MenuPart for FlightMenu {
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        slot_rules(host, event);
    }

    fn menu_slot_changed(&self, host: &mut dyn ServerHost, event: &mut MenuSlotChangedEvent<'_>) {
        slot_changed(host, event);
    }

    fn menu_removed(&self, host: &mut dyn ServerHost, event: &mut MenuRemovedEvent<'_>) {
        removed(host, event);
    }

    fn menu_button_valid(&self, _host: &dyn Host, event: &mut MenuButtonValidEvent<'_>) -> Flow {
        if event.block.is_none() { Flow::Cancel } else { Flow::Continue }
    }

    fn menu_button(&self, event: &mut MenuButtonEvent<'_>) {
        let (player, id) = (event.context.player, event.context.id);
        button(event.subject.host(), player, id);
    }
}
