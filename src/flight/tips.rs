//! `ItemCopterPack.addInformation` / `ItemCoalJetpack.addInformation` with the `TipUtils` formats they use.

use super::fuel;
use crate::core::{self, copter, jetpack, Tank};
use mod_api::*;
use mod_api::text::TextContent;

/// Worker A's toggle key (`Keybindings.toggleActions`), shown by its binding.
const ACTION_KEY: &str = "keys.adventureBackpack.toggleActions";

fn coloured(text: Text, color: &str) -> Text {
    let mut t = text;
    t.style.color = Some(color.to_owned());
    t
}

/// `TipUtils.l10n`: `adventurebackpack:tooltips.<tip>`.
fn l10n(tip: &str) -> Text {
    Text::translate(format!("adventurebackpack:tooltips.{tip}"), Vec::new())
}

fn gray(t: Text) -> Text {
    coloured(t, "gray")
}

/// `TipUtils.whiteFormat`.
fn white(t: Text) -> Text {
    coloured(t, "white")
}

/// `TipUtils.holdShift` / `holdCtrl`: `<Hold Shift>` in white italics.
fn hold(shift: bool) -> Text {
    let mut t = white(Text::literal("<").append(l10n(if shift { "hold.shift" } else { "hold.ctrl" })).append(Text::literal(">")));
    t.style.italic = Some(true);
    t
}

/// `TipUtils.emptyFormat`.
fn empty() -> Text {
    let mut t = coloured(l10n("empty"), "dark_gray");
    t.style.italic = Some(true);
    t
}

/// `TipUtils.tankTooltip(tank, attachName)`.
fn tank_tip(host: &dyn ClientHost, tank: &Tank, attach_name: bool) -> Text {
    let amount = tank.amount.max(0);
    let mut out = if amount == tank.capacity {
        white(Text::literal(amount.to_string()))
    } else if amount == 0 {
        empty()
    } else {
        Text::literal(amount.to_string())
    };
    if amount > 0 {
        out = out.append(Text::literal(format!("/{}", tank.capacity)));
    }
    if !tank.is_empty() {
        if attach_name {
            let name = tank.fluid.to_lowercase();
            let color = if name.contains("lava") || name.contains("fire") {
                "red"
            } else if name.contains("water") {
                "blue"
            } else if name.contains("oil") {
                "dark_gray"
            } else if name.contains("fuel") || name.contains("creosote") {
                "yellow"
            } else if name.contains("milk") {
                "white"
            } else if name.contains("xpjuice") {
                "green"
            } else {
                "gray"
            };
            out = out.append(Text::literal(" ")).append(coloured(Text::literal(host.fluid_name(&tank.fluid)), color));
        } else {
            out = out.append(Text::literal(" "));
        }
    }
    out
}

fn key_text() -> Text {
    white(Text::new(TextContent::Keybind(ACTION_KEY.to_owned())))
}

/// `TipUtils.pressShiftKeyFormat(actionKeyFormat())` / `pressKeyFormat`.
fn press(shift: bool) -> Text {
    let mut t = l10n("press").append(Text::literal(if shift { " Shift+'" } else { " '" }));
    t = t.append(key_text()).append(Text::literal("' "));
    gray(t)
}

/// `TipUtils.slotStackTooltip`: the fuel slot's stack, `Name (count)`.
fn slot_tip(host: &dyn ClientHost, data: &Compound, slot: usize) -> Text {
    let Some(stack) = super::jetpack::inv_get(host, data, slot) else { return empty() };
    let name = host.hover_name(&stack).unwrap_or_else(|_| Text::literal("?"));
    let max = host.max_stack_size(stack.item()).unwrap_or(64);
    let count = if stack.count() == max { white(Text::literal(stack.count().to_string())) } else { Text::literal(stack.count().to_string()) };
    name.append(Text::literal(" (")).append(count).append(Text::literal(")"))
}

fn push(lines: &mut HookList<'_, (Text, u32), TextFormError>, t: Text) {
    let _ = lines.push((gray(t), u32::MAX));
}

fn footer(lines: &mut HookList<'_, (Text, u32), TextFormError>, ctrl: bool) {
    if ctrl {
        push(lines, Text::literal(""));
    } else {
        push(lines, hold(false));
    }
}

/// `ItemCopterPack.addInformation`.
pub(crate) fn copter(host: &dyn ClientHost, event: &mut TooltipEvent<'_, '_>) {
    let m = host.modifiers();
    let (shift, ctrl) = (m.shift(), m.control());
    let data = event.stack.get(&core::WearableData).unwrap_or_default();
    if shift {
        let tank = Tank::read(&core::get_compound(&data, copter::TAG_FUEL_TANK), copter::FUEL_CAPACITY);
        push(event.lines, l10n("copter.tank.fuel").append(Text::literal(": ")).append(tank_tip(host, &tank, true)));
        let rate = match (!tank.is_empty()).then(|| fuel::rate(&tank.fluid)).flatten() {
            Some(r) => Text::literal(format!("x{r:.2}")),
            None => coloured(Text::literal("-"), "dark_gray"),
        };
        push(event.lines, l10n("copter.rate.fuel").append(Text::literal(": ")).append(rate));
        footer(event.lines, ctrl);
    } else if !ctrl {
        push(event.lines, hold(true));
    }
    if ctrl {
        push(event.lines, l10n("max.altitude").append(Text::literal(": ")).append(white(Text::literal("250 "))).append(l10n("meters")));
        push(event.lines, press(true).append(l10n("copter.key.onoff1")));
        push(event.lines, l10n("copter.key.onoff2").append(Text::literal(" ")).append(l10n("on")));
        push(event.lines, press(false).append(l10n("copter.key.hover1")));
        push(event.lines, l10n("copter.key.hover2"));
    }
}

/// `ItemCoalJetpack.addInformation`.
pub(crate) fn jetpack(host: &dyn ClientHost, event: &mut TooltipEvent<'_, '_>) {
    let m = host.modifiers();
    let (shift, ctrl) = (m.shift(), m.control());
    let data = event.stack.get(&core::WearableData).unwrap_or_default();
    if shift {
        push(event.lines, l10n("jetpack.fuel").append(Text::literal(": ")).append(slot_tip(host, &data, jetpack::FUEL_SLOT)));
        let water = Tank::read(&core::get_compound(&data, jetpack::TAG_WATER_TANK), jetpack::WATER_CAPACITY);
        push(event.lines, l10n("jetpack.tank.water").append(Text::literal(": ")).append(tank_tip(host, &water, true)));
        let steam = Tank::read(&core::get_compound(&data, jetpack::TAG_STEAM_TANK), jetpack::STEAM_CAPACITY);
        // Steam is technically water: its name is set by hand.
        let mut line = l10n("jetpack.tank.steam").append(Text::literal(": ")).append(tank_tip(host, &steam, false));
        if steam.amount > 0 {
            line = line.append(coloured(l10n("steam"), "aqua"));
        }
        push(event.lines, line);
        footer(event.lines, ctrl);
    } else if !ctrl {
        push(event.lines, hold(true));
    }
    if ctrl {
        push(event.lines, l10n("max.altitude").append(Text::literal(": ")).append(white(Text::literal("185 "))).append(l10n("meters")));
        push(event.lines, press(true).append(l10n("jetpack.key.onoff1")));
        push(event.lines, l10n("jetpack.key.onoff2").append(Text::literal(" ")).append(l10n("on")));
    }
}
