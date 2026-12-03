//! `ItemCoalJetpack`: the worn jetpack's tick (server: firebox, heater, boiler, suction, steam use; client: the
//! thrust), `ServerActions.toggleCoalJetpack`, `onEquipped` / `onUnequipped`, `getBiomeMinTemp`.

use super::fx;
use super::gui;
use super::state::{self, Jetpack};
use super::worn;
use super::InputState;
use crate::core::{self, jetpack};
use crate::wearing::WearableKind;
use mod_api::*;
use std::sync::OnceLock;

/// `ItemCoalJetpack.onEquippedUpdate`'s `CoalConsumed`: steam a tick of thrust uses.
const STEAM_PER_TICK: i32 = 13;
const CHAT_SPAM: bool = true;

/// `GeneralReference.getSteamFluid`: a mod's steam if one is loaded, else water.
pub(crate) fn steam_fluid(host: &dyn Host) -> &'static str {
    static STEAM: OnceLock<&'static str> = OnceLock::new();
    STEAM.get_or_init(|| {
        ["gregtech:steam", "gtceu:steam", "gt5u:steam", "mekanism:steam", "thermal:steam", "techreborn:steam", "steam:steam"]
            .into_iter()
            .find(|id| host.fluid_key(id).is_some())
            .unwrap_or(state::STEAM_FALLBACK)
    })
}

/// The slot list (`inventory`): entry `slot`'s stack.
pub(crate) fn inv_get(host: &dyn Host, data: &Compound, slot: usize) -> Option<ItemStack> {
    let Some(Tag::List(items)) = data.get(&core::key(core::TAG_INVENTORY)) else { return None };
    items.iter().find_map(|t| match t {
        Tag::Compound(c) if core::get_byte(c, core::TAG_SLOT) as usize == slot => ItemStack::from_nbt(host, c),
        _ => None,
    })
}

/// Puts `stack` (None empties it) in entry `slot` of the slot list (`setInventorySlotContents` + `dirtyInventory`).
pub(crate) fn inv_set(host: &dyn Host, data: &mut Compound, slot: usize, stack: Option<&ItemStack>) {
    let mut items = match data.get(&core::key(core::TAG_INVENTORY)) {
        Some(Tag::List(items)) => items.clone(),
        _ => Vec::new(),
    };
    items.retain(|t| !matches!(t, Tag::Compound(c) if core::get_byte(c, core::TAG_SLOT) as usize == slot));
    if let Some(mut c) = stack.and_then(|s| s.to_nbt(host)) {
        core::set(&mut c, core::TAG_SLOT, Tag::Byte(slot as i8));
        items.push(Tag::Compound(c));
    }
    core::set(data, core::TAG_INVENTORY, Tag::List(items));
}

/// `SlotFuel.isValidItem`: a furnace fuel that isn't a fluid container.
pub(crate) fn is_solid_fuel(host: &dyn Host, stack: &ItemStack) -> bool {
    host.item_burn_time(stack.item()).is_some_and(|t| t > 0) && !super::fluid_io::is_container(host, stack)
}

/// `InventoryCoalJetpack.consumeFuel`: the burn time of one fuel item, taken from `fuel` (its container item left).
fn consume_fuel(host: &dyn Host, fuel: &mut Option<ItemStack>) -> i32 {
    let Some(stack) = fuel.clone() else { return 0 };
    let Some(burn) = host.item_burn_time(stack.item()).filter(|t| *t > 0) else { return 0 };
    let id = super::fluid_io::id_of(host, stack.item());
    let left = stack.shrink(1);
    *fuel = match left {
        Some(s) => Some(s),
        // Item.getContainerItem: a lava bucket's bucket.
        None if id == "minecraft:lava_bucket" => super::fluid_io::stack_of(host, super::fluid_io::BUCKET, 1),
        None => None,
    };
    burn
}

/// `ItemCoalJetpack.getBiomeMinTemp`: Forge's BiomeDictionary types by the biome's climate (COLD/SNOWY 0,
/// HOT/BEACH 30, NETHER 40 (a nether biome is HOT first), else 25).
pub(crate) fn biome_min_temp(host: &dyn Host, p: PlayerRef) -> i32 {
    let (Some(level), Some(pos)) = (p.level(host), p.entity().position(host)) else { return 25 };
    let at = [pos[0].floor() as i32, pos[1].floor() as i32, pos[2].floor() as i32];
    let Some(biome) = level.biome_at(host, at) else { return 25 };
    let props = level.biome_properties(host, &biome);
    if props.as_ref().is_some_and(|b| b.temperature < 0.2 || b.frozen) {
        return 0;
    }
    if props.as_ref().is_some_and(|b| b.temperature > 1.0) || level.biome_in_tag(host, &biome, "minecraft:is_beach") == Some(true) {
        return 30;
    }
    if level.biome_in_tag(host, &biome, "minecraft:is_nether") == Some(true) {
        return 40;
    }
    25
}

/// What a tick decided, acted on after the cache is released.
struct Outcome {
    urgent: bool,
    change: state::BoilerChange,
    fx_state: Option<u8>,
    first_boiling: bool,
    fuel_now: Option<Option<ItemStack>>,
    thrust: bool,
    falling_fast: bool,
    gauges: [i32; 6],
}

/// `ItemCoalJetpack.onEquippedUpdate`, the server's half. Called each tick by the backpack module's equip ticking.
pub(crate) fn tick(host: &mut dyn ServerHost, player: u128) {
    let Some(p) = host.player(player) else { return };
    let e = p.entity();
    let in_water = e.is_in_water(&*host).unwrap_or(false);
    let vy = e.delta_movement(&*host).map_or(0.0, |v| v[1]);
    let jumping = fx::jumping(player);
    let steam_id = steam_fluid(&*host);
    let menu = gui::open_menu(player).filter(|o| o.kind == WearableKind::Jetpack && o.wearing).map(|o| o.menu);
    let menu_fuel = menu.and_then(|m| m.slot(&*host, jetpack::FUEL_SLOT)).map(|s| s);
    let Some(out) = worn::with_worn(host, player, |host, c| {
        if c.kind != WearableKind::Jetpack {
            return None;
        }
        let before = Jetpack::read(&c.written);
        let mut inv = Jetpack::read(&c.data);
        inv.convert_steam(steam_id);
        let first = c.fx_sent.is_none();
        // PlayerActionPacket.JETPACK_IN_USE: the client asks only while on with steam and jump held.
        let was_in_use = inv.in_use;
        inv.in_use = jumping && inv.status && inv.steam.amount > 0;
        let can_use = inv.steam.amount > 0;
        let mut fuel_now = None;
        // runFirebox.
        if inv.status && inv.burn_ticks <= 0 {
            let mut fuel = match &menu_fuel {
                Some(f) => f.clone(),
                None => inv_get(&*host, &c.data, jetpack::FUEL_SLOT),
            };
            let burn = if fuel.as_ref().is_some_and(|f| is_solid_fuel(&*host, f)) { consume_fuel(&*host, &mut fuel) } else { 0 };
            if burn > 0 {
                inv_set(&*host, &mut c.data, jetpack::FUEL_SLOT, fuel.as_ref());
                fuel_now = Some(fuel);
            }
            inv.burn_ticks = burn;
            inv.current_burn = burn;
        }
        // runHeater: the biome is read only when the boiler can cool.
        let biome_min = if inv.burn_ticks <= 1 { biome_min_temp(&*host, p) } else { 25 };
        inv.run_heater(biome_min);
        let change = inv.run_boiler(steam_id);
        // Suction.
        if in_water {
            inv.water.fill("minecraft:water", 2, true);
        }
        let thrust = inv.in_use && can_use;
        if thrust {
            inv.steam.drain(STEAM_PER_TICK, true);
            if inv.steam.amount == 0 {
                inv.in_use = false;
            }
        }
        inv.write_into(&mut c.data);
        let px = |t: &core::Tank| t.amount * 21 / t.capacity.max(1);
        let urgent = before.status != inv.status
            || before.in_use != inv.in_use
            || before.boiling != inv.boiling
            || before.leaking != inv.leaking
            || before.temperature != inv.temperature
            || (before.burn_ticks > 0) != (inv.burn_ticks > 0)
            || px(&before.water) != px(&inv.water)
            || px(&before.steam) != px(&inv.steam)
            || fuel_now.is_some();
        let state = u8::from(thrust);
        let start = if inv.in_use && !was_in_use { fx::START } else { 0 };
        let resend = c.fx_sent != Some(state) || start != 0 || (state != 0 && c.fx_age >= fx::REFRESH);
        if resend {
            c.fx_sent = Some(state);
            c.fx_age = 0;
        } else {
            c.fx_age += 1;
        }
        Some(Outcome {
            urgent,
            change,
            fx_state: resend.then_some(state | start),
            first_boiling: first && inv.boiling,
            fuel_now,
            thrust,
            falling_fast: vy < 0.0,
            gauges: [
                inv.water.amount,
                inv.steam.amount,
                inv.temperature,
                inv.burn_ticks,
                inv.current_burn,
                i32::from(inv.boiling),
            ],
        })
    })
    .flatten() else {
        return;
    };
    worn::commit(host, player, out.urgent);
    if let Some(s) = out.fx_state {
        fx::send(host, player, fx::JETPACK, s, false);
    }
    // EntitySoundPacket.BOILING_BUBBLES / LEAKING_STEAM, to the wearer only (and at login, jetpackSoundAtLogin).
    if out.change.started_boiling || out.first_boiling {
        fx::send(host, player, fx::BOILING_BUBBLES, 1, true);
    } else if out.change.stopped_boiling {
        fx::send(host, player, fx::BOILING_BUBBLES, 0, true);
    }
    if out.change.started_leaking {
        fx::send(host, player, fx::LEAKING_STEAM, 1, true);
    } else if out.change.stopped_leaking {
        fx::send(host, player, fx::LEAKING_STEAM, 0, true);
    }
    if let (Some(m), Some(fuel)) = (menu, out.fuel_now) {
        gui::set_menu_slot(host, m, jetpack::FUEL_SLOT, fuel);
    }
    if let Some(m) = menu {
        gui::send_jetpack_gauges(host, m, out.gauges);
    }
    if out.thrust {
        // fallDistance -= 1 while falling, 0 while rising.
        if out.falling_fast {
            super::fall_reduce(e.id(), 1.0);
        } else {
            let _ = e.reset_fall_distance(host);
            super::fall_clear(e.id());
        }
    } else if e.on_ground(&*host).unwrap_or(false) {
        super::fall_clear(e.id());
    }
}

/// `ServerActions.toggleCoalJetpack`.
pub(crate) fn toggle(host: &mut dyn ServerHost, player: u128) {
    let mut on = None;
    worn::edit_now(host, player, |data| {
        let mut inv = Jetpack::read(data);
        inv.status = !inv.status;
        inv.write_into(data);
        on = Some(inv.status);
    });
    if let Some(on) = on
        && CHAT_SPAM
        && let Some(p) = host.player(player)
    {
        let key = if on { "adventurebackpack:messages.jetpack.on" } else { "adventurebackpack:messages.jetpack.off" };
        let _ = p.tell(host, Text::translate(key, Vec::new()));
    }
}

/// `ItemCoalJetpack.onEquipped`: a cold jetpack starts at the biome's temperature.
pub(crate) fn equipped(host: &mut dyn ServerHost, player: u128) {
    let Some(p) = host.player(player) else { return };
    let min = biome_min_temp(&*host, p);
    worn::edit_now(host, player, |data| {
        let mut inv = Jetpack::read(data);
        if inv.temperature == 0 {
            inv.temperature = min;
            inv.write_into(data);
        }
    });
}

/// `ItemCoalJetpack.onUnequipped` / `onPlayerDeath`.
pub(crate) fn set_unequipped(data: &mut Compound) {
    let mut inv = Jetpack::read(data);
    inv.boiling = false;
    inv.in_use = false;
    inv.leaking = false;
    inv.status = false;
    inv.write_into(data);
}

/// `ItemCoalJetpack.onEquippedUpdate`, the client's half: the local player's thrust, from the synced data.
pub(crate) fn client_tick(host: &mut dyn ClientHost, player: PlayerRef, data: &Compound, input: InputState) {
    let inv = Jetpack::read(data);
    let can_use = inv.steam.amount > 0;
    let in_use = inv.status && can_use && input.jump;
    fx::send_jump(host, in_use);
    if !in_use {
        return;
    }
    let e = player.entity();
    let h: &dyn ClientHost = &*host;
    let (Some(mut v), Some(pos)) = (e.delta_movement(h), e.position(h)) else { return };
    let yaw = e.rotation(h).map_or(0.0, |r| r[0]);
    v[1] = state::jetpack_elevate(pos[1], v[1]);
    let [dx, dz] = state::move_flying(input.strafe, input.forward, 0.02, yaw);
    v[0] += dx;
    v[2] += dz;
    let rising = v[1] >= 0.0;
    let _ = e.set_delta_movement(host, v);
    if rising {
        let _ = e.reset_fall_distance(host);
    }
}
