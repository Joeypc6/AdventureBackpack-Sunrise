//! `ItemAdventureBackpack.addInformation`, `TipUtils` and `Utils.getColoredSkinName`: the backpack's tooltip
//! (its skin; Shift: slots and tanks; Ctrl: tool cycling and night vision with their keys). Lines are built with
//! Java's `§` colour codes and turned into styled text.

use crate::core::*;
use mod_api::*;

/// A line with `§` codes as styled text (colours, bold, italic...).
pub(crate) fn legacy(line: &str) -> Text {
    let mut root = Text::literal("");
    let mut style = mod_api::text::TextStyle::default();
    let mut parts = line.split('§');
    if let Some(first) = parts.next()
        && !first.is_empty()
    {
        root = root.append(Text::literal(first));
    }
    for part in parts {
        let mut chars = part.chars();
        let Some(code) = chars.next() else { continue };
        let colour = match code.to_ascii_lowercase() {
            '0' => Some("black"),
            '1' => Some("dark_blue"),
            '2' => Some("dark_green"),
            '3' => Some("dark_aqua"),
            '4' => Some("dark_red"),
            '5' => Some("dark_purple"),
            '6' => Some("gold"),
            '7' => Some("gray"),
            '8' => Some("dark_gray"),
            '9' => Some("blue"),
            'a' => Some("green"),
            'b' => Some("aqua"),
            'c' => Some("red"),
            'd' => Some("light_purple"),
            'e' => Some("yellow"),
            'f' => Some("white"),
            _ => None,
        };
        match (colour, code.to_ascii_lowercase()) {
            (Some(c), _) => {
                style = mod_api::text::TextStyle::default();
                style.color = Some(c.to_owned());
            }
            (None, 'l') => style.bold = Some(true),
            (None, 'o') => style.italic = Some(true),
            (None, 'n') => style.underlined = Some(true),
            (None, 'm') => style.strikethrough = Some(true),
            (None, 'r') => style = mod_api::text::TextStyle::default(),
            _ => {}
        }
        let rest: String = chars.collect();
        if !rest.is_empty() {
            root = root.append(Text::literal(rest).with_style(style.clone()));
        }
    }
    root
}

const WHITE: &str = "§f";
const GRAY: &str = "§7";
const DARK_GRAY: &str = "§8";
const ITALIC: &str = "§o";

fn tr(host: &dyn ClientHost, key: &str) -> String {
    host.translate(key).unwrap_or_else(|| key.to_owned())
}

/// `TipUtils.l10n`.
fn l10n(host: &dyn ClientHost, tip: &str) -> String {
    tr(host, &format!("adventurebackpack:tooltips.{tip}"))
}

fn white(s: &str) -> String {
    format!("{WHITE}{s}{GRAY}")
}

fn hold(host: &dyn ClientHost, shift: bool) -> String {
    white(&format!("{ITALIC}<{}>", l10n(host, if shift { "hold.shift" } else { "hold.ctrl" })))
}

fn empty_format(host: &dyn ClientHost) -> String {
    format!("{DARK_GRAY}{ITALIC}{}", l10n(host, "empty"))
}

/// `TipUtils.inventoryTooltip`: the two tool slots as `[]` (white when filled) and the main slots used out of 48.
fn inventory_tooltip(data: &Compound) -> String {
    let mut used = 0;
    let (mut upper, mut lower) = (false, false);
    for slot in super::data::saved_slot_numbers(data) {
        match slot as usize {
            s if s < INVENTORY_MAIN_SIZE => used += 1,
            TOOL_UPPER => upper = true,
            TOOL_LOWER => lower = true,
            _ => {}
        }
    }
    let tool = |on: bool| format!("{}[]", if on { WHITE } else { DARK_GRAY });
    let main = match used {
        0 => format!("{DARK_GRAY}0"),
        n if n == INVENTORY_MAIN_SIZE => format!("{WHITE}{n}"),
        n => format!("{GRAY}{n}"),
    };
    format!("{}{} {main}/{INVENTORY_MAIN_SIZE}", tool(upper), tool(lower))
}

/// `TipUtils.tankTooltip`.
fn tank_tooltip(host: &dyn ClientHost, tank: &Tank) -> String {
    if tank.is_empty() {
        return empty_format(host);
    }
    let amount = if tank.amount == tank.capacity { format!("{WHITE}{}", tank.amount) } else { tank.amount.to_string() };
    let id = tank.fluid.to_lowercase();
    let colour = if id.contains("lava") || id.contains("fire") {
        "§c"
    } else if id.contains("water") {
        "§9"
    } else if id.contains("oil") {
        DARK_GRAY
    } else if id.contains("fuel") || id.contains("creosote") {
        "§e"
    } else if id.contains("milk") {
        WHITE
    } else if id.contains("xpjuice") || id.contains("experience") {
        "§a"
    } else {
        GRAY
    };
    format!("{amount}/{} {colour}{}", tank.capacity, host.fluid_name(&tank.fluid))
}

/// `TipUtils.switchTooltip(status, true)`.
fn switch(host: &dyn ClientHost, on: bool) -> String {
    let word = if on { format!("{WHITE}{}", l10n(host, "on")) } else { format!("{DARK_GRAY}{}", l10n(host, "off")) };
    format!("[{word}{GRAY}]")
}

fn switch_plain(host: &dyn ClientHost, on: bool) -> String {
    l10n(host, if on { "on" } else { "off" })
}

/// `Keybindings.getActionKeyName` (`GameSettings.getKeyDisplayString`): NONE while unbound.
fn action_key(host: &dyn ClientHost) -> String {
    let Ok(m) = host.mod_key_mapping(NS, super::net::KEY_TOGGLE_ACTIONS) else { return "NONE".to_owned() };
    match m.binding(host) {
        Ok((name, _)) if name != "key.keyboard.unknown" => name.rsplit('.').next().unwrap_or(name).to_uppercase(),
        _ => "NONE".to_owned(),
    }
}

/// `Utils.getColoredSkinName`: some skins are coloured, some shimmer (`animateString`), Rainbow is a rainbow.
fn colored_skin_name(host: &dyn ClientHost, kind: &crate::types::BackpackType) -> String {
    let name = tr(host, &kind.lang_key());
    let time = host.local_player().and_then(|p| p.level(host)).and_then(|l| l.day_time(host)).unwrap_or(0);
    match kind.id {
        "bat" => format!("§5{name}"),
        "emerald" => animate(&name, "§a", time),
        "diamond" => animate(&name, "§b", time),
        "dragon" => format!("§d{name}"),
        "gold" => animate(&name, "§e", time),
        "iron_golem" => format!("§f{name}"),
        "obsidian" => animate(&name, "§5", time),
        "pigman" => format!("§c{name}"),
        "quartz" => animate(&name, "§f", time),
        "rainbow" => rainbow(&name),
        "squid" => format!("§3{name}"),
        _ => name,
    }
}

/// `Utils.makeItRainbow`.
fn rainbow(s: &str) -> String {
    const SEQ: [&str; 7] = ["§c", "§6", "§e", "§a", "§b", "§9", "§5"];
    s.chars().enumerate().map(|(i, c)| format!("{}{c}", SEQ[i % SEQ.len()])).collect()
}

/// `Utils.animateString`: once every few seconds a highlight runs along the name.
fn animate(s: &str, bold: &str, time: i64) -> String {
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len() as i64;
    if len == 0 {
        return String::new();
    }
    let time = time.abs();
    let char_id = time % len;
    let n = (100 / len).max(1);
    let phase = 1 + (time % (len * n)) / len;
    if phase != 1 {
        return s.to_owned();
    }
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        let i = i as i64;
        if i == char_id {
            out.push_str(bold);
        } else if i == char_id + 1 {
            out.push_str(GRAY);
        }
        out.push(*c);
    }
    out
}

/// The tooltip lines after the name.
pub(crate) fn lines(host: &dyn ClientHost, stack: &ItemStack) -> Vec<String> {
    let data = super::data::data_of(stack);
    let kind = crate::types::by_meta(get_byte(&data, TAG_TYPE) as u8);
    let mods = host.modifiers();
    let (shift, ctrl) = (mods.shift(), mods.control());
    let mut out = vec![colored_skin_name(host, kind)];
    if shift {
        out.push(format!("{}: {}", l10n(host, "backpack.slots.used"), inventory_tooltip(&data)));
        let left = Tank::read(&get_compound(&data, TAG_LEFT_TANK), BASIC_TANK_CAPACITY);
        let right = Tank::read(&get_compound(&data, TAG_RIGHT_TANK), BASIC_TANK_CAPACITY);
        out.push(format!("{}: {}", l10n(host, "backpack.tank.left"), tank_tooltip(host, &left)));
        out.push(format!("{}: {}", l10n(host, "backpack.tank.right"), tank_tooltip(host, &right)));
        // TipUtils.shiftFooter
        out.push(if ctrl { String::new() } else { hold(host, false) });
    } else if !ctrl {
        out.push(hold(host, true));
    }
    if ctrl {
        let key = white(&action_key(host));
        let press = l10n(host, "press");
        let cycling = !get_bool(&data, TAG_DISABLE_CYCLING);
        out.push(format!("{}: {}", l10n(host, "backpack.cycling"), switch(host, cycling)));
        out.push(format!("{press} '{key}' {}", l10n(host, "backpack.cycling.key1")));
        out.push(format!("{} {}", l10n(host, "backpack.cycling.key2"), switch_plain(host, !cycling)));
        if kind.night_vision {
            let vision = !get_bool(&data, TAG_DISABLE_NVISION);
            out.push(format!("{}: {}", l10n(host, "backpack.vision"), switch(host, vision)));
            out.push(format!("{press} Shift+'{key}' {}", l10n(host, "backpack.vision.key1")));
            out.push(format!("{} {}", l10n(host, "backpack.vision.key2"), switch_plain(host, !vision)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rainbow_cycles_colours() {
        assert_eq!(rainbow("ab"), "§ca§6b");
    }

    #[test]
    fn inventory_counts_main_and_tools() {
        let mut data = Compound::new();
        let entry = |s: i8| {
            let mut c = Compound::new();
            set(&mut c, TAG_SLOT, Tag::Byte(s));
            Tag::Compound(c)
        };
        set(&mut data, TAG_INVENTORY, Tag::List(vec![entry(0), entry(5), entry(48), entry(50)]));
        assert_eq!(inventory_tooltip(&data), "§f[]§8[] §72/48");
    }
}
