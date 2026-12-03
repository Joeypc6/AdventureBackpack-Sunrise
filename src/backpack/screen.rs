//! `GuiAdvBackpack`, `GuiWithTanks`, `GuiTank` and `GuiImageButtonNormal`: the backpack's screen, drawn from
//! `guiBackpackNew.png` (248 x 207), with its two tanks, its equip / unequip / sleeping bag button and their
//! tooltips. The tanks come from the menu's data (the server's numbers); the buttons are menu buttons.

use super::menu::{self, Source};
use super::slots::*;
use crate::core::*;
use mod_api::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const TEXTURE: &str = "adventurebackpack:gui/gui_backpack_new";
const W: f32 = 248.0;
const H: f32 = 207.0;

/// `GuiImageButtonNormal(5, 91, 18, 18)`: all three buttons sit there.
const BUTTON: [f32; 4] = [5.0, 91.0, 18.0, 18.0];
/// `GuiTank(25, 7, 100, 16)` and `GuiTank(207, 7, 100, 16)`: x, y, height, width.
const TANK_LEFT: [f32; 4] = [25.0, 7.0, 16.0, 100.0];
const TANK_RIGHT: [f32; 4] = [207.0, 7.0, 16.0, 100.0];

fn in_button(at: [f32; 2]) -> bool {
    BUTTON[0] <= at[0] && at[0] <= BUTTON[0] + BUTTON[2] && BUTTON[1] <= at[1] && at[1] <= BUTTON[1] + BUTTON[3]
}

fn in_tank(t: [f32; 4], at: [f32; 2]) -> bool {
    t[0] <= at[0] && at[0] <= t[0] + t[2] && t[1] <= at[1] && at[1] <= t[1] + t[3]
}

/// `ContainerBackpack.makeSlots`: where each backpack slot is drawn.
pub(crate) fn slot_position(slot: usize) -> [f32; 2] {
    match slot {
        s if s < INVENTORY_MAIN_SIZE => {
            let (row, col) = (s / BACK_COLUMNS, s % BACK_COLUMNS);
            [62.0 + 18.0 * col as f32, 7.0 + 18.0 * row as f32]
        }
        TOOL_UPPER => [44.0, 79.0],
        TOOL_LOWER => [44.0, 97.0],
        BUCKET_IN_LEFT => [6.0, 7.0],
        BUCKET_OUT_LEFT => [6.0, 37.0],
        BUCKET_IN_RIGHT => [226.0, 7.0],
        BUCKET_OUT_RIGHT => [226.0, 37.0],
        _ => [226.0, 97.0],
    }
}

/// `isBedButtonCase`: a placed backpack always; a worn one with Shift held (portableSleepingBag).
fn bed_case(host: &dyn ClientHost, source: Source) -> bool {
    source == Source::Tile || (super::PORTABLE_SLEEPING_BAG && source == Source::Wearing && host.modifiers().shift())
}

fn tank_of(data: &[i32], left: bool) -> (String, i32) {
    let (amount, name) = if left { (menu::D_LEFT_AMOUNT, menu::D_LEFT_NAME) } else { (menu::D_RIGHT_AMOUNT, menu::D_RIGHT_NAME) };
    (menu::decode_name(data, name), data.get(amount).copied().unwrap_or(0))
}

/// `GuiTank.drawMethodTwo`: the fluid from the bottom, one pixel per `capacity / height` mB.
fn draw_tank(draw: &mut dyn DrawContext, o: [f32; 2], rect: [f32; 4], fluid: &str, amount: i32) {
    if fluid.is_empty() || amount <= 0 {
        return;
    }
    let per_pixel = (BASIC_TANK_CAPACITY / rect[3] as i32).max(1);
    let h = ((amount / per_pixel) as f32).min(rect[3]);
    if h <= 0.0 {
        return;
    }
    let x = o[0] + rect[0];
    let bottom = o[1] + rect[1] + rect[3];
    let tiles = (h / rect[2]).ceil() as i32;
    let size = rect[2];
    let _ = draw.with_scissor([x, bottom - h, size, h], &mut |d: &mut dyn DrawContext| {
        for k in 0..tiles {
            d.fluid(fluid, [x, bottom - size * (k + 1) as f32], size);
        }
    });
}

fn lang(host: &dyn ClientHost, key: &str, english: &str) -> String {
    host.translate(key).unwrap_or_else(|| english.to_owned())
}

fn tip(host: &dyn ClientHost, k: &str, english: &str) -> String {
    lang(host, &format!("adventurebackpack:tooltips.{k}"), english)
}

/// `GuiTank.getTankTooltip`: the fluid's name (or empty) and `amount/4000`.
fn tank_tooltip(host: &dyn ClientHost, fluid: &str, amount: i32) -> Vec<String> {
    let name = if fluid.is_empty() || amount <= 0 { tip(host, "empty", "Empty") } else { host.fluid_name(fluid) };
    vec![name, format!("{}/{}", amount.max(0), BASIC_TANK_CAPACITY)]
}

/// The screen for one opening of a backpack menu.
pub(crate) fn create(_host: &dyn ClientHost, open: MenuScreenOpen<'_>) -> Option<MenuScreen> {
    let source = Source::of_menu(open.menu)?;
    if open.backing_slots != MENU_SLOTS {
        return None;
    }
    let layout = MenuScreenLayout {
        width: W,
        height: H,
        slots: (0..MENU_SLOTS).map(|i| Some(ScreenSlot { position: slot_position(i), no_item_icon: None })).collect(),
        inventory_x: 44.0,
        inventory_y: 125.0,
        own_labels: true,
        own_background: true,
        ..MenuScreenLayout::default()
    };
    Some(
        MenuScreen::new(layout)
            .with_draw(move |host, frame, draw| {
                let o = frame.origin;
                draw.sprite(TEXTURE, [0.0, 0.0, W, H], [o[0], o[1], W, H], None);
                // Buttons and their highlight.
                let hover = in_button(frame.at);
                let uv = if bed_case(host, source) {
                    Some([if hover { 20.0 } else { 1.0 }, 227.0])
                } else if source == Source::Wearing {
                    Some([if hover { 96.0 } else { 77.0 }, 227.0])
                } else if source == Source::Holding {
                    Some([if hover { 96.0 } else { 77.0 }, 208.0])
                } else {
                    None
                };
                if let Some([u, v]) = uv {
                    draw.sprite(TEXTURE, [u, v, BUTTON[2], BUTTON[3]], [o[0] + BUTTON[0], o[1] + BUTTON[1], BUTTON[2], BUTTON[3]], None);
                }
                let (lf, la) = tank_of(frame.data, true);
                let (rf, ra) = tank_of(frame.data, false);
                draw_tank(draw, o, TANK_LEFT, &lf, la);
                draw_tank(draw, o, TANK_RIGHT, &rf, ra);
            })
            .with_click(move |host, frame, right| {
                if right || !in_button(frame.at) {
                    return None;
                }
                if bed_case(host, source) {
                    Some(menu::BUTTON_BED)
                } else if source == Source::Wearing {
                    Some(menu::BUTTON_UNEQUIP)
                } else if source == Source::Holding {
                    Some(menu::BUTTON_EQUIP)
                } else {
                    None
                }
            })
            .with_tooltip(move |host, frame, slot, lines| {
                if !super::SHOW_GUI_TOOLTIPS || slot.is_some() || !lines.is_empty() {
                    return;
                }
                let mut own: Vec<String> = Vec::new();
                if in_tank(TANK_LEFT, frame.at) {
                    let (f, a) = tank_of(frame.data, true);
                    own.extend(tank_tooltip(host, &f, a));
                }
                if in_tank(TANK_RIGHT, frame.at) {
                    let (f, a) = tank_of(frame.data, false);
                    own.extend(tank_tooltip(host, &f, a));
                }
                if in_button(frame.at) {
                    if source == Source::Holding {
                        own.push(tip(host, "backpack.equip", "Equip"));
                    } else if bed_case(host, source) {
                        own.push(tip(host, "backpack.sleepingbag", "Sleeping bag"));
                    } else if source == Source::Wearing {
                        own.push(tip(host, "backpack.unequip.key1", "Unequip"));
                        own.push(tip(host, "backpack.unequip.key2", "Hold Shift to deploy the sleeping bag"));
                    }
                }
                lines.extend(own.into_iter().map(|l| (super::tooltip::legacy(&l), u32::MAX)));
            }),
    )
}

pub(crate) fn register(r: &mut dyn Registrar) {
    for m in menu::MENUS {
        let _ = r.register_menu_screen(m, Arc::new(create));
    }
}

static SPACE: AtomicBool = AtomicBool::new(false);

/// `GuiAdvBackpack.updateScreen`: holding Space tells the server (GUI_HOLDING_SPACE / GUI_NOT_HOLDING_SPACE).
pub(crate) fn client_tick(host: &mut dyn ClientHost) {
    let Some(menu) = host.local_player().and_then(|p| p.container_menu(&*host)) else { return };
    let ours = menu.kind(&*host).flatten().is_some_and(|k| Source::of_menu(&k).is_some());
    if !ours {
        SPACE.store(false, Ordering::Relaxed);
        // The key that opened the screen counts as held until it is let go.
        INVENTORY_KEY.store(true, Ordering::Relaxed);
        return;
    }
    let down = host.is_key_down("key.keyboard.space");
    if down != SPACE.swap(down, Ordering::Relaxed) {
        let _ = menu.click_button(host, if down { menu::BUTTON_SPACE_DOWN } else { menu::BUTTON_SPACE_UP });
    }
    // GuiWithTanks.keyTyped: the openInventory key closes the screen again.
    let bound = host
        .mod_key_mapping(NS, super::net::KEY_OPEN_INVENTORY)
        .ok()
        .and_then(|m| m.binding(&*host).ok().map(|(k, _)| k.to_owned()))
        .filter(|k| k != "key.keyboard.unknown");
    let inv_down = bound.is_some_and(|k| host.is_key_down(&k));
    if inv_down && !INVENTORY_KEY.swap(true, Ordering::Relaxed) {
        let _ = menu.close(host);
    } else if !inv_down {
        INVENTORY_KEY.store(false, Ordering::Relaxed);
    }
}

static INVENTORY_KEY: AtomicBool = AtomicBool::new(false);
