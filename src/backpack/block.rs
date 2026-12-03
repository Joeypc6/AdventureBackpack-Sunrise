//! `BlockAdventureBackpack` and `TileAdventureBackpack`: the placed backpack. Its block entity keeps Java's
//! fields: `wearableData` (the backpack's compound, the same as the item's component), `sleepingbag`,
//! `sbx`/`sby`/`sbz`/`sbdir` (a deployed sleeping bag) and `lumen`. Clients get `wearableData` and the
//! sleeping bag fields in the update tag (the renderer reads them).

use super::data::{TAG_WEARABLE_COMPOUND, backpack_stack_with, data_of};
use crate::core::*;
use mod_api::*;
use std::sync::OnceLock;

/// The placed backpack's block entity type (`adventurebackpack:block_backpack`), for other modules' parts.
pub(crate) static TILE_TYPE: OnceLock<BlockEntityTypeKey> = OnceLock::new();

pub(crate) const TAG_SLEEPING_BAG: &str = "sleepingbag";

/// The block's facing for Java's metadata 0..4 (`MathHelper.floor_double(yaw * 4 / 360 + 0.5) & 3`).
const FACINGS: [&str; 4] = ["south", "west", "north", "east"];

pub(crate) fn facing_of_yaw(yaw: f32) -> &'static str {
    let dir = ((f64::from(yaw) * 4.0 / 360.0 + 0.5).floor() as i64 & 3) as usize;
    FACINGS[dir]
}

fn level_of(host: &dyn Host, dim: &str) -> Option<LevelRef> {
    host.level(dim)
}

fn is_backpack_block(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> bool {
    level.block(host, pos).and_then(|k| k.id(host).map(|id| id == BLOCK_BACKPACK)).unwrap_or(false)
}

/// The placed backpack's whole saved data.
fn entity_data(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> Option<(BlockEntityRef, Compound)> {
    if !is_backpack_block(host, level, pos) {
        return None;
    }
    let be = host.block_entity(level, pos)?;
    let data = be.data(host)?;
    Some((be, data))
}

/// The placed backpack's wearable data (`TileAdventureBackpack.saveToNBT`'s `wearableData`).
pub(crate) fn tile_data(host: &mut dyn ServerHost, dim: &str, pos: [i32; 3]) -> Option<Compound> {
    let level = level_of(&*host, dim)?;
    let (_, data) = entity_data(&*host, level, pos)?;
    Some(get_compound(&data, TAG_WEARABLE_COMPOUND))
}

/// Writes the placed backpack's wearable data, sends it to the clients, and relights the block when its tanks'
/// light changed (`TileAdventureBackpack.updateEntity`'s luminosity check).
pub(crate) fn set_tile_data(host: &mut dyn ServerHost, dim: &str, pos: [i32; 3], wearable: Compound) -> bool {
    let Some(level) = level_of(&*host, dim) else { return false };
    set_tile_data_at(host, level, pos, wearable)
}

pub(crate) fn set_tile_data_at(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], wearable: Compound) -> bool {
    let Some((be, mut data)) = entity_data(&*host, level, pos) else { return false };
    let before = luminosity(&get_compound(&data, TAG_WEARABLE_COMPOUND));
    let after = luminosity(&wearable);
    set(&mut data, TAG_WEARABLE_COMPOUND, Tag::Compound(wearable));
    if be.replace_data(host, data).is_err() {
        return false;
    }
    if before != after {
        let _ = level.check_light(host, pos);
    }
    true
}

/// `getLightValue`: the glowstone backpack glows; else the brightest fluid in its tanks does (Java's
/// `Fluid.getLuminosity`: lava's 15).
pub(crate) fn luminosity(wearable: &Compound) -> u8 {
    if crate::types::by_meta(get_byte(wearable, TAG_TYPE) as u8).id == "glowstone" {
        return 15;
    }
    let lum = |tank: &str| {
        let t = Tank::read(&get_compound(wearable, tank), BASIC_TANK_CAPACITY);
        if !t.is_empty() && (t.fluid == "minecraft:lava" || t.fluid == "minecraft:flowing_lava") { 15 } else { 0 }
    };
    lum(TAG_LEFT_TANK).max(lum(TAG_RIGHT_TANK))
}

// ---- Placing (ItemAdventureBackpack.placeBackpack)

/// Places a backpack carrying `wearable` at `target` for `player` (already checked placeable), facing the way
/// they look, with the cloth step sound. True when placed.
fn put(host: &mut dyn ServerHost, player: PlayerRef, level: LevelRef, target: [i32; 3], wearable: Compound) -> bool {
    let yaw = player.entity().rotation(&*host).map_or(0.0, |r| r[0]);
    let Some(state) = host.block_state_id(&format!("{BLOCK_BACKPACK}[facing={}]", facing_of_yaw(yaw))) else {
        return false;
    };
    if !matches!(level.set_block(host, target, state, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS), Ok(true)) {
        return false;
    }
    let Some(be) = host.block_entity(level, target) else { return false };
    let mut data = be.data(&*host).unwrap_or_default();
    let lit = luminosity(&wearable) > 0;
    set(&mut data, TAG_WEARABLE_COMPOUND, Tag::Compound(wearable));
    let _ = be.replace_data(host, data);
    if lit {
        let _ = level.check_light(host, target);
    }
    if let Some(at) = player.entity().position(&*host) {
        let _ = level.play_sound(host, "minecraft:block.wool.step", at, SoundSource::Blocks, 0.5, 1.0, None);
    }
    true
}

/// Whether a backpack can go at `target`: inside the world, and `canPlaceBlockAt` (air or replaceable).
fn placeable(host: &dyn Host, level: LevelRef, target: [i32; 3]) -> bool {
    let Some((min, height)) = level.height(host) else { return false };
    if target[1] <= min || target[1] >= min + height {
        return false;
    }
    let Some(state) = level.block_state(host, target) else { return false };
    let states = host.block_states();
    states.is_air(state).unwrap_or(false) || states.replaceable(state).unwrap_or(false)
}

/// Where an item placement on `clicked`'s `face` puts the backpack (`placeBackpack` with `canPlaceBlockOnSide`:
/// only on top of a block; on a solid block the one above, else the clicked one, such as tall grass).
pub(crate) fn placement_target(host: &dyn Host, level: LevelRef, clicked: [i32; 3], face: [i32; 3]) -> Option<[i32; 3]> {
    if face != [0, 1, 0] {
        return None;
    }
    let state = level.block_state(host, clicked)?;
    let solid = host.block_states().is_solid(state).unwrap_or(true);
    let target = if solid { [clicked[0], clicked[1] + 1, clicked[2]] } else { clicked };
    placeable(host, level, target).then_some(target)
}

/// `onItemUse`: the held backpack goes down on the block's top. True when placed (the caller takes the item).
pub(crate) fn place_from_hand(host: &mut dyn ServerHost, player: u128, stack: &ItemStack, clicked: [i32; 3], face: [i32; 3]) -> bool {
    let Some(p) = host.player(player) else { return false };
    let Some(level) = p.level(&*host) else { return false };
    let Some(target) = placement_target(&*host, level, clicked, face) else { return false };
    if !p.may_build(&*host).unwrap_or(false) {
        return false;
    }
    put(host, p, level, target, data_of(stack))
}

/// `tryPlace` (death placement): the nearest free spot around the player, at their height and up to 6 blocks
/// below and above, each level in Java's spiral order (`CoordsUtils.getNearestEmptyChunkCoordinatesSpiral`).
pub(crate) fn place_on_death(host: &mut dyn ServerHost, player: u128, wearable: Compound) -> bool {
    let Some(p) = host.player(player) else { return false };
    let Some(level) = p.level(&*host) else { return false };
    let Some(pos) = p.entity().position(&*host) else { return false };
    let x = pos[0].floor() as i32;
    let z = pos[2].floor() as i32;
    let y = (pos[1] as i32).max(1);
    for shift in [0, -1, 1, -2, 2, -3, 3, -4, 4, -5, 5, -6, 6] {
        if y + shift < 1 {
            continue;
        }
        for [sx, sz] in spiral_points(x, z) {
            let at = [sx, y + shift, sz];
            if placeable(&*host, level, at) {
                return put(host, p, level, at, wearable);
            }
        }
    }
    false
}

/// The points Java's recursive spiral search (radius 6, from step 1) checks: it tests each call's own start, then
/// moves on along the spiral's corners.
pub(crate) fn spiral_points(x: i32, z: i32) -> Vec<[i32; 2]> {
    let (radius, mut steps, mut pass) = (6, 1, 0);
    let (mut cx, mut cz) = (x, z);
    let mut out = Vec::new();
    while steps < radius {
        out.push([cx, cz]);
        if steps % 2 == 0 {
            if pass == 0 {
                cx += steps + 1;
                pass = 1;
            } else {
                cz -= steps + 1;
                pass = 0;
                steps += 1;
            }
        } else if pass == 0 {
            cx -= steps + 1;
            pass = 1;
        } else {
            cz += steps + 1;
            pass = 0;
            steps += 1;
        }
    }
    out
}

// ---- Picking up (BlockAdventureBackpack.removedByPlayer, TileAdventureBackpack.equip / drop)

/// `onDestroyedByPlayer`: sneaking equips the backpack (or puts it in the inventory, or drops it), else it drops
/// with everything in it (nothing in creative). The block goes only when that worked.
pub(crate) fn destroyed_by_player(host: &mut dyn ServerHost, player: u128, pos: [i32; 3]) -> Option<bool> {
    let p = host.player(player)?;
    let level = p.level(&*host)?;
    let (_, data) = entity_data(&*host, level, pos)?;
    // Whoever looks into it sees nothing more: what they moved is already in its data.
    super::menu::close_tile_viewers(host, pos);
    // TileAdventureBackpack.removeSleepingBag (the sleeping bag module's).
    crate::sleeping::remove_for_backpack(host, level, pos);
    let wearable = get_compound(&data, TAG_WEARABLE_COMPOUND);
    let sneaking = p.entity().is_shift_key_down(&*host).unwrap_or(false);
    let done = if sneaking { equip_from_tile(host, player, level, pos, wearable) } else { drop_from_tile(host, p, level, pos, wearable) };
    if done {
        let _ = level.remove_block(host, pos, false);
        Some(true)
    } else {
        Some(false)
    }
}

/// `TileAdventureBackpack.equip`.
fn equip_from_tile(host: &mut dyn ServerHost, player: u128, level: LevelRef, pos: [i32; 3], wearable: Compound) -> bool {
    let Some(stack) = backpack_stack_with(&*host, wearable.clone()) else { return false };
    if super::wear::equip_stack(host, player, stack.clone()) {
        return true;
    }
    super::wear::tell_already_equipped(host, player);
    let Some(p) = host.player(player) else { return false };
    match p.give_stack(host, stack) {
        Ok(None) => true,
        Ok(Some(_)) | Err(_) => drop_from_tile(host, p, level, pos, wearable),
    }
}

/// `TileAdventureBackpack.drop`.
fn drop_from_tile(host: &mut dyn ServerHost, p: PlayerRef, level: LevelRef, pos: [i32; 3], wearable: Compound) -> bool {
    if p.is_creative(&*host).unwrap_or(false) {
        return true;
    }
    let Some(stack) = backpack_stack_with(&*host, wearable) else { return false };
    let at = [f64::from(pos[0]) + 0.5, f64::from(pos[1]) + 0.5, f64::from(pos[2]) + 0.5];
    // (-0.3 + rand) * 0.05 sideways and (3 + rand) * 0.05 up: the middle of Java's draws.
    let motion = [0.01, 0.175, 0.01];
    matches!(level.spawn_item_with_motion(host, at[0], at[1], at[2], stack, motion, 10), Ok(Some(_)))
}

// ---- The block's other behaviour, read from its block entity

fn type_at(host: &dyn Host, dim: &str, pos: [i32; 3]) -> Option<&'static crate::types::BackpackType> {
    let level = level_of(host, dim)?;
    let be = host.block_entity(level, pos)?;
    let data = be.data(host)?;
    Some(crate::types::by_meta(get_byte(&get_compound(&data, TAG_WEARABLE_COMPOUND), TAG_TYPE) as u8))
}

fn bp(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

/// The placed backpack's Part: its block hooks and its block entity's.
pub(crate) struct PackBlock;

#[mod_api::sunrise_part]
impl BlockPart for PackBlock {
    /// `onBlockActivated`: the backpack's GUI (`GuiHandler.BACKPACK_TILE`). The client answers success at once,
    /// so a held block is never placed against it.
    fn use_without_item(&self, side: HostSide<'_>, event: &mut UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        let host = match side {
            HostSide::Server(h) => h,
            HostSide::Client(_) => return Some(InteractionResult::Success),
        };
        let click = event.click;
        super::net::queue(click.player, super::net::Action::OpenTile(click.dimension.key().id().to_owned(), click.pos));
        let _ = host;
        Some(InteractionResult::Success)
    }

    /// Java's `onBlockActivated` runs whatever the hand holds: the GUI opens, nothing is used or placed.
    fn use_item_on(&self, side: HostSide<'_>, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        if let HostSide::Server(_) = side {
            let click = event.click;
            super::net::queue(click.player, super::net::Action::OpenTile(click.dimension.key().id().to_owned(), click.pos));
        }
        Some(InteractionResult::Success)
    }

    fn on_destroyed_by_player(&self, host: &mut dyn ServerHost, event: &mut OnDestroyedByPlayerEvent<'_>) -> Option<bool> {
        destroyed_by_player(host, event.player, event.pos)
    }

    /// `getPickBlock`: a backpack of this one's skin, empty.
    fn clone_item_stack(&self, host: &dyn Host, event: &mut CloneItemStackEvent<'_>) -> Option<ItemStack> {
        let kind = type_at(host, event.dimension.key().id(), bp(event.pos))?;
        super::data::backpack_stack(host, kind.meta)
    }

    /// `getLightValue` (the block declares `dynamic_light`).
    fn light_emission(&self, host: &dyn Host, event: &mut LightEmissionEvent) -> Option<u8> {
        let level = level_of(host, event.dimension.key().id())?;
        let be = host.block_entity(level, bp(event.pos))?;
        let data = be.data(host)?;
        Some(luminosity(&get_compound(&data, TAG_WEARABLE_COMPOUND)))
    }

    /// `isProvidingWeakPower`: the redstone backpack powers 15.
    fn block_signal(&self, level: &dyn LevelHost, event: &mut BlockSignalEvent) {
        let Some(be) = level.block_entity(bp(event.pos)) else { return };
        let Some(data) = level.block_entity_data(be) else { return };
        let kind = crate::types::by_meta(get_byte(&get_compound(&data, TAG_WEARABLE_COMPOUND), TAG_TYPE) as u8);
        if kind.id == "redstone" {
            event.signal = 15;
        }
    }

    fn is_signal_source(&self, _level: &dyn LevelHost, event: &mut IsSignalSourceEvent) {
        event.source = true;
    }

    /// `getEnchantPowerBonus`: the bookshelf backpack counts as 10 bookshelves.
    fn enchant_power_bonus(&self, host: &dyn Host, event: &mut EnchantPowerBonusEvent) {
        let Some(level) = event.level else { return };
        let Some(be) = host.block_entity(level, bp(event.pos)) else { return };
        let Some(data) = be.data(host) else { return };
        let kind = crate::types::by_meta(get_byte(&get_compound(&data, TAG_WEARABLE_COMPOUND), TAG_TYPE) as u8);
        event.power = if kind.id == "bookshelf" { 10.0 } else { 0.0 };
    }
}

#[mod_api::sunrise_part]
impl BlockEntityPart for PackBlock {
    fn block_entity(&self, _level: LevelSide, _event: &mut BlockEntityEvent<'_>) -> Option<Compound> {
        Some(Compound::new())
    }

    /// `updateEntity`: the TILE abilities (cactus, melon) of a placed backpack.
    fn block_entity_tick(&self, event: &mut BlockEntityTickEvent<'_>) {
        if !super::BACKPACK_ABILITIES {
            return;
        }
        let Some((level, pos, tile)) = event.subject.with_view(|view| {
            let data = view.nbt();
            let tile = match data.get(&key(TAG_WEARABLE_COMPOUND)) {
                Some(Tag::Compound(w)) => crate::types::by_meta(get_byte(w, TAG_TYPE) as u8).tile,
                _ => false,
            };
            (view.level(), view.position(), tile)
        }) else {
            return;
        };
        if !tile {
            return;
        }
        let Some(mut wearable) = event.subject.with_view(|view| get_compound(view.nbt(), TAG_WEARABLE_COMPOUND)) else {
            return;
        };
        let before = luminosity(&wearable);
        if !crate::abilities::tile_tick(event.subject.host(), level, pos, &mut wearable) {
            return;
        }
        // Written in place (the block entity is out for its own tick), then saved and sent.
        let after = luminosity(&wearable);
        let Some(handle) = event.subject.with_view(|mut view| {
            view.set_nbt(key(TAG_WEARABLE_COMPOUND), Some(Tag::Compound(wearable)));
            view.handle()
        }) else {
            return;
        };
        let host = event.subject.host();
        let _ = handle.set_changed(host);
        let _ = handle.sync(host);
        if before != after {
            let _ = level.check_light(host, pos);
        }
    }

    /// `getDescriptionPacket`: the backpack's data and its sleeping bag, for the renderer.
    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        let data = event.entity.nbt();
        let mut tag = Compound::new();
        for k in [TAG_WEARABLE_COMPOUND, TAG_SLEEPING_BAG, "sbx", "sby", "sbz", "sbdir", "lumen"] {
            if let Some(v) = data.get(&key(k)) {
                tag.insert(key(k), v.clone());
            }
        }
        Some(tag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_to_facing() {
        assert_eq!(facing_of_yaw(0.0), "south");
        assert_eq!(facing_of_yaw(90.0), "west");
        assert_eq!(facing_of_yaw(180.0), "north");
        assert_eq!(facing_of_yaw(-90.0), "east");
    }

    #[test]
    fn spiral_matches_java() {
        let pts = spiral_points(0, 0);
        assert_eq!(pts, vec![[0, 0], [-2, 0], [-2, 2], [1, 2], [1, -1], [-3, -1], [-3, 3], [2, 3], [2, -2], [-4, -2]]);
    }
}
