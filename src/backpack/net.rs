//! The keys and the packets: `Keybindings` (openInventory, toggleActions), `KeyInputEventHandler`,
//! `ClientEventHandler.mouseWheelDetect`, and on the server `GUIPacket`, `WearableModePacket`, `CycleToolPacket`,
//! `SyncPropertiesPacket` with the backpack parts of `ServerActions` (cycleTool, toggleToolCycling). The client
//! sends one channel, `adventurebackpack:actions`, two bytes a message; the server checks everything again and
//! acts in the player's tick (a payload handler can't edit a player).

use super::menu::Source;
use crate::core::*;
use crate::wearing::{self, WearableKind};
use mod_api::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub(crate) const CHANNEL: &str = "adventurebackpack:actions";

/// `Keybindings`: both unbound by default, as GTNH ships them.
pub(crate) const KEY_OPEN_INVENTORY: &str = "open_inventory";
pub(crate) const KEY_TOGGLE_ACTIONS: &str = "toggle_actions";
const KEYS_CATEGORY: &str = "keys.adventureBackpack.category";

// The messages' first byte.
const M_GUI_WEARING: u8 = 0;
const M_GUI_HOLDING: u8 = 1;
const M_GUI_COPTER: u8 = 2;
const M_GUI_JETPACK: u8 = 3;
const M_CYCLING: u8 = 4;
const M_NIGHT_VISION: u8 = 5;
const M_CYCLE_TOOL: u8 = 6;
const M_COPTER_ON_OFF: u8 = 7;
const M_COPTER_TOGGLE: u8 = 8;
const M_JETPACK_ON_OFF: u8 = 9;
const M_HOSE_TANK: u8 = 10;
const M_HOSE_SWITCH: u8 = 11;
const M_SYNC: u8 = 12;

/// What the server does for a player at their next tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// A client message: its two bytes.
    Message(u8, u8),
    /// A click on a placed backpack.
    OpenTile(String, [i32; 3]),
    /// Using the held backpack in the air (`onItemRightClick`).
    OpenHolding,
    /// One of the menu's buttons (equip, unequip, sleeping bag).
    Button(u8),
}

static INBOX: Mutex<Option<HashMap<u128, Vec<Action>>>> = Mutex::new(None);

/// Queues `action` for `player`'s next tick (at most 16 waiting).
pub(crate) fn queue(player: u128, action: Action) {
    let mut g = INBOX.lock().unwrap_or_else(|e| e.into_inner());
    let list = g.get_or_insert_with(HashMap::new).entry(player).or_default();
    if list.len() < 16 && !list.contains(&action) {
        list.push(action);
    }
}

fn take(player: u128) -> Vec<Action> {
    let mut g = INBOX.lock().unwrap_or_else(|e| e.into_inner());
    g.as_mut().and_then(|m| m.remove(&player)).unwrap_or_default()
}

struct Handler;

impl IPayloadHandler for Handler {
    fn handle(&self, payload: PayloadBytes, cx: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        if let Ok(player) = cx.player()
            && let [a, b] = payload.0[..]
        {
            queue(player.uuid(), Action::Message(a, b));
        }
        Ok(())
    }
}

pub(crate) fn register(r: &mut dyn Registrar) {
    for (id, label) in [
        (KEY_OPEN_INVENTORY, "keys.adventureBackpack.openInventory"),
        (KEY_TOGGLE_ACTIONS, "keys.adventureBackpack.toggleActions"),
    ] {
        r.register_key_mapping(
            KeyRegistration::new(id, "key.keyboard.unknown").label(label).category(KEYS_CATEGORY).context(KeyConflictContext::InGame),
        );
    }
    let mut payloads = r.payload_handlers();
    let mut reg = payloads.registrar("1");
    reg.play_to_server(PayloadId(CHANNEL.into()), Arc::new(Handler));
}

// ---- Server

/// Runs `player`'s waiting actions (called from the player's tick).
pub(crate) fn run(host: &mut dyn ServerHost, player: u128) {
    for action in take(player) {
        match action {
            Action::Message(code, arg) => message(host, player, code, arg),
            Action::OpenTile(dim, pos) => {
                let _ = super::menu::open(host, player, Source::Tile, Some((dim, pos)));
            }
            Action::OpenHolding => {
                let _ = super::menu::open(host, player, Source::Holding, None);
            }
            Action::Button(b) => button(host, player, b as i32),
        }
    }
}

fn holding_backpack(host: &mut dyn ServerHost, player: u128) -> bool {
    ItemPlace::PlayerHand { player, hand: Hand::Main }
        .with_stack(host, |v| v.item())
        .is_some_and(|k| k.id(&*host) == Some(BACKPACK))
}

fn message(host: &mut dyn ServerHost, player: u128, code: u8, arg: u8) {
    let worn = super::wear::worn_brief(host, player).map(|(k, _)| k);
    match code {
        // GUIPacket
        M_GUI_WEARING if worn == Some(WearableKind::Backpack) => {
            let _ = super::menu::open(host, player, Source::Wearing, None);
        }
        M_GUI_HOLDING if holding_backpack(host, player) => {
            let _ = super::menu::open(host, player, Source::Holding, None);
        }
        M_GUI_COPTER if worn == Some(WearableKind::Copter) => {
            let _ = crate::flight::open_copter_gui(host, player, true);
        }
        M_GUI_JETPACK if worn == Some(WearableKind::Jetpack) => {
            let _ = crate::flight::open_jetpack_gui(host, player, true);
        }
        // WearableModePacket
        M_CYCLING if worn == Some(WearableKind::Backpack) => toggle_cycling(host, player),
        M_NIGHT_VISION if worn == Some(WearableKind::Backpack) => crate::abilities::toggle_night_vision(host, player),
        M_COPTER_ON_OFF if worn == Some(WearableKind::Copter) => crate::flight::toggle_copter(host, player, 0),
        M_COPTER_TOGGLE if worn == Some(WearableKind::Copter) => crate::flight::toggle_copter(host, player, 1),
        M_JETPACK_ON_OFF if worn == Some(WearableKind::Jetpack) => crate::flight::toggle_jetpack(host, player),
        // CycleToolPacket
        M_CYCLE_TOOL if worn == Some(WearableKind::Backpack) => cycle_tool(host, player, arg != 0),
        M_HOSE_TANK => crate::fluids::hose::hose_toggle_tank(host, player),
        M_HOSE_SWITCH => crate::fluids::hose::hose_switch_mode(host, player, arg != 0),
        // SyncPropertiesPacket
        M_SYNC => super::wear::resync(host, player),
        _ => {}
    }
}

/// The menu's equip, unequip and sleeping bag buttons (GuiWithTanks.mouseClicked, GuiAdvBackpack.mouseClicked).
fn button(host: &mut dyn ServerHost, player: u128, id: i32) {
    let Some(s) = super::menu::session(player) else { return };
    match (id, s.source) {
        (super::menu::BUTTON_EQUIP, Source::Holding) => super::wear::equip_held(host, player),
        (super::menu::BUTTON_UNEQUIP, Source::Wearing) => super::wear::unequip(host, player),
        (super::menu::BUTTON_BED, Source::Tile) => {
            let pos = s.tile.as_ref().map(|(_, p)| *p);
            super::menu::close_for(host, player);
            if let Some(pos) = pos {
                let _ = crate::sleeping::deploy_from_backpack(host, player, pos);
            }
        }
        (super::menu::BUTTON_BED, Source::Wearing) if super::PORTABLE_SLEEPING_BAG => {
            super::menu::close_for(host, player);
            let _ = crate::sleeping::deploy_portable(host, player);
        }
        _ => {}
    }
}

/// `ServerActions.toggleToolCycling`.
fn toggle_cycling(host: &mut dyn ServerHost, player: u128) {
    if !super::ENABLE_TOOLS_CYCLING {
        return;
    }
    let Some(mut stack) = wearing::worn(host, player) else { return };
    let mut data = super::data::data_of(&stack);
    let disabled = !get_bool(&data, TAG_DISABLE_CYCLING);
    set_bool(&mut data, TAG_DISABLE_CYCLING, disabled);
    if stack.set(&WearableData, data).is_ok() && wearing::set_worn(host, player, Some(&stack)) {
        let msg = if disabled { "adventurebackpack:messages.cycling.off" } else { "adventurebackpack:messages.cycling.on" };
        super::wear::tell(host, player, msg);
    }
}

/// `ServerActions.cycleTool`: the held tool and the backpack's upper (wheel up) or lower tool trade places.
fn cycle_tool(host: &mut dyn ServerHost, player: u128, wheel_up: bool) {
    let Some(p) = host.player(player) else { return };
    let Some(slot) = p.selected_slot(&*host) else { return };
    let place = ItemPlace::PlayerSlot { player, slot: slot as i32 };
    let Some(held) = place.with_stack(host, |v| v.project()).flatten() else { return };
    if !super::slots::is_valid_tool(&*host, &held) {
        return;
    }
    let Some(mut worn) = wearing::worn(host, player) else { return };
    let data = super::data::data_of(&worn);
    if get_bool(&data, TAG_DISABLE_CYCLING) {
        return;
    }
    // The worn backpack's own menu can't be open while the player scrolls; any other one has no part in this.
    let mut pack = super::data::Pack::load(&*host, &data);
    let tool_slot = if wheel_up { TOOL_UPPER } else { TOOL_LOWER };
    let from_pack = pack.slots[tool_slot].take();
    pack.slots[tool_slot] = Some(held);
    if worn.set(&WearableData, pack.save(&*host)).is_err() || !wearing::set_worn(host, player, Some(&worn)) {
        return;
    }
    let _ = p.set_inventory_slot(host, slot as u32, from_pack);
}

// ---- Client (KeyInputEventHandler, ClientEventHandler)

fn send(host: &mut dyn ClientHost, a: u8, b: u8) {
    let _ = host.send_payload_to_server(&PayloadId(CHANNEL.to_owned()), PayloadBytes(vec![a, b]));
}

/// What the local player wears, and the worn backpack's skin and cycling switch, from the synced attachment.
fn client_worn(host: &mut dyn ClientHost, player: u128) -> Option<(WearableKind, u8, bool)> {
    let k = wearable_key()?;
    let h: &mut dyn Host = host;
    k.get_existing(h, Holder::Player(player), |v| {
        let nbt = v?;
        let id = match nbt.get(&key("id")) {
            Some(Tag::String(s)) => s.to_string_lossy(),
            _ => return None,
        };
        let kind = wearing::kind_of_id(&id)?;
        let data = crate::wearing::wearable_data_of(nbt);
        Some((kind, get_byte(&data, TAG_TYPE) as u8, get_bool(&data, TAG_DISABLE_CYCLING)))
    })
    .ok()
    .flatten()
}

fn held_id(host: &dyn ClientHost, p: PlayerRef) -> Option<String> {
    let slot = p.selected_slot(host)? as u32;
    p.with_inventory(host, |view| view.get(slot).and_then(|s| s.item().id(host).map(str::to_owned))).flatten()
}

/// `KeyInputEventHandler.onInput`, each client tick.
pub(crate) fn client_tick(host: &mut dyn ClientHost) {
    let inventory = host.mod_key_mapping(NS, KEY_OPEN_INVENTORY).is_ok_and(|m| m.consume_click(host).unwrap_or(false));
    let action = host.mod_key_mapping(NS, KEY_TOGGLE_ACTIONS).is_ok_and(|m| m.consume_click(host).unwrap_or(false));
    if !inventory && !action {
        return;
    }
    let Some(p) = host.local_player() else { return };
    let uuid = p.uuid();
    let sneaking = p.entity().is_shift_key_down(&*host).unwrap_or(false);
    let worn = client_worn(host, uuid);
    let held = held_id(&*host, p).unwrap_or_default();
    let kind = worn.map(|w| w.0);
    if inventory && host.playing() {
        send(host, M_SYNC, 0);
        if sneaking {
            if held == BACKPACK {
                send(host, M_GUI_HOLDING, 0);
            }
        } else if kind == Some(WearableKind::Backpack) {
            send(host, M_GUI_WEARING, 0);
        } else if held == BACKPACK {
            send(host, M_GUI_HOLDING, 0);
        } else if kind == Some(WearableKind::Copter) {
            send(host, M_GUI_COPTER, 0);
        } else if kind == Some(WearableKind::Jetpack) {
            send(host, M_GUI_JETPACK, 0);
        }
    }
    if action {
        if held == HOSE {
            send(host, M_HOSE_TANK, 0);
        } else if let Some((k, meta, _)) = worn {
            match k {
                WearableKind::Backpack => {
                    if sneaking {
                        if crate::types::by_meta(meta).night_vision {
                            send(host, M_NIGHT_VISION, 0);
                        }
                    } else {
                        send(host, M_CYCLING, 0);
                    }
                }
                WearableKind::Copter => send(host, if sneaking { M_COPTER_ON_OFF } else { M_COPTER_TOGGLE }, 0),
                WearableKind::Jetpack => {
                    if sneaking {
                        send(host, M_JETPACK_ON_OFF, 0);
                    }
                }
            }
        }
    }
}

/// `ClientEventHandler.mouseWheelDetect`: sneaking with a tool in hand and a backpack on, the wheel swaps the tool
/// with the backpack's tool slots; with the hose, it switches the hose's mode. True when the scroll was used.
pub(crate) fn scrolled(host: &mut dyn ClientHost, delta: f64) -> bool {
    if delta == 0.0 {
        return false;
    }
    let Some(p) = host.local_player() else { return false };
    if !p.entity().is_shift_key_down(&*host).unwrap_or(false) {
        return false;
    }
    let Some((WearableKind::Backpack, _, disabled)) = client_worn(host, p.uuid()) else { return false };
    let Some(slot) = p.selected_slot(&*host) else { return false };
    let held = p.with_inventory(&*host, |view| view.get(slot as u32).and_then(|s| s.project())).flatten();
    let Some(held) = held else { return false };
    let up = u8::from(delta > 0.0);
    if super::ENABLE_TOOLS_CYCLING && !disabled && super::slots::is_valid_tool(&*host, &held) {
        send(host, M_CYCLE_TOOL, up);
        return true;
    }
    if held.item().id(&*host) == Some(HOSE) {
        send(host, M_HOSE_SWITCH, up);
        return true;
    }
    false
}
