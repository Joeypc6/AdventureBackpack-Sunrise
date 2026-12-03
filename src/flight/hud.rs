//! `GuiOverlay` (the tanks overlay: the worn backpack's two tanks with its tools and the hose's tank, the copter's
//! fuel tank, the jetpack's water and steam) and `DashboardHud` (its bounds; Sunrise has no Dashboard HUD editor, so
//! the positions are `ConfigHandler`'s defaults).
//!
//! The draw reads only [`Seen`], copied once a client tick from the synced `adventurebackpack:wearable` attachment
//! (a draw hook can't read attachments, and this keeps a frame free of decoding).

use super::gui::draw_tank;
use crate::core::{self, jetpack, copter, Tank};
use crate::wearing::{self, WearableKind};
use mod_api::*;
use std::sync::Mutex;

const OVERLAY: &str = "adventurebackpack:gui/overlay";
/// `GuiOverlay.TANK_WIDTH` / `TANK_HEIGHT`.
pub(crate) const TANK_WIDTH: f32 = 10.0;
pub(crate) const TANK_HEIGHT: f32 = 23.0;

/// `ConfigHandler`'s graphics defaults.
const TANKS_OVERLAY: bool = true;
const TANKS_OVERLAY_RIGHT: bool = true;
const TANKS_OVERLAY_BOTTOM: bool = true;
const TANKS_OVERLAY_INDENT_H: f32 = 2.0;
const TANKS_OVERLAY_INDENT_V: f32 = 1.0;
const ENABLE_TOOLS_RENDER: bool = true;

/// What the local player wears, as last synced.
#[derive(Clone, Default)]
pub(crate) struct Seen {
    pub kind: Option<WearableKind>,
    pub data: Compound,
    pub tanks: Vec<Tank>,
    pub tools: [Option<ItemStack>; 2],
    /// `ItemHose.getHoseTank` of the held hose, -1 for none.
    pub hose_tank: i32,
}

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

/// The `minecraft:custom_data` component (Java's `stackTagCompound`).
struct CustomData;
impl Component for CustomData {
    type Value = Compound;
    fn id(&self) -> &str {
        "minecraft:custom_data"
    }
    fn decode(&self, value: &Tag) -> Option<Compound> {
        match value {
            Tag::Compound(c) => Some(c.clone()),
            _ => None,
        }
    }
    fn encode(&self, value: Compound) -> Tag {
        Tag::Compound(value)
    }
}

/// The worn copter's or jetpack's data as the client has it (the screens read it).
pub(crate) fn worn_data() -> Option<Compound> {
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|s| s.kind.is_some()).map(|s| s.data.clone())
}

/// `ItemHose.getHoseTank`: the hose's `tank` in its custom data (worker C's hose keeps Java's key), -1 for none.
fn hose_tank(host: &dyn ClientHost, p: PlayerRef) -> i32 {
    let Some(slot) = p.selected_slot(host) else { return -1 };
    let held = p.with_inventory(host, |view| view.get(slot as u32).and_then(|s| s.project())).flatten();
    let Some(stack) = held.filter(|s| super::fluid_io::id_of(host, s.item()) == core::HOSE) else { return -1 };
    stack.get(&CustomData).map_or(-1, |c| core::get_int(&c, "tank"))
}

/// Each client tick: copy what the HUD and the screens need. `nbt` is the local player's worn stack compound.
pub(crate) fn client_tick(host: &dyn ClientHost, player: PlayerRef, nbt: &Compound) {
    let kind = wearing::kind_of_id(&wearing::worn_id_of(nbt));
    let data = wearing::wearable_data_of(nbt);
    {
        // Unchanged since the last tick: only the held hose can differ.
        let mut g = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = g.as_mut()
            && s.kind == kind
            && s.data == data
        {
            if kind == Some(WearableKind::Backpack) {
                s.hose_tank = hose_tank(host, player);
            }
            return;
        }
    }
    let mut seen = Seen { kind, hose_tank: -1, ..Seen::default() };
    match kind {
        Some(WearableKind::Backpack) => {
            seen.tanks = vec![
                Tank::read(&core::get_compound(&data, core::TAG_LEFT_TANK), core::BASIC_TANK_CAPACITY),
                Tank::read(&core::get_compound(&data, core::TAG_RIGHT_TANK), core::BASIC_TANK_CAPACITY),
            ];
            if ENABLE_TOOLS_RENDER {
                seen.tools = [
                    super::jetpack::inv_get(host, &data, core::TOOL_UPPER),
                    super::jetpack::inv_get(host, &data, core::TOOL_LOWER),
                ];
            }
            seen.hose_tank = hose_tank(host, player);
        }
        Some(WearableKind::Copter) => {
            seen.tanks = vec![Tank::read(&core::get_compound(&data, copter::TAG_FUEL_TANK), copter::FUEL_CAPACITY)];
        }
        Some(WearableKind::Jetpack) => {
            let mut steam = Tank::read(&core::get_compound(&data, jetpack::TAG_STEAM_TANK), jetpack::STEAM_CAPACITY);
            if !steam.is_empty() {
                steam.fluid = super::jetpack::steam_fluid(host).to_owned();
            }
            seen.tanks = vec![Tank::read(&core::get_compound(&data, jetpack::TAG_WATER_TANK), jetpack::WATER_CAPACITY), steam];
        }
        None => {}
    }
    seen.data = data;
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(seen);
}

pub(crate) fn clear() {
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// `GuiOverlay.getTanksX` / `getTanksY`.
pub(crate) fn tanks_x(screen_width: f32) -> f32 {
    if TANKS_OVERLAY_RIGHT { screen_width - TANK_WIDTH * 2.0 - TANKS_OVERLAY_INDENT_H } else { TANKS_OVERLAY_INDENT_H }
}
pub(crate) fn tanks_y(screen_height: f32) -> f32 {
    if TANKS_OVERLAY_BOTTOM { screen_height - TANK_HEIGHT - TANKS_OVERLAY_INDENT_V } else { TANKS_OVERLAY_INDENT_V }
}

fn frame(draw: &mut dyn DrawContext, x: f32, y: f32, u: f32) {
    draw.sprite(OVERLAY, [u, 0.0, TANK_WIDTH, TANK_HEIGHT], [x, y, TANK_WIDTH, TANK_HEIGHT], None);
}

/// `GuiOverlay.onRenderExperienceBar`'s tanks part.
pub(crate) fn draw(host: &dyn ClientHost, draw: &mut dyn DrawContext) {
    if !TANKS_OVERLAY || host.hud_mode() != HudMode::AllVisible {
        return;
    }
    let Some(seen) = SEEN.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
    let Some(kind) = seen.kind else { return };
    let [w, h] = draw.size();
    let x = tanks_x(w);
    let y = tanks_y(h);
    let mut tank_x = x;
    if seen.tanks.len() == 1 && TANKS_OVERLAY_RIGHT {
        // The copter: its lonely tank sticks to the window border.
        tank_x += TANK_WIDTH + 1.0;
    }
    for tank in &seen.tanks {
        frame(draw, tank_x, y, 10.0);
        draw_tank(draw, tank, [tank_x + 1.0, y + 1.0, TANK_WIDTH - 2.0, TANK_HEIGHT - 2.0]);
        tank_x += TANK_WIDTH + 1.0;
    }
    if kind == WearableKind::Backpack {
        // The hose's tank is drawn lit.
        let u = |i: i32| if seen.hose_tank == i { 0.0 } else { 10.0 };
        frame(draw, x, y, u(0));
        frame(draw, x + TANK_WIDTH + 1.0, y, u(1));
        if ENABLE_TOOLS_RENDER {
            let item_x = x - TANK_WIDTH;
            for (i, tool) in seen.tools.iter().enumerate() {
                if let Some(tool) = tool {
                    draw.item_stack(tool, [item_x, y + 8.0 * i as f32], 8.0);
                }
            }
        }
    }
}
