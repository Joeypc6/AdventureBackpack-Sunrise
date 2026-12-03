//! `item/ItemHose` (suck / spill / drink with the worn backpack's tanks, milking cows and mooshrooms, its name and
//! icon by mode and tank), `ServerActions.switchHose` (CycleToolPacket TOGGLE_HOSE_TANK / SWITCH_HOSE_ACTION) and
//! `item/ItemJuiceBottle` (the melon juice bottle).
//!
//! The hose keeps Java's `mode` (0 suck, 1 spill, 2 drink, -1 no backpack) and `tank` (0 left, 1 right, -1) ints in
//! its `minecraft:custom_data` (the render module's `adventurebackpack:hose_mode` select reads `mode` for the icon,
//! Java's `getIcon`). The fluid name and amount Java also wrote there every tick are read
//! straight from the worn backpack by whoever shows them.

use crate::abilities::{self, data_ref, edit_worn_data};
use crate::core::*;
use mod_api::*;
use std::sync::OnceLock;

const HOSE_SUCK_MODE: i32 = 0;
const HOSE_SPILL_MODE: i32 = 1;
const HOSE_DRINK_MODE: i32 = 2;
/// `ConfigHandler.enableHoseDrink`.
const ENABLE_HOSE_DRINK: bool = true;

struct ItemKeys {
    hose: ItemKey,
    bottle: ItemKey,
    glass_bottle: ItemKey,
    golden_apple: ItemKey,
    enchanted_golden_apple: ItemKey,
}
static ITEMS: OnceLock<ItemKeys> = OnceLock::new();

/// `minecraft:custom_data`, as a compound.
pub(crate) struct CustomData;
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

struct HoseItem;
struct JuiceBottleItem;

pub(crate) fn register(r: &mut dyn Registrar) {
    let keys = ItemKeys {
        hose: r.item_key(HOSE),
        bottle: r.item_key(MELON_JUICE_BOTTLE),
        glass_bottle: r.item_key("minecraft:glass_bottle"),
        golden_apple: r.item_key("minecraft:golden_apple"),
        enchanted_golden_apple: r.item_key("minecraft:enchanted_golden_apple"),
    };
    let (hose, bottle) = (keys.hose, keys.bottle);
    let _ = ITEMS.set(keys);
    r.item_part(hose, HoseItem);
    r.item_part(bottle, JuiceBottleItem);
}

/// `getHoseMode` / `getHoseTank` (-1 without data, as Java's missing tag).
fn mode_tank(c: Option<Compound>) -> (i32, i32) {
    match c {
        Some(c) if c.contains_key(&key("mode")) || c.contains_key(&key("tank")) => (get_int(&c, "mode"), get_int(&c, "tank")),
        Some(_) | None => (-1, -1),
    }
}

pub(crate) fn hose_mode_tank(stack: &ItemStack) -> (i32, i32) {
    mode_tank(stack.get(&CustomData))
}

/// The hose with `mode` and `tank` written into its custom data.
fn with_mode_tank(stack: &ItemStack, mode: i32, tank: i32) -> ItemStack {
    let mut s = stack.clone();
    let mut c = s.get(&CustomData).unwrap_or_default();
    set(&mut c, "mode", Tag::Int(mode));
    set(&mut c, "tank", Tag::Int(tank));
    let _ = s.set(&CustomData, c);
    s
}

/// `getUnlocalizedName(stack)`: the hose's name by tank and mode.
fn name_key(mode: i32, tank: i32) -> &'static str {
    match (tank, mode) {
        (0, HOSE_SUCK_MODE) => "item.adventurebackpack:hose_leftTank_suck.name",
        (0, HOSE_SPILL_MODE) => "item.adventurebackpack:hose_leftTank_spill.name",
        (0, HOSE_DRINK_MODE) => "item.adventurebackpack:hose_leftTank_drink.name",
        (1, HOSE_SUCK_MODE) => "item.adventurebackpack:hose_rightTank_suck.name",
        (1, HOSE_SPILL_MODE) => "item.adventurebackpack:hose_rightTank_spill.name",
        (1, HOSE_DRINK_MODE) => "item.adventurebackpack:hose_rightTank_drink.name",
        _ => "item.adventurebackpack:hoseUseless.name",
    }
}

fn held_main(host: &mut dyn ServerHost, player: u128) -> Option<(PlayerRef, ItemStack)> {
    let p = host.player(player)?;
    let stack = LivingRef::new(p.entity()).with_hand_item(&*host, Hand::Main, |s| s.project()).flatten()?;
    Some((p, stack))
}

fn is_hose(stack: &ItemStack) -> bool {
    ITEMS.get().is_some_and(|k| stack.item() == k.hose)
}

/// `ServerActions.switchHose(player, isWheelUp, HOSE_SWITCH)`: shift + wheel changes the held hose's mode.
pub(crate) fn hose_switch_mode(host: &mut dyn ServerHost, player: u128, wheel_up: bool) {
    let Some((p, hose)) = held_main(host, player) else { return };
    if !is_hose(&hose) {
        return;
    }
    let (mode, tank) = hose_mode_tank(&hose);
    let mode = if !ENABLE_HOSE_DRINK {
        (mode + 1).rem_euclid(2)
    } else if wheel_up {
        (mode + 1) % 3
    } else if mode - 1 < 0 {
        2
    } else {
        mode - 1
    };
    let _ = LivingRef::new(p.entity()).set_hand_item(host, Hand::Main, Some(with_mode_tank(&hose, mode, tank)));
}

/// `ServerActions.switchHose(player, false, HOSE_TOGGLE)`: the toggle key flips the held hose's tank.
pub(crate) fn hose_toggle_tank(host: &mut dyn ServerHost, player: u128) {
    let Some((p, hose)) = held_main(host, player) else { return };
    if !is_hose(&hose) {
        return;
    }
    let (mode, tank) = hose_mode_tank(&hose);
    let tank = (tank + 1).rem_euclid(2);
    let _ = LivingRef::new(p.entity()).set_hand_item(host, Hand::Main, Some(with_mode_tank(&hose, mode, tank)));
}

/// Whether the player wears a backpack (cheap read).
fn wearing_backpack(host: &mut dyn ServerHost, player: u128) -> bool {
    abilities::worn_backpack_meta(host, player).is_some()
}

/// The worn backpack's tank the hose points at.
fn worn_tank(host: &mut dyn ServerHost, player: u128, tank: i32) -> Option<Tank> {
    let k = wearable_key()?;
    let name = if tank == 0 { TAG_LEFT_TANK } else { TAG_RIGHT_TANK };
    k.get_existing(host, Holder::Player(player), |v| {
        v.and_then(data_ref).map(|d| Tank::read(&get_compound(d, name), BASIC_TANK_CAPACITY))
    })
    .ok()
    .flatten()
}

fn set_worn_tank(host: &mut dyn ServerHost, player: u128, tank: i32, t: &Tank) {
    let name = if tank == 0 { TAG_LEFT_TANK } else { TAG_RIGHT_TANK };
    let written = t.write();
    edit_worn_data(host, player, |d| set(d, name, Tag::Compound(written)));
}

fn fluid_id(host: &dyn Host, key: FluidKey) -> Option<String> {
    key.id(host).map(|n| n.to_owned())
}

/// `Entity.pick` with the player's reach, stopping at fluid sources (`getMovingObjectPositionFromPlayer(.., true)`).
fn pov_hit(host: &dyn Host, player: PlayerRef) -> Option<ClipHit> {
    let entity = player.entity();
    let level = player.level(host)?;
    let eye = entity.eye_position(host)?;
    let [yaw, pitch] = entity.rotation(host)?;
    let reach = LivingRef::new(entity).attribute_value(host, "minecraft:block_interaction_range").unwrap_or(4.5);
    let f = pitch.to_radians();
    let g = -yaw.to_radians();
    let view = [f64::from(g.sin() * f.cos()), f64::from(-f.sin()), f64::from(g.cos() * f.cos())];
    let to = [eye[0] + view[0] * reach, eye[1] + view[1] * reach, eye[2] + view[2] * reach];
    match level.clip(host, eye, to, ClipBlock::Outline, ClipFluid::SourceOnly, CollisionContext::Entity(entity)).ok()? {
        ClipOutcome::Hit(hit) if !hit.miss => Some(hit),
        _ => None,
    }
}

fn face_offset(face: BlockFace) -> [i32; 3] {
    match face {
        BlockFace::Down => [0, -1, 0],
        BlockFace::Up => [0, 1, 0],
        BlockFace::North => [0, 0, -1],
        BlockFace::South => [0, 0, 1],
        BlockFace::West => [-1, 0, 0],
        BlockFace::East => [1, 0, 0],
        _ => [0, 0, 0],
    }
}

/// `onItemRightClick` on the server.
fn hose_use(host: &mut dyn ServerHost, player: u128, hand: Hand, stack: &ItemStack) -> InteractionResult {
    if !wearing_backpack(host, player) {
        return InteractionResult::Pass;
    }
    let (mode, tank_no) = hose_mode_tank(stack);
    let Some(mut tank) = worn_tank(host, player, if tank_no == 0 { 0 } else { 1 }) else { return InteractionResult::Pass };
    let tank_no = if tank_no == 0 { 0 } else { 1 };
    let Some(p) = host.player(player) else { return InteractionResult::Pass };
    match mode {
        HOSE_SUCK_MODE => {
            // A fluid source looked at goes into the tank, a bucket at a time.
            let Some(hit) = pov_hit(&*host, p) else { return InteractionResult::Pass };
            let Some(level) = p.level(&*host) else { return InteractionResult::Pass };
            if !p.may_use_item_at(&*host, hit.block, hit.face, stack).unwrap_or(false) {
                return InteractionResult::Pass;
            }
            let Some(fs) = level.fluid_state(&*host, hit.block) else { return InteractionResult::Pass };
            if fs.is_empty() {
                return InteractionResult::Pass;
            }
            let Some(fluid) = fluid_id(&*host, fs.fluid) else { return InteractionResult::Pass };
            if tank.is_empty() || tank.fluid == fluid {
                let accepted = tank.fill(&fluid, BUCKET, false);
                if accepted > 0 {
                    let picked = host.transaction(|host, tx| match level.pickup_fluid(host, hit.block, Some(p), tx) {
                        Ok(Some(_)) => Ok(()),
                        _ => Err(()),
                    });
                    if picked.is_ok() {
                        tank.fill(&fluid, accepted, true);
                        set_worn_tank(host, player, tank_no, &tank);
                    }
                }
            }
            InteractionResult::Success
        }
        HOSE_SPILL_MODE => {
            let Some(hit) = pov_hit(&*host, p) else { return InteractionResult::Pass };
            let Some(level) = p.level(&*host) else { return InteractionResult::Pass };
            let mut at = hit.block;
            let solid = |host: &dyn Host, pos: [i32; 3]| {
                level.block_state(host, pos).is_some_and(|s| {
                    let st = host.block_states();
                    !st.is_air(s).unwrap_or(true) && !st.replaceable(s).unwrap_or(false)
                })
            };
            if solid(&*host, at) {
                let o = face_offset(hit.face);
                at = [at[0] + o[0], at[1] + o[1], at[2] + o[2]];
            }
            if tank.amount > 0 && !tank.is_empty() {
                // `!world.isAirBlock && material.isSolid()`: nowhere to pour.
                if solid(&*host, at) {
                    return InteractionResult::Pass;
                }
                if tank.amount >= BUCKET
                    && let Some(key) = host.fluid_key(&tank.fluid)
                {
                    // `world.setBlock(x, y, z, fluid block)`; in a dimension that boils water, the hiss and the
                    // bucket lost (Java's isHellWorld case), which place_fluid does as a bucket does.
                    let evaporates = tank.fluid == "minecraft:water" && level.dimension_type(&*host).is_some_and(|d| d.water_evaporates);
                    let placed = host
                        .transaction(|host, tx| match level.place_fluid(host, at, key, Some(p), false, tx) {
                            Ok(true) => Ok(()),
                            _ => Err(()),
                        })
                        .is_ok();
                    if placed || evaporates {
                        tank.drain(BUCKET, true);
                        set_worn_tank(host, player, tank_no, &tank);
                    }
                }
            }
            InteractionResult::Success
        }
        HOSE_DRINK_MODE => {
            if tank.amount >= BUCKET && super::has_fluid_effect(&tank.fluid) {
                let _ = LivingRef::new(p.entity()).start_using_item(host, hand);
                return InteractionResult::Consume;
            }
            InteractionResult::Pass
        }
        _ => InteractionResult::Pass,
    }
}

/// `onItemUse`: a block's fluid handler (a tank) is sucked from or filled, a bucket at a time.
fn hose_use_on(host: &mut dyn ServerHost, player: u128, pos: [i32; 3], face: [i32; 3], stack: &ItemStack) -> Option<InteractionResult> {
    if !wearing_backpack(host, player) {
        // `if (!Wearing.isWearingBackpack(player)) return true;`
        return Some(InteractionResult::Success);
    }
    let (mode, tank_no) = hose_mode_tank(stack);
    let tank_no = if tank_no == 0 { 0 } else { 1 };
    let mut tank = worn_tank(host, player, tank_no)?;
    let level = host.player(player)?.level(&*host)?;
    let side = Direction::ALL.into_iter().find(|d| d.normal() == face);
    let handler = level.capability(host, &FLUIDS, pos, side)?;
    let moved = host
        .transaction(|host, tx| -> Result<i32, ()> {
            match mode {
                HOSE_SUCK_MODE => {
                    // `tank.fill(exTank.drain(UNKNOWN, BUCKET, false), false)`, then the real drain.
                    for i in 0..handler.size(host) {
                        if handler.amount(host, i) == 0 {
                            continue;
                        }
                        let Some(res) = handler.resource(host, i) else { continue };
                        let Some(id) = (match res.fluid() {
                            FluidIdentity::Resolved(k) => fluid_id(&*host, *k),
                            _ => None,
                        }) else {
                            continue;
                        };
                        let room = tank.fill(&id, BUCKET, false);
                        if room <= 0 {
                            continue;
                        }
                        let got = handler.extract(host, tx, &res, room as u32).map_err(|_| ())? as i32;
                        if got > 0 {
                            tank.fill(&id, got, true);
                            return Ok(got);
                        }
                    }
                    Err(())
                }
                HOSE_SPILL_MODE => {
                    if tank.is_empty() {
                        return Err(());
                    }
                    let key = host.fluid_key(&tank.fluid).ok_or(())?;
                    let res = FluidResource::of(&FluidStack::new(key, BUCKET as u32));
                    let amount = tank.amount.min(BUCKET) as u32;
                    let went = handler.insert(host, tx, &res, amount).map_err(|_| ())? as i32;
                    if went > 0 {
                        tank.drain(went, true);
                        Ok(went)
                    } else {
                        Err(())
                    }
                }
                _ => Err(()),
            }
        })
        .ok()?;
    if moved > 0 {
        set_worn_tank(host, player, tank_no, &tank);
        return Some(InteractionResult::Success);
    }
    None
}

#[mod_api::sunrise_part]
impl ItemPart for HoseItem {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        match host {
            HostSide::Server(h) => Some(hose_use(h, event.player, event.hand, event.stack)),
            // The server decides; the use (drinking) reaches the client through the player's synced data.
            HostSide::Client(_) => None,
        }
    }

    fn use_on(&self, host: HostSide, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        match host {
            HostSide::Server(h) => hose_use_on(h, event.player, event.pos, event.face, event.stack),
            HostSide::Client(_) => None,
        }
    }

    /// `itemInteractionForEntity`: a cow gives a bucket of milk, a mooshroom one of mushroom stew, into the tank.
    fn item_interact_mob(&self, host: HostSide, event: &mut ItemInteractMobEvent<'_>) -> Option<InteractionResult> {
        let fluid = match event.kind {
            "minecraft:cow" => FLUID_MILK,
            "minecraft:mooshroom" => FLUID_MUSHROOM_STEW,
            _ => return None,
        };
        let HostSide::Server(h) = host else { return Some(InteractionResult::Success) };
        let player = h.players().acting_player()?;
        let uuid = player.entity().uuid(h)?;
        if !wearing_backpack(h, uuid) {
            return None;
        }
        let (_, tank_no) = hose_mode_tank(event.stack);
        let tank_no = if tank_no == 0 { 0 } else { 1 };
        let mut tank = worn_tank(h, uuid, tank_no)?;
        tank.fill(fluid, BUCKET, true);
        set_worn_tank(h, uuid, tank_no, &tank);
        // `faceEntity(player, 0.1, 0.1)`.
        if let (Some(cow), Some(pp)) = (h.entity(event.entity as u32), player.entity().position(&*h))
            && let Some(m) = h.mob(cow)
        {
            let _ = m.look_at(h, [pp[0], pp[1] + 1.6, pp[2]]);
        }
        Some(InteractionResult::Success)
    }

    /// `onUpdate`: with a backpack worn the hose gets a mode and tank (0 if it had none), without one it is useless.
    fn inventory_tick(&self, host: &mut dyn ServerHost, event: &mut InventoryTickEvent<'_>) {
        if !event.selected {
            return;
        }
        let ItemPlace::PlayerSlot { player, .. } = *event.place else { return };
        let Some((p, hose)) = held_main(host, player) else { return };
        if !is_hose(&hose) {
            return;
        }
        let (mode, tank) = hose_mode_tank(&hose);
        let want = if wearing_backpack(host, player) {
            (if mode == -1 { 0 } else { mode }, if tank == -1 { 0 } else { tank })
        } else {
            (-1, -1)
        };
        if want != (mode, tank) {
            let _ = LivingRef::new(p.entity()).set_hand_item(host, Hand::Main, Some(with_mode_tank(&hose, want.0, want.1)));
        }
    }

    fn item_name(&self, _context: &dyn LoopContext, event: &mut ItemNameEvent<'_>) {
        let (mode, tank) = mode_tank(event.stack.get(&CustomData));
        *event.name = Some(Text::translate(name_key(mode, tank), Vec::new()));
    }

    /// `getItemUseAction`: drinking in drink mode.
    fn use_animation(&self, _host: &dyn Host, event: &mut UseAnimationEvent<'_>) {
        if hose_mode_tank(event.stack).0 == HOSE_DRINK_MODE {
            *event.animation = UseAnimation::Drink;
        }
    }

    /// `getMaxItemUseDuration`: 24 ticks.
    fn use_duration(&self, _host: &dyn Host, event: &mut UseDurationEvent<'_>) {
        if hose_mode_tank(event.stack).0 == HOSE_DRINK_MODE {
            event.duration = 24;
        }
    }
}

#[mod_api::sunrise_part]
impl ItemPart for JuiceBottleItem {
    /// `onItemRightClick`: `setItemInUse` always.
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        if let HostSide::Server(h) = host
            && let Some(p) = h.player(event.player)
        {
            let _ = LivingRef::new(p.entity()).start_using_item(h, event.hand);
        }
        Some(InteractionResult::Consume)
    }
    fn use_animation(&self, _host: &dyn Host, event: &mut UseAnimationEvent<'_>) {
        *event.animation = UseAnimation::Drink;
    }
    fn use_duration(&self, _host: &dyn Host, event: &mut UseDurationEvent<'_>) {
        event.duration = 28;
    }
}

/// `living_entity_use_item_finish`: the hose's `onEaten` (drink a bucket from the tank), `ItemJuiceBottle.onEaten`
/// (melon juice's effects, a glass bottle back) and `GeneralEventHandler.eatGoldenApple` (the Rainbow pack).
pub(crate) fn on_use_finish(host: HostSide, event: &mut LivingEntityUseItemFinishEvent<'_>) {
    let Some(k) = ITEMS.get() else { return };
    let item = event.stack.item();
    let is_bottle = item == k.bottle;
    if is_bottle {
        // Both sides hold the glass bottle, as Java's onEaten returns it (in creative too).
        *event.result = Some(ItemStack::of(k.glass_bottle));
    }
    let HostSide::Server(host) = host else { return };
    let Some(entity) = event.entity.and_then(|id| host.entity(id as u32)) else { return };
    let Some(player) = host.living(entity).and_then(|l| l.player(&*host)) else { return };
    let Some(uuid) = player.entity().uuid(host) else { return };
    if is_bottle {
        super::execute_fluid_effects(host, FLUID_MELON_JUICE, entity);
    } else if item == k.hose {
        let (mode, tank) = hose_mode_tank(event.stack);
        if mode == HOSE_DRINK_MODE && tank > -1 && wearing_backpack(host, uuid) {
            let tank_no = if tank == 0 { 0 } else { 1 };
            if let Some(mut t) = worn_tank(host, uuid, tank_no)
                && super::set_fluid_effect(host, entity, &t)
            {
                t.drain(BUCKET, true);
                set_worn_tank(host, uuid, tank_no, &t);
            }
        }
    } else if item == k.golden_apple || item == k.enchanted_golden_apple {
        abilities::on_golden_apple(host, uuid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_by_mode_and_tank() {
        assert_eq!(name_key(0, 0), "item.adventurebackpack:hose_leftTank_suck.name");
        assert_eq!(name_key(2, 1), "item.adventurebackpack:hose_rightTank_drink.name");
        assert_eq!(name_key(-1, -1), "item.adventurebackpack:hoseUseless.name");
        assert_eq!(mode_tank(None), (-1, -1));
        let mut c = Compound::new();
        set(&mut c, "mode", Tag::Int(1));
        assert_eq!(mode_tank(Some(c)), (1, 0));
    }
}
