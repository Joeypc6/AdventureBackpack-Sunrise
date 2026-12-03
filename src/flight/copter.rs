//! `ItemCopterPack`: the worn copter's tick (server: status, fuel, the airwave, fall damage; client: the flight
//! itself), `ServerActions.toggleCopterPack`, `onEquipped` / `onUnequipped`.

use super::fx;
use super::state::{self, Copter, HOVER_MODE, NORMAL_MODE, OFF_MODE};
use super::worn;
use super::{fuel, InputState};
use crate::core::copter;
use crate::wearing::WearableKind;
use mod_api::*;

/// `WearableModePacket.COPTER_ON_OFF` / `COPTER_TOGGLE`.
pub(crate) const COPTER_ON_OFF: u8 = 0;
pub(crate) const COPTER_TOGGLE: u8 = 1;

/// `ConfigHandler.chatSpam` (on by default): the toggles say what they did.
const CHAT_SPAM: bool = true;

fn tell(host: &mut dyn ServerHost, player: u128, key: &str) {
    if let Some(p) = host.player(player) {
        let _ = p.tell(host, Text::translate(key, Vec::new()));
    }
}

/// `ItemCopterPack.onEquippedUpdate`, the server's half. Called each tick by the backpack module's equip ticking.
pub(crate) fn tick(host: &mut dyn ServerHost, player: u128) {
    let Some(p) = host.player(player) else { return };
    let e = p.entity();
    let in_water = e.is_in_water(&*host).unwrap_or(false);
    let on_ground = e.on_ground(&*host).unwrap_or(true);
    let sneaking = e.is_shift_key_down(&*host).unwrap_or(false);
    let vy = e.delta_movement(&*host).map_or(0.0, |v| v[1]);
    // The decision, on the cached exact state.
    let Some((message, urgent, status, fx_state, first, fuel_amount)) = worn::with_worn(host, player, |_, c| {
        if c.kind != WearableKind::Copter {
            return None;
        }
        let mut inv = Copter::read(&c.data);
        let first = c.fx_sent.is_none();
        let mut message = None;
        if inv.status != OFF_MODE {
            if in_water {
                inv.status = OFF_MODE;
                message = Some("adventurebackpack:messages.copterpack.cantwater");
            } else if inv.fuel.amount <= 0 {
                if on_ground {
                    inv.status = OFF_MODE;
                    message = Some("adventurebackpack:messages.copterpack.off");
                } else if inv.status == HOVER_MODE {
                    inv.status = NORMAL_MODE;
                    message = Some("adventurebackpack:messages.copterpack.outoffuel");
                }
            }
        }
        if message.is_none() && inv.status != OFF_MODE {
            let mut consumption = 1.0f32;
            if inv.status == HOVER_MODE && !sneaking {
                consumption *= 2.0;
            }
            // Elevation serverside: climbing doubles the use.
            if !on_ground && vy > 0.0 {
                consumption *= 2.0;
            }
            if !inv.fuel.is_empty()
                && let Some(rate) = fuel::rate(&inv.fuel.fluid)
            {
                consumption *= rate;
            }
            let ticks = inv.tick_counter - 1;
            if ticks <= 0 {
                inv.tick_counter = 3;
                let spent = state::fuel_spent(&mut c.fuel_carry, consumption);
                inv.fuel.drain(spent, true);
            } else {
                inv.tick_counter = ticks;
            }
        }
        let before = Copter::read(&c.written);
        inv.write_into(&mut c.data);
        // What a gauge shows: the status, the HUD tank's pixel (21 high), the fluid.
        let px = |t: &crate::core::Tank| t.amount * 21 / t.capacity.max(1);
        let urgent = before.status != inv.status || px(&before.fuel) != px(&inv.fuel) || before.fuel.fluid != inv.fuel.fluid;
        let fx_state = inv.status as u8;
        let resend = c.fx_sent != Some(fx_state) || (fx_state != 0 && c.fx_age >= fx::REFRESH);
        if resend {
            c.fx_sent = Some(fx_state);
            c.fx_age = 0;
        } else {
            c.fx_age += 1;
        }
        Some((message, urgent, inv.status, resend.then_some(fx_state), first, inv.fuel.amount))
    })
    .flatten() else {
        return;
    };
    if let Some(m) = message {
        tell(host, player, m);
    }
    worn::commit(host, player, urgent || message.is_some());
    if let Some(open) = super::gui::open_menu(player).filter(|o| o.kind == WearableKind::Copter && o.wearing) {
        super::gui::send_copter_gauges(host, open.menu, fuel_amount);
    }
    if let Some(s) = fx_state {
        // ServerActions.copterSoundAtLogin: a copter already on when first seen starts its sound.
        let start = if first && s != 0 { fx::START } else { 0 };
        fx::send(host, player, fx::COPTER, s | start, false);
    }
    if status != OFF_MODE && message.is_none() {
        // player.fallDistance = 0.
        let _ = e.reset_fall_distance(host);
        push_entities(host, p, if on_ground { 0.45 } else { 0.2 });
    }
}

/// `ItemCopterPack.pushEntities`: the rotor's airwave blows dropped items away (not those in water).
fn push_entities(host: &mut dyn ServerHost, p: PlayerRef, speed: f64) {
    let Some(level) = p.level(&*host) else { return };
    let Some(at) = p.entity().position(&*host) else { return };
    let (min, max) = ([at[0] - 4.0, at[1] - 4.0, at[2] - 4.0], [at[0] + 5.0, at[1] + 5.0, at[2] + 5.0]);
    let mut items = Vec::new();
    let _ = level.visit_entities_in(&*host, min, max, &mut |e| {
        items.push(e);
        std::ops::ControlFlow::Continue(())
    });
    for e in items {
        let is_item = e.kind(&*host).and_then(|k| k.id(&*host)).is_some_and(|id| id.to_string() == "minecraft:item");
        if !is_item || e.is_in_water(&*host).unwrap_or(true) {
            continue;
        }
        let (Some(pos), Some(mut v)) = (e.position(&*host), e.delta_movement(&*host)) else { continue };
        if pos[0] > at[0] {
            v[0] = speed;
        }
        if pos[0] < at[0] {
            v[0] = -speed;
        }
        if pos[2] > at[2] {
            v[2] = speed;
        }
        if pos[2] < at[2] {
            v[2] = -speed;
        }
        if pos[1] < at[1] {
            v[1] -= speed;
        }
        let _ = e.set_delta_movement(host, v);
    }
}

/// `ServerActions.toggleCopterPack(player, copter, type)`: on/off (`COPTER_ON_OFF`) or normal/hover
/// (`COPTER_TOGGLE`, only while on).
pub(crate) fn toggle(host: &mut dyn ServerHost, player: u128, kind: u8) {
    let mut result = None;
    let edited = worn::edit_now(host, player, |data| {
        let mut inv = Copter::read(data);
        let mode = inv.status;
        let (new_mode, message) = match kind {
            COPTER_ON_OFF if mode == OFF_MODE => (NORMAL_MODE, "adventurebackpack:messages.copterpack.normal"),
            COPTER_ON_OFF => (OFF_MODE, "adventurebackpack:messages.copterpack.off"),
            COPTER_TOGGLE if mode == NORMAL_MODE => (HOVER_MODE, "adventurebackpack:messages.copterpack.hover"),
            COPTER_TOGGLE if mode == HOVER_MODE => (NORMAL_MODE, "adventurebackpack:messages.copterpack.normal"),
            _ => return,
        };
        inv.status = new_mode;
        inv.write_into(data);
        result = Some((mode, new_mode, message));
    });
    let Some((mode, new_mode, message)) = result.filter(|_| edited) else { return };
    if CHAT_SPAM {
        tell(host, player, message);
    }
    // EntitySoundPacket.COPTER_SOUND to the nearby players when it turns on.
    let start = if mode == OFF_MODE && new_mode != OFF_MODE { fx::START } else { 0 };
    fx::send(host, player, fx::COPTER, new_mode as u8 | start, false);
    worn::with_cache(|cache| {
        if let Some(c) = cache.get_mut(&player) {
            c.fx_sent = Some(new_mode as u8);
            c.fx_age = 0;
        }
    });
}

/// `ItemCopterPack.onEquipped` / `onUnequipped` / `onPlayerDeath`: the status goes off.
pub(crate) fn set_off(data: &mut Compound) {
    crate::core::set(data, copter::TAG_STATUS, Tag::Byte(OFF_MODE));
}

/// `ItemCopterPack.onEquippedUpdate`, the client's half: the local player's flight, from the synced data.
pub(crate) fn client_tick(host: &mut dyn ClientHost, player: PlayerRef, data: &Compound, input: InputState) {
    let inv = Copter::read(data);
    if inv.status == OFF_MODE {
        return;
    }
    let e = player.entity();
    let h: &dyn ClientHost = &*host;
    if e.is_in_water(h).unwrap_or(false) {
        return;
    }
    let on_ground = e.on_ground(h).unwrap_or(true);
    let can_elevate = inv.fuel.amount > 0;
    if !can_elevate && (on_ground || inv.status == HOVER_MODE) {
        // The server turns it off or down to normal this tick.
        return;
    }
    let Some(mut v) = e.delta_movement(h) else { return };
    let Some(pos) = e.position(h) else { return };
    let yaw = e.rotation(h).map_or(0.0, |r| r[0]);
    let sneaking = input.sneak;
    if inv.status == NORMAL_MODE {
        if !on_ground && !sneaking && v[1] < 0.0 {
            v[1] *= 0.6;
        }
        if sneaking {
            v[1] = -0.3;
        }
    }
    if inv.status == HOVER_MODE {
        v[1] = if sneaking { -0.3 } else { 0.0 };
    }
    // Movement boost in the air (moveFlying with factor 0.05).
    if !on_ground {
        let [dx, dz] = state::move_flying(input.strafe, input.forward, 0.05, yaw);
        v[0] += dx;
        v[2] += dz;
    }
    // Elevation clientside: jump held, fuel for twice this tick's use.
    let mut consumption = 1.0f32;
    if inv.status == HOVER_MODE && !sneaking {
        consumption *= 2.0;
    }
    if input.jump && inv.can_consume_fuel((consumption * 2.0).ceil() as i32) && can_elevate {
        v[1] = state::copter_elevate(pos[1], v[1]);
    }
    let _ = e.set_delta_movement(host, v);
    let _ = e.reset_fall_distance(host);
}
