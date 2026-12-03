//! BlockSleepingBag + SleepingBagPacket + ServerActions.toggleSleepingBag, and the sleeping parts of
//! PlayerEventHandler (playerWokeUp, tickPlayer's spawn restore, playerDies' campfire respawn) and BackpackProperty
//! (storedSpawn, campFire, forceCampFire, isWakingUpIn{Portable,Deployed}Bag).
//!
//! The bag is a two-block bed (26.3's straw bed template: `facing` from foot to head, `part`, `occupied`), so
//! sleeping in it, the night and monster checks, the occupied message and the nether explosion are the game's own.
//! What the mod adds is Java's spawn handling: sleeping in a bag never keeps the bag as the spawn. On the
//! `player_set_spawn` a bag's sleep makes, the spawn the player had is stored (a deployed bag next to a lit campfire
//! within 8 blocks remembers that campfire instead), and right after waking it is put back. Waking in a deployed bag
//! near a campfire forces the next respawn to it (`forceCampFire`, used only with enableCampfireSpawn, off by
//! default as in Java). A worn backpack's portable bag (shift + the bed button) is laid out in front of the player,
//! slept in at once, and packed again on waking.

use crate::core::*;
use crate::wearing;
use mod_api::*;
use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// ConfigHandler.portableSleepingBag.
const PORTABLE_SLEEPING_BAG: bool = true;
/// ConfigHandler.enableCampfireSpawn (Java's default: off).
const ENABLE_CAMPFIRE_SPAWN: bool = false;

const TAG_EXTENDED: &str = "extendedProperties";
/// Constants.TAG_SLEEPING_IN_BAG and InventoryBackpack's sleeping bag keys (in the worn backpack's
/// `extendedProperties`).
const TAG_SLEEPING_IN_BAG: &str = "sleepingInBag";
const TAG_IS_SLEEPING_BAG: &str = "isSleepingBag";
const TAG_BAG_X: &str = "sleepingBagX";
const TAG_BAG_Y: &str = "sleepingBagY";
const TAG_BAG_Z: &str = "sleepingBagZ";
/// TileAdventureBackpack's sleeping bag fields (its block entity data, beside `wearableData`).
const TILE_DEPLOYED: &str = "sleepingbag";

/// BackpackProperty's keys (`saveNBTData`), in the `adventurebackpack:property` attachment.
const P_STORED_SPAWN: &str = "storedSpawn";
const P_FORCE_CAMPFIRE: &str = "forceCampFire";

/// Java's direction (BlockDirectional): 0 south, 1 west, 2 north, 3 east, the way from foot to head.
const FACINGS: [&str; 4] = ["south", "west", "north", "east"];
/// BlockSleepingBag.footBlockToHeadBlockMap.
const FOOT_TO_HEAD: [[i32; 2]; 4] = [[0, 1], [-1, 0], [0, -1], [1, 0]];

/// Players who just woke in a portable / deployed bag (isWakingUpInPortableBag / InDeployedBag): their spawn goes
/// back at the end of their next tick. `PENDING` keeps the per-tick check to one load while nobody is waking.
static WAKING_PORTABLE: Mutex<Option<HashSet<u128>>> = Mutex::new(None);
static WAKING_DEPLOYED: Mutex<Option<HashSet<u128>>> = Mutex::new(None);
static PENDING: AtomicBool = AtomicBool::new(false);
/// Players whose original spawn the mod is storing itself (a portable bag), so the set-spawn hook leaves it.
static STORING: Mutex<Option<HashSet<u128>>> = Mutex::new(None);

fn add(set: &Mutex<Option<HashSet<u128>>>, p: u128) {
    set.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).insert(p);
}
fn take(set: &Mutex<Option<HashSet<u128>>>, p: u128) -> bool {
    set.lock().unwrap_or_else(|e| e.into_inner()).as_mut().is_some_and(|s| s.remove(&p))
}

/// `player.closeScreen()`: closes the menu the player has open.
fn close_menu(host: &mut dyn ServerHost, p: PlayerRef) {
    if let Some(menu) = p.container_menu(&*host) {
        let _ = menu.close_container(host);
    }
}

fn tell(host: &mut dyn ServerHost, player: PlayerRef, key: &str) {
    let _ = player.tell(host, Text::translate(key, Vec::new()));
}

fn is_bag(host: &dyn Host, level: LevelRef, p: [i32; 3]) -> bool {
    host.block_key(BLOCK_SLEEPING_BAG).is_some_and(|k| level.block(host, p) == Some(k))
}

/// `world.provider.canRespawnHere() && biome != hell`: beds work here (not the Nether or the End).
fn can_sleep_here(host: &dyn Host, player: PlayerRef) -> bool {
    !matches!(player.dimension(host).map(|d| d.to_string()).as_deref(), Some("minecraft:the_nether" | "minecraft:the_end"))
}

/// CoordsUtils.isAirAboveSolid.
fn air_above_solid(host: &dyn Host, level: LevelRef, p: [i32; 3]) -> bool {
    let air = level.block_state(host, p).zip(host.block_state_id("minecraft:air")).is_some_and(|(s, a)| s == a);
    let below = [p[0], p[1] - 1, p[2]];
    let solid = level.has_collisions(host, [f64::from(below[0]) + 0.25, f64::from(below[1]) + 0.5, f64::from(below[2]) + 0.25, f64::from(below[0]) + 0.75, f64::from(below[1]) + 0.99, f64::from(below[2]) + 0.75]) == Some(true);
    air && solid
}

/// CoordsUtils.getDirectionAndCoordsForSleepingBag: from `switch_by` (0..4), the bag's direction and its foot block,
/// or None when the two blocks aren't free over solid ground.
fn bag_spot(host: &dyn Host, level: LevelRef, switch_by: usize, c: [i32; 3]) -> Option<(usize, [i32; 3])> {
    let [x, y, z] = c;
    let (dir, foot, head) = match switch_by {
        0 => (2, [x, y, z - 1], [x, y, z - 2]),
        1 => (3, [x + 1, y, z], [x + 2, y, z]),
        2 => (0, [x, y, z + 1], [x, y, z + 2]),
        3 => (1, [x - 1, y, z], [x - 2, y, z]),
        _ => return None,
    };
    (air_above_solid(host, level, foot) && air_above_solid(host, level, head)).then_some((dir, foot))
}

fn head_of(dir: usize, foot: [i32; 3]) -> [i32; 3] {
    [foot[0] + FOOT_TO_HEAD[dir][0], foot[1], foot[2] + FOOT_TO_HEAD[dir][1]]
}

/// CoordsUtils.spawnSleepingBag: the foot, then the head, with the cloth sound.
fn spawn_bag(host: &mut dyn ServerHost, player: PlayerRef, level: LevelRef, dir: usize, foot: [i32; 3]) -> bool {
    let facing = FACINGS[dir];
    let (Some(foot_state), Some(head_state)) = (
        host.block_state_id(&format!("{BLOCK_SLEEPING_BAG}[facing={facing},part=foot]")),
        host.block_state_id(&format!("{BLOCK_SLEEPING_BAG}[facing={facing},part=head]")),
    ) else {
        return false;
    };
    let flags = BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS;
    let head = head_of(dir, foot);
    if !matches!(level.set_block(host, foot, foot_state, flags), Ok(true)) {
        return false;
    }
    if !matches!(level.set_block(host, head, head_state, flags), Ok(true)) {
        let _ = level.remove_block(host, foot, false);
        return false;
    }
    if let Some(at) = player.entity().position(&*host) {
        let _ = level.play_sound(host, "minecraft:block.wool.place", at, SoundSource::Blocks, 0.5, 1.0, None);
    }
    true
}

/// Removes both halves of the bag whose foot (or head) is at `p` (world.func_147480_a(x, y, z, false) and the
/// neighbour update that takes the other half): no drops.
fn remove_bag(host: &mut dyn ServerHost, level: LevelRef, p: [i32; 3]) {
    if !is_bag(&*host, level, p) {
        return;
    }
    let other = level.block_state(&*host, p).and_then(|s| host.block_state_string(s)).and_then(|s| {
        let facing = FACINGS.iter().position(|f| s.contains(&format!("facing={f}")))?;
        let step = FOOT_TO_HEAD[facing];
        Some(if s.contains("part=head") { [p[0] - step[0], p[1], p[2] - step[1]] } else { [p[0] + step[0], p[1], p[2] + step[1]] })
    });
    let _ = level.destroy_block(host, p, false, None, None, false);
    if let Some(o) = other
        && is_bag(&*host, level, o)
    {
        let _ = level.destroy_block(host, o, false, None, None, false);
    }
}

/// The placed backpack's facing as Java's meta & 3 (its `facing` property, the way the player looked when placing).
fn backpack_dir(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> usize {
    level.block_state(host, pos).and_then(|s| host.block_state_string(s)).and_then(|s| FACINGS.iter().position(|f| s.contains(&format!("facing={f}")))).unwrap_or(0)
}

/// `TileAdventureBackpack.isSleepingBagDeployed` for the backpack at `pos`: its `sleepingbag` flag with the bag still
/// at `sbx/sby/sbz` (the tile's `updateEntity` clears a flag whose bag is gone).
pub(crate) fn bag_deployed_for(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> bool {
    let Some(data) = host.block_entity(level, pos).and_then(|be| be.data(host)) else { return false };
    get_bool(&data, TILE_DEPLOYED) && is_bag(host, level, [get_int(&data, "sbx"), get_int(&data, "sby"), get_int(&data, "sbz")])
}

fn write_tile(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], deployed: Option<(usize, [i32; 3])>) {
    let Some(be) = host.block_entity(level, pos) else { return };
    let mut c = Compound::new();
    set_bool(&mut c, TILE_DEPLOYED, deployed.is_some());
    if let Some((dir, foot)) = deployed {
        set(&mut c, "sbx", Tag::Int(foot[0]));
        set(&mut c, "sby", Tag::Int(foot[1]));
        set(&mut c, "sbz", Tag::Int(foot[2]));
        set(&mut c, "sbdir", Tag::Int(dir as i32));
    }
    let _ = be.merge_data(host, c);
}

/// ServerActions.toggleSleepingBag for a placed backpack (SleepingBagPacket with `isTile`): the GUI's bed button lays
/// the bag out behind the backpack, or packs a deployed one. True when it laid one out or packed one.
pub fn deploy_from_backpack(host: &mut dyn ServerHost, player: u128, backpack_pos: [i32; 3]) -> bool {
    let Some(p) = host.player(player) else { return false };
    let Some(level) = p.entity().level(&*host) else { return false };
    if !can_sleep_here(&*host, p) {
        tell(host, p, "adventurebackpack:messages.cant.sleep.here");
        let _ = close_menu(host, p);
        return false;
    }
    let done = if bag_deployed_for(&*host, level, backpack_pos) {
        // te.removeSleepingBag(world).
        if let Some(data) = host.block_entity(level, backpack_pos).and_then(|be| be.data(&*host)) {
            remove_bag(host, level, [get_int(&data, "sbx"), get_int(&data, "sby"), get_int(&data, "sbz")]);
        }
        write_tile(host, level, backpack_pos, None);
        true
    } else {
        let switch_by = backpack_dir(&*host, level, backpack_pos);
        match bag_spot(&*host, level, switch_by, backpack_pos) {
            Some((dir, foot)) if spawn_bag(host, p, level, dir, foot) => {
                write_tile(host, level, backpack_pos, Some((dir, foot)));
                true
            }
            Some(_) => false,
            None => {
                tell(host, p, "adventurebackpack:messages.backpack.cant.bag");
                false
            }
        }
    };
    let _ = close_menu(host, p);
    done
}

/// `TileAdventureBackpack.removeSleepingBag`, for the backpack module when the backpack is picked up or broken.
pub fn remove_for_backpack(host: &mut dyn ServerHost, level: LevelRef, backpack_pos: [i32; 3]) {
    if let Some(data) = host.block_entity(level, backpack_pos).and_then(|be| be.data(&*host))
        && get_bool(&data, TILE_DEPLOYED)
    {
        remove_bag(host, level, [get_int(&data, "sbx"), get_int(&data, "sby"), get_int(&data, "sbz")]);
        write_tile(host, level, backpack_pos, None);
    }
}

// ---- The worn backpack's portable bag

fn worn_backpack_ext(host: &mut dyn ServerHost, player: u128) -> Option<(ItemStack, Compound, Compound)> {
    if wearing::worn_kind(host, player) != Some(wearing::WearableKind::Backpack) {
        return None;
    }
    let stack = wearing::worn(host, player)?;
    let data = stack.get(&WearableData).unwrap_or_default();
    let ext = get_compound(&data, TAG_EXTENDED);
    Some((stack, data, ext))
}

fn write_worn_ext(host: &mut dyn ServerHost, player: u128, mut stack: ItemStack, mut data: Compound, ext: Compound) {
    set(&mut data, TAG_EXTENDED, Tag::Compound(ext));
    if stack.set(&WearableData, data).is_ok() {
        wearing::set_worn(host, player, Some(&stack));
    }
}

/// BlockSleepingBag.isSleepingInPortableBag.
fn sleeping_in_portable(host: &mut dyn ServerHost, player: u128) -> bool {
    worn_backpack_ext(host, player).is_some_and(|(_, _, ext)| ext.get(&key(TAG_SLEEPING_IN_BAG)).is_some())
}

/// BlockSleepingBag.packPortableSleepingBag: the worn backpack's bag is removed and the flag dropped.
fn pack_portable(host: &mut dyn ServerHost, player: u128) {
    let Some((stack, data, mut ext)) = worn_backpack_ext(host, player) else { return };
    if ext.get(&key(TAG_SLEEPING_IN_BAG)).is_none() {
        return;
    }
    if get_bool(&ext, TAG_IS_SLEEPING_BAG)
        && let Some(level) = host.player(player).and_then(|p| p.entity().level(&*host))
    {
        remove_bag(host, level, [get_int(&ext, TAG_BAG_X), get_int(&ext, TAG_BAG_Y), get_int(&ext, TAG_BAG_Z)]);
    }
    for k in [TAG_SLEEPING_IN_BAG, TAG_IS_SLEEPING_BAG, TAG_BAG_X, TAG_BAG_Y, TAG_BAG_Z] {
        ext.remove(&key(k));
    }
    write_worn_ext(host, player, stack, data, ext);
}

/// Vanilla's `ServerPlayer.startSleepInBed` checks for a bag the mod puts the player in itself: night (or thunder),
/// and no monster within 8 blocks across and 5 up or down.
fn sleep_problem(host: &dyn Host, level: LevelRef, head: [i32; 3]) -> Option<&'static str> {
    let time = level.day_time(host).unwrap_or(0).rem_euclid(24000);
    let night = (12542..=23459).contains(&time) || level.is_thundering(host) == Some(true);
    if !night {
        return Some("block.minecraft.bed.no_sleep");
    }
    let c = [f64::from(head[0]) + 0.5, f64::from(head[1]), f64::from(head[2]) + 0.5];
    let mut monster = false;
    let _ = level.visit_entities_in(host, [c[0] - 8.0, c[1] - 5.0, c[2] - 8.0], [c[0] + 8.0, c[1] + 5.0, c[2] + 8.0], &mut |e| {
        if e.classification(host) == Some(MobCategory::Monster) {
            monster = true;
            return std::ops::ControlFlow::Break(());
        }
        std::ops::ControlFlow::Continue(())
    });
    monster.then_some("block.minecraft.bed.not_safe")
}

/// ServerActions.toggleSleepingBag for the worn backpack (SleepingBagPacket without `isTile`, the bed button with
/// shift): the bag goes in front of the player (`cX, cY, cZ` their feet), and they lie down in it at once
/// (BlockSleepingBag.onPortableBlockActivated); if they can't, it is packed again. True when they went to sleep.
pub fn deploy_portable(host: &mut dyn ServerHost, player: u128) -> bool {
    if !PORTABLE_SLEEPING_BAG {
        return false;
    }
    let Some(p) = host.player(player) else { return false };
    let entity = p.entity();
    let Some(level) = entity.level(&*host) else { return false };
    if !can_sleep_here(&*host, p) {
        tell(host, p, "adventurebackpack:messages.cant.sleep.here");
        let _ = close_menu(host, p);
        return false;
    }
    let Some((stack, data, mut ext)) = worn_backpack_ext(host, player) else { return false };
    let (Some(at), Some([yaw, _])) = (entity.position(&*host), entity.rotation(&*host)) else { return false };
    let feet = [at[0].floor() as i32, at[1].floor() as i32, at[2].floor() as i32];
    // The player's direction, as the tile's (tileSequence {2, 3, 0, 1}).
    let player_dir = ((f64::from(yaw) * 4.0 / 360.0 + 0.5).floor() as i64 & 3) as usize;
    let switch_by = [2, 3, 0, 1][player_dir];
    let _ = close_menu(host, p);
    let Some((dir, foot)) = bag_spot(&*host, level, switch_by, feet) else {
        tell(host, p, "adventurebackpack:messages.backpack.cant.bag");
        return false;
    };
    // inv.deploySleepingBag: a bag still out elsewhere goes first.
    if get_bool(&ext, TAG_IS_SLEEPING_BAG) {
        remove_bag(host, level, [get_int(&ext, TAG_BAG_X), get_int(&ext, TAG_BAG_Y), get_int(&ext, TAG_BAG_Z)]);
    }
    if !spawn_bag(host, p, level, dir, foot) {
        return false;
    }
    set_bool(&mut ext, TAG_IS_SLEEPING_BAG, true);
    set(&mut ext, TAG_BAG_X, Tag::Int(foot[0]));
    set(&mut ext, TAG_BAG_Y, Tag::Int(foot[1]));
    set(&mut ext, TAG_BAG_Z, Tag::Int(foot[2]));
    set_bool(&mut ext, TAG_SLEEPING_IN_BAG, true);
    write_worn_ext(host, player, stack, data, ext);
    // onPortableBlockActivated: onBlockActivated on the bag's head, else pack it.
    let head = head_of(dir, foot);
    if let Some(problem) = sleep_problem(&*host, level, head) {
        tell(host, p, problem);
        pack_portable(host, player);
        return false;
    }
    store_original_spawn(host, player);
    add(&STORING, player);
    let dim = p.dimension(&*host);
    if let Some(dim) = dim {
        let config = PlayerRespawnConfig { position: GlobalPos::new(dim, BlockPos::new(head[0], head[1], head[2])), yaw, forced: true };
        let _ = p.set_respawn_config(host, Some(config));
    }
    take(&STORING, player);
    if !LivingRef::new(p.entity()).start_sleeping(host, head) {
        restore_original_spawn(host, player);
        pack_portable(host, player);
        return false;
    }
    true
}

// ---- BackpackProperty's spawn

fn property(host: &mut dyn ServerHost, player: u128) -> Compound {
    let Some(k) = property_key() else { return Compound::new() };
    k.get_existing(host, Holder::Player(player), |v| v.cloned()).ok().flatten().unwrap_or_default()
}

fn set_property(host: &mut dyn ServerHost, player: u128, c: Compound) {
    if let Some(k) = property_key() {
        let _ = k.set(host, Holder::Player(player), c);
    }
}

/// BlockSleepingBag.storeOriginalSpawn: the spawn the player has now (`storedSpawn`; with its dimension and yaw, and
/// `none` when they have none, which Java couldn't store).
fn store_original_spawn(host: &mut dyn ServerHost, player: u128) {
    let Some(p) = host.player(player) else { return };
    let Some(config) = p.respawn_config(&*host) else { return };
    let mut prop = property(host, player);
    let mut spawn = Compound::new();
    match config {
        Some(c) => {
            let pos = c.position.pos();
            set(&mut spawn, "posX", Tag::Int(pos.x));
            set(&mut spawn, "posY", Tag::Int(pos.y));
            set(&mut spawn, "posZ", Tag::Int(pos.z));
            set(&mut spawn, "dim", Tag::String(JavaString::from(c.position.dimension().to_string().as_str())));
            set(&mut spawn, "yaw", Tag::Float(c.yaw.to_bits()));
            set_bool(&mut spawn, "forced", c.forced);
        }
        None => set_bool(&mut spawn, "none", true),
    }
    set(&mut prop, P_STORED_SPAWN, Tag::Compound(spawn));
    set_property(host, player, prop);
}

/// BlockSleepingBag.restoreOriginalSpawn (`setSpawnChunk(oldSpawn, false)`).
fn restore_original_spawn(host: &mut dyn ServerHost, player: u128) {
    let prop = property(host, player);
    let spawn = get_compound(&prop, P_STORED_SPAWN);
    if spawn.is_empty() {
        return;
    }
    let Some(p) = host.player(player) else { return };
    if get_bool(&spawn, "none") {
        let _ = p.set_respawn_config(host, None);
        return;
    }
    let dim = get_string(&spawn, "dim");
    let Ok(dim) = Identifier::parse(if dim.is_empty() { "minecraft:overworld" } else { &dim }) else { return };
    let pos = BlockPos::new(get_int(&spawn, "posX"), get_int(&spawn, "posY"), get_int(&spawn, "posZ"));
    let yaw = match spawn.get(&key("yaw")) {
        Some(Tag::Float(v)) => f32::from_bits(*v),
        _ => 0.0,
    };
    let _ = p.set_respawn_config(host, Some(PlayerRespawnConfig { position: GlobalPos::new(dim, pos), yaw, forced: false }));
}

/// The bag's sleep sets the spawn (BlockSleepingBag.onBlockActivated after `sleepInBedAt` is OK): first the spawn
/// the player had is kept (portable bag), or, in a deployed bag, a campfire within 8 blocks is remembered
/// (`setCampFire`), else the spawn is kept and the campfire forgotten.
pub(crate) fn player_set_spawn(host: &mut dyn ServerHost, event: &PlayerSetSpawnEvent<'_>) {
    let Some(pos) = event.pos else { return };
    let Some(level) = host.level(event.dimension) else { return };
    if !is_bag(&*host, level, pos) || STORING.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.contains(&event.player)) {
        return;
    }
    let player = event.player;
    if sleeping_in_portable(host, player) {
        store_original_spawn(host, player);
        return;
    }
    match crate::content::campfire::find_near(&*host, level, pos) {
        Some(c) => {
            let mut prop = property(host, player);
            set(&mut prop, "campFireX", Tag::Int(c[0]));
            set(&mut prop, "campFireY", Tag::Int(c[1]));
            set(&mut prop, "campFireZ", Tag::Int(c[2]));
            set(&mut prop, "campFireDim", Tag::String(JavaString::from(event.dimension)));
            set_property(host, player, prop);
        }
        None => {
            store_original_spawn(host, player);
            let mut prop = property(host, player);
            for k in ["campFireX", "campFireY", "campFireZ", "campFireDim"] {
                prop.remove(&key(k));
            }
            set_property(host, player, prop);
        }
    }
}

/// PlayerEventHandler.playerWokeUp.
pub(crate) fn player_bed_leave(host: &mut dyn ServerHost, event: &PlayerBedLeaveEvent<'_>) {
    let player = event.player;
    let Some(level) = host.player(player).and_then(|p| p.entity().level(&*host)) else { return };
    let mut prop = property(host, player);
    if is_bag(&*host, level, event.pos) {
        if sleeping_in_portable(host, player) {
            pack_portable(host, player);
            add(&WAKING_PORTABLE, player);
        } else {
            add(&WAKING_DEPLOYED, player);
            if prop.get(&key("campFireX")).is_some() {
                set_bool(&mut prop, P_FORCE_CAMPFIRE, true);
                set_property(host, player, prop);
            }
        }
        PENDING.store(true, Ordering::Relaxed);
    } else if get_bool(&prop, P_FORCE_CAMPFIRE) {
        // A regular bed.
        set_bool(&mut prop, P_FORCE_CAMPFIRE, false);
        set_property(host, player, prop);
    }
}

/// PlayerEventHandler.tickPlayer (END): the spawn goes back after waking in a bag.
pub(crate) fn player_tick_post(host: &mut dyn ServerHost, player: PlayerRef) {
    if !PENDING.load(Ordering::Relaxed) {
        return;
    }
    let uuid = player.uuid();
    if take(&WAKING_PORTABLE, uuid) {
        if wearing::worn_kind(host, uuid) == Some(wearing::WearableKind::Backpack) {
            restore_original_spawn(host, uuid);
        }
    } else if take(&WAKING_DEPLOYED, uuid) {
        restore_original_spawn(host, uuid);
    }
    let empty = |s: &Mutex<Option<HashSet<u128>>>| s.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_none_or(|s| s.is_empty());
    if empty(&WAKING_PORTABLE) && empty(&WAKING_DEPLOYED) {
        PENDING.store(false, Ordering::Relaxed);
    }
}

/// PlayerEventHandler.playerDies: with enableCampfireSpawn and a forced campfire, the spawn becomes the campfire.
pub(crate) fn player_died(host: &mut dyn ServerHost, player: u128) {
    if !ENABLE_CAMPFIRE_SPAWN {
        return;
    }
    let prop = property(host, player);
    if !get_bool(&prop, P_FORCE_CAMPFIRE) || prop.get(&key("campFireX")).is_none() {
        return;
    }
    let Some(p) = host.player(player) else { return };
    let Some(dim) = p.dimension(&*host) else { return };
    let pos = BlockPos::new(get_int(&prop, "campFireX"), get_int(&prop, "campFireY"), get_int(&prop, "campFireZ"));
    let _ = p.set_respawn_config(host, Some(PlayerRespawnConfig { position: GlobalPos::new(dim, pos), yaw: 0.0, forced: false }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_follows_java_map() {
        assert_eq!(head_of(0, [0, 0, 0]), [0, 0, 1]);
        assert_eq!(head_of(1, [0, 0, 0]), [-1, 0, 0]);
        assert_eq!(head_of(2, [0, 0, 0]), [0, 0, -1]);
        assert_eq!(head_of(3, [0, 0, 0]), [1, 0, 0]);
    }
}
