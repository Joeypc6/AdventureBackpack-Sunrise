//! Abilities (worker C): `common/BackpackAbilities` (every `item*` ability of a worn backpack and the `tile*` ones of
//! a placed one), `common/BackpackRemovals`, the ability parts of `PlayerEventHandler` / `GeneralEventHandler`
//! (the spider and horse interactions, the iron golem's and the ridden spider's fall, the creeper's death blast,
//! the rainbow's golden apple, lightning electrifying a pig or diamond pack), `ServerActions.toggleNightVision`,
//! the creeper/ocelot and horse AI (`goals.rs`) and the Spider backpack's rideable spider (`spider.rs`).
//!
//! # Entry points (called by the other modules)
//! - [`backpack_tick`]`(host, player)`: every server tick while the player wears ANY backpack (Java's
//!   `onEquippedUpdate`, which A's player tick runs). It reads only the few keys it needs from the worn
//!   attachment (no stack decode), keeps Java's `lastTime` counters in memory and writes the worn stack back only
//!   when its contents change (tanks, inventory, `extendedProperties`), batching the rain/milk drops per 20 ticks.
//! - [`removal`]`(host, player, meta)`: `onUnequipped` → `executeRemoval` (meta = the backpack's `type` byte).
//! - [`tile_tick`]`(host, level, pos, data) -> bool`: a placed backpack's tick (`TileAdventureBackpack.updateEntity`);
//!   `data` is the tile's `wearableData`-shaped compound (`type`, `leftTank`, `rightTank`, `lastTime`). It updates
//!   `lastTime` in `data` itself and returns true when the tanks changed (sync + save the tile then).
//! - [`toggle_night_vision`]`(host, player)`: WearableModePacket NIGHTVISION_ON_OFF (sneak + toggle key).
//! - [`on_player_death`]`(host, player)`: from the death handler (`playerDies`): the Creeper pack's blast.
//! - Hose: [`crate::fluids::hose::hose_toggle_tank`] (toggle key) and [`crate::fluids::hose::hose_switch_mode`]
//!   (shift + wheel), CycleToolPacket's TOGGLE_HOSE_TANK / SWITCH_HOSE_ACTION.

pub(crate) mod goals;
pub(crate) mod spider;

use crate::core::*;
use crate::types::{self, BackpackType};
use crate::wearing;
use mod_api::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

// ---- ConfigHandler options the abilities read (Java's defaults)
pub(crate) const BACKPACK_ABILITIES: bool = true;
const DRAGON_BACKPACK_REGEN: i32 = 1;
const DRAGON_BACKPACK_DAMAGE: i32 = 2;
const RAINBOW_BACKPACK_SPEED: i32 = 1;
const RAINBOW_BACKPACK_SSPEED: i32 = 3;
const RAINBOW_BACKPACK_SJUMP: i32 = 1;
pub(crate) const CHAT_SPAM: bool = true;

/// `Utils.secondsToTicks`.
pub(crate) const fn secs(s: i32) -> i32 {
    s * 20
}

// ---- Keys resolved at registration

/// The 26.3 mob effects Java's `Potion` ids map to.
pub(crate) struct EffectKeys {
    pub night_vision: EffectKey,
    pub water_breathing: EffectKey,
    pub fire_resistance: EffectKey,
    pub regeneration: EffectKey,
    pub strength: EffectKey,
    pub speed: EffectKey,
    pub jump_boost: EffectKey,
    pub haste: EffectKey,
    pub mining_fatigue: EffectKey,
    pub nausea: EffectKey,
    pub slowness: EffectKey,
    pub poison: EffectKey,
}

pub(crate) struct Keys {
    pub egg: ItemKey,
    pub name_tag: ItemKey,
    pub slime_particle: ParticleKey,
    pub note_particle: ParticleKey,
}

static EFFECTS: OnceLock<EffectKeys> = OnceLock::new();
static KEYS: OnceLock<Keys> = OnceLock::new();

pub(crate) fn effect_keys() -> Option<&'static EffectKeys> {
    EFFECTS.get()
}
pub(crate) fn keys() -> Option<&'static Keys> {
    KEYS.get()
}

/// Registration: effect/item/particle keys, the creeper and horse goals, the spider's parts.
pub(crate) fn register(r: &mut dyn Registrar) {
    let _ = EFFECTS.set(EffectKeys {
        night_vision: r.effect_key("minecraft:night_vision"),
        water_breathing: r.effect_key("minecraft:water_breathing"),
        fire_resistance: r.effect_key("minecraft:fire_resistance"),
        regeneration: r.effect_key("minecraft:regeneration"),
        strength: r.effect_key("minecraft:strength"),
        speed: r.effect_key("minecraft:speed"),
        jump_boost: r.effect_key("minecraft:jump_boost"),
        haste: r.effect_key("minecraft:haste"),
        mining_fatigue: r.effect_key("minecraft:mining_fatigue"),
        nausea: r.effect_key("minecraft:nausea"),
        slowness: r.effect_key("minecraft:slowness"),
        poison: r.effect_key("minecraft:poison"),
    });
    let _ = KEYS.set(Keys {
        egg: r.item_key("minecraft:egg"),
        name_tag: r.item_key("minecraft:name_tag"),
        slime_particle: r.particle_key("minecraft:item_slime"),
        note_particle: r.particle_key("minecraft:note"),
    });
    goals::register(r);
    spider::register(r);
}

// ---- Cheap NBT reads (no key allocation)

thread_local! {
    static KEY_BUF: std::cell::RefCell<JavaString> = Default::default();
}

/// `c.get(k)` with the key encoded into a per-thread buffer.
pub(crate) fn tag<'a>(c: &'a Compound, k: &str) -> Option<&'a Tag> {
    KEY_BUF.with_borrow_mut(|buf| {
        buf.0.clear();
        buf.0.extend(k.encode_utf16());
        c.get(buf)
    })
}
pub(crate) fn tag_compound<'a>(c: &'a Compound, k: &str) -> Option<&'a Compound> {
    match tag(c, k) {
        Some(Tag::Compound(v)) => Some(v),
        _ => None,
    }
}
pub(crate) fn tag_int(c: &Compound, k: &str) -> i32 {
    match tag(c, k) {
        Some(Tag::Byte(v)) => i32::from(*v),
        Some(Tag::Short(v)) => i32::from(*v),
        Some(Tag::Int(v)) => *v,
        Some(Tag::Long(v)) => *v as i32,
        _ => 0,
    }
}
pub(crate) fn tag_str_is(c: &Compound, k: &str, want: &str) -> bool {
    match tag(c, k) {
        Some(Tag::String(s)) => s.0.iter().copied().eq(want.encode_utf16()),
        _ => false,
    }
}

/// The `wearable_data` compound inside a worn stack's saved compound, borrowed.
pub(crate) fn data_ref(nbt: &Compound) -> Option<&Compound> {
    tag_compound(tag_compound(nbt, "components")?, COMP_WEARABLE)
}

/// Edits the worn stack's `wearable_data` in place and writes the attachment back (synced). False when nothing is
/// worn or the write was refused.
pub(crate) fn edit_worn_data(host: &mut dyn ServerHost, player: u128, edit: impl FnOnce(&mut Compound)) -> bool {
    let Some(k) = wearable_key() else { return false };
    let mut nbt = wearing::worn_nbt(host, player);
    if nbt.is_empty() {
        return false;
    }
    let comps = nbt.entry(key("components")).or_insert_with(|| Tag::Compound(Compound::new()));
    let Tag::Compound(comps) = comps else { return false };
    let data = comps.entry(key(COMP_WEARABLE)).or_insert_with(|| Tag::Compound(Compound::new()));
    let Tag::Compound(data) = data else { return false };
    edit(data);
    k.set(host, Holder::Player(player), nbt).is_ok()
}

/// What a tick needs from the worn stack: whether it is a backpack, its type, `disableNVision`.
#[derive(Clone, Copy)]
struct Peek {
    meta: u8,
    disable_nvision: bool,
}

fn peek(nbt: &Compound) -> Option<Peek> {
    if !tag_str_is(nbt, "id", BACKPACK) {
        return None;
    }
    let d = data_ref(nbt)?;
    Some(Peek { meta: tag_int(d, TAG_TYPE) as u8, disable_nvision: tag_int(d, TAG_DISABLE_NVISION) != 0 })
}

/// The worn backpack's type meta, without decoding the stack (None when no backpack is worn).
pub(crate) fn worn_backpack_meta(host: &mut dyn ServerHost, player: u128) -> Option<u8> {
    let k = wearable_key()?;
    k.get_existing(host, Holder::Player(player), |v| v.and_then(peek)).ok().flatten().map(|p| p.meta)
}

/// `Wearing.isWearingTheRightBackpack(player, type)`.
pub(crate) fn is_wearing(host: &mut dyn ServerHost, player: u128, id: &str) -> bool {
    worn_backpack_meta(host, player).is_some_and(|m| types::by_meta(m).id == id)
}

// ---- Wearer registries: the AI goals and the loop-context hooks (which have no Host) read these

/// A player wearing a backpack another hook cares about: where they are, refreshed each tick.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wearer {
    pub uuid: u128,
    pub entity: u32,
    pub level: LevelRef,
    pub pos: [f64; 3],
    pub stamp: i64,
}

/// Wearers by kind: OCELOT (creepers flee), HORSE (horses follow), IRON_GOLEM (no fall damage), SPIDER.
pub(crate) struct Registry {
    list: Mutex<Vec<Wearer>>,
    count: AtomicUsize,
}
impl Registry {
    const fn new() -> Self {
        Self { list: Mutex::new(Vec::new()), count: AtomicUsize::new(0) }
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.count.load(Ordering::Relaxed) == 0
    }
    fn put(&self, w: Wearer) {
        let mut l = self.list.lock().unwrap_or_else(|e| e.into_inner());
        match l.iter_mut().find(|x| x.uuid == w.uuid) {
            Some(x) => *x = w,
            None => l.push(w),
        }
        self.count.store(l.len(), Ordering::Relaxed);
    }
    fn remove(&self, uuid: u128) {
        if self.is_empty() {
            return;
        }
        let mut l = self.list.lock().unwrap_or_else(|e| e.into_inner());
        l.retain(|x| x.uuid != uuid);
        self.count.store(l.len(), Ordering::Relaxed);
    }
    /// Visits the wearers seen in the last 2 ticks of `now` (older ones are players who stopped wearing it).
    pub(crate) fn visit(&self, now: i64, mut f: impl FnMut(&Wearer)) {
        if self.is_empty() {
            return;
        }
        let l = self.list.lock().unwrap_or_else(|e| e.into_inner());
        for w in l.iter().filter(|w| now - w.stamp <= 2) {
            f(w);
        }
    }
    pub(crate) fn has_entity(&self, entity: u32) -> bool {
        if self.is_empty() {
            return false;
        }
        self.list.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|w| w.entity == entity)
    }
}

pub(crate) static OCELOT_WEARERS: Registry = Registry::new();
pub(crate) static HORSE_WEARERS: Registry = Registry::new();
pub(crate) static IRON_GOLEM_WEARERS: Registry = Registry::new();
pub(crate) static SPIDER_WEARERS: Registry = Registry::new();

fn registry_of(id: &str) -> Option<&'static Registry> {
    match id {
        "ocelot" => Some(&OCELOT_WEARERS),
        "horse" => Some(&HORSE_WEARERS),
        "iron_golem" => Some(&IRON_GOLEM_WEARERS),
        "spider" => Some(&SPIDER_WEARERS),
        _ => None,
    }
}

// ---- Per-player runtime state (Java's InventoryBackpack fields that change every tick)

#[derive(Clone, Debug, Default)]
struct Rt {
    meta: u8,
    /// Java's `lastTime`, kept here and written with the next real change (or on removal).
    last_time: i32,
    /// Cactus/Melon: mB of rain/water waiting to go into each tank.
    drops: i32,
    /// Cow/Mooshroom: `extendedProperties.wheatConsumed` / `milkTime` (as stored), whether the keys exist yet.
    wheat: i32,
    milk_time: i32,
    cow_keys: bool,
    /// Cow/Mooshroom: mB of milk/stew made and not written yet; wheat eaten and not taken out yet.
    milk: i32,
    eaten: i32,
    /// mB the two tanks can still take of the pack's fluid (refreshed at each write).
    room: i32,
    /// Ticks until the batched write.
    flush_in: i32,
}

static RUNTIME: OnceLock<Mutex<HashMap<u128, Rt>>> = OnceLock::new();

fn with_rt<R>(f: impl FnOnce(&mut HashMap<u128, Rt>) -> R) -> R {
    let m = RUNTIME.get_or_init(|| Mutex::new(HashMap::new()));
    f(&mut m.lock().unwrap_or_else(|e| e.into_inner()))
}

/// The fluid a Cactus/Melon/Cow/Mooshroom pack makes.
fn made_fluid(id: &str) -> Option<&'static str> {
    match id {
        "cactus" => Some("minecraft:water"),
        "melon" => Some(FLUID_MELON_JUICE),
        "cow" => Some(FLUID_MILK),
        "mooshroom" => Some(FLUID_MUSHROOM_STEW),
        _ => None,
    }
}

fn tanks_of(d: &Compound) -> (Tank, Tank) {
    (
        Tank::read(&get_compound(d, TAG_LEFT_TANK), BASIC_TANK_CAPACITY),
        Tank::read(&get_compound(d, TAG_RIGHT_TANK), BASIC_TANK_CAPACITY),
    )
}

fn room_for(t: &Tank, fluid: &str) -> i32 {
    let mut probe = t.clone();
    probe.fill(fluid, i32::MAX / 2, false)
}

/// Reads the runtime state of a newly worn (or changed) backpack from its data.
fn load_rt(host: &mut dyn ServerHost, player: u128, ty: &BackpackType) -> Rt {
    let nbt = wearing::worn_nbt(host, player);
    let d = wearing::wearable_data_of(&nbt);
    let mut rt = Rt { meta: ty.meta, last_time: get_int(&d, TAG_LAST_TIME), flush_in: 20, ..Rt::default() };
    if let Some(f) = made_fluid(ty.id) {
        let (l, r) = tanks_of(&d);
        rt.room = room_for(&l, f) + room_for(&r, f);
    }
    let ext = get_compound(&d, "extendedProperties");
    if ext.contains_key(&key("wheatConsumed")) {
        rt.cow_keys = true;
        rt.wheat = get_int(&ext, "wheatConsumed");
        rt.milk_time = get_int(&ext, "milkTime");
    }
    rt
}

/// Writes what the runtime state holds back into the worn backpack (`dirtyTime`, `dirtyTanks`, `dirtyExtended`,
/// `dirtyInventory`), and refreshes the tank room.
fn flush(host: &mut dyn ServerHost, player: u128, rt: &mut Rt) {
    let ty = types::by_meta(rt.meta);
    let fluid = made_fluid(ty.id);
    let (drops, milk, eaten) = (rt.drops, rt.milk, rt.eaten);
    let last_time = rt.last_time;
    let cow = matches!(ty.id, "cow" | "mooshroom") && rt.cow_keys;
    let (wheat, milk_time) = (rt.wheat, rt.milk_time);
    let mut room = 0;
    edit_worn_data(host, player, |d| {
        set(d, TAG_LAST_TIME, Tag::Int(last_time));
        if let Some(f) = fluid {
            let (mut l, mut r) = tanks_of(d);
            if drops > 0 {
                // itemCactus/itemMelon: the same drop into both tanks.
                l.fill(f, drops, true);
                r.fill(f, drops, true);
            }
            if milk > 0 {
                // itemCow: each mB into the left tank, else the right.
                let into_left = l.fill(f, milk, true);
                r.fill(f, milk - into_left, true);
            }
            if drops > 0 || milk > 0 {
                set(d, TAG_LEFT_TANK, Tag::Compound(l.write()));
                set(d, TAG_RIGHT_TANK, Tag::Compound(r.write()));
            }
            room = room_for(&l, f) + room_for(&r, f);
        }
        if eaten > 0 {
            for _ in 0..eaten {
                consume_item(d, "minecraft:wheat");
            }
        }
        if cow {
            let mut ext = get_compound(d, "extendedProperties");
            set(&mut ext, "wheatConsumed", Tag::Int(wheat));
            set(&mut ext, "milkTime", Tag::Int(milk_time));
            set(d, "extendedProperties", Tag::Compound(ext));
        }
    });
    rt.drops = 0;
    rt.milk = 0;
    rt.eaten = 0;
    rt.room = room;
    rt.flush_in = 20;
}

/// `InventoryActions.hasItem`: any of the 54 slots holds `item`.
fn has_item(d: &Compound, item: &str) -> bool {
    match tag(d, TAG_INVENTORY) {
        Some(Tag::List(l)) => l.iter().any(|e| matches!(e, Tag::Compound(c) if tag_str_is(c, "id", item))),
        _ => false,
    }
}

/// `InventoryActions.consumeItemInInventory`: one `item` out of the first slot below END_OF_INVENTORY holding it
/// (Java's loop stops at `j < END_OF_INVENTORY`).
fn consume_item(d: &mut Compound, item: &str) {
    let Some(Tag::List(list)) = d.get_mut(&key(TAG_INVENTORY)) else { return };
    let mut best: Option<(i32, usize)> = None;
    for (i, e) in list.iter().enumerate() {
        if let Tag::Compound(c) = e {
            let slot = tag_int(c, TAG_SLOT);
            if (0..END_OF_INVENTORY as i32).contains(&slot) && tag_str_is(c, "id", item) && best.is_none_or(|b| slot < b.0) {
                best = Some((slot, i));
            }
        }
    }
    let Some((_, i)) = best else { return };
    let mut empty = false;
    if let Tag::Compound(c) = &mut list[i] {
        let count = tag_int(c, "count").max(1) - 1;
        empty = count <= 0;
        set(c, "count", Tag::Int(count));
    }
    if empty {
        list.remove(i);
    }
}

fn now(host: &dyn Host, level: Option<LevelRef>) -> i64 {
    level.and_then(|l| l.game_time(host)).unwrap_or(0)
}

/// `ItemAdventureBackpack.onEquippedUpdate` → `BackpackAbilities.executeAbility`: the worn backpack's ability.
pub(crate) fn backpack_tick(host: &mut dyn ServerHost, player: u128) {
    if !BACKPACK_ABILITIES {
        return;
    }
    let Some(k) = wearable_key() else { return };
    let Some(pk) = k.get_existing(host, Holder::Player(player), |v| v.and_then(peek)).ok().flatten() else {
        forget(player);
        return;
    };
    let ty = types::by_meta(pk.meta);
    let Some(p) = host.player(player) else { return };
    let e = p.entity();
    // The registries the goals and the Host-less hooks read.
    if let Some(reg) = registry_of(ty.id) {
        let level = e.level(&*host);
        if let (Some(level), Some(pos)) = (level, e.position(&*host)) {
            reg.put(Wearer { uuid: player, entity: e.id(), level, pos, stamp: now(&*host, Some(level)) });
        }
    }
    if !ty.special {
        return;
    }
    // Runtime state: (re)load when the worn type changes.
    let mut rt = with_rt(|m| m.get(&player).filter(|r| r.meta == ty.meta).cloned());
    let mut rt = match rt.take() {
        Some(r) => r,
        None => {
            forget_registries(player, ty.id);
            load_rt(host, player, ty)
        }
    };
    let mut must_flush = false;
    run_ability(host, player, e, ty, pk, &mut rt, &mut must_flush);
    rt.flush_in -= 1;
    if must_flush || (rt.flush_in <= 0 && (rt.drops > 0 || rt.milk > 0)) {
        flush(host, player, &mut rt);
    } else if rt.flush_in <= 0 {
        rt.flush_in = 20;
    }
    with_rt(|m| m.insert(player, rt));
}

/// Drops a player's runtime state and registry entries (logout, or no backpack worn).
pub(crate) fn forget(player: u128) {
    let had = with_rt(|m| m.remove(&player).is_some());
    if had || !OCELOT_WEARERS.is_empty() || !HORSE_WEARERS.is_empty() || !IRON_GOLEM_WEARERS.is_empty() || !SPIDER_WEARERS.is_empty() {
        forget_registries(player, "");
    }
}

fn forget_registries(player: u128, keep: &str) {
    for (id, reg) in [("ocelot", &OCELOT_WEARERS), ("horse", &HORSE_WEARERS), ("iron_golem", &IRON_GOLEM_WEARERS), ("spider", &SPIDER_WEARERS)] {
        if id != keep {
            reg.remove(player);
        }
    }
}

/// Our potion effects: Java marks them with amplifier -1 (or the config level) and `ambient`; 26.3 has no
/// negative amplifiers, so ours are ambient with hidden particles (no potion of the game's makes that pair).
fn ours(a: &ActiveEffect) -> bool {
    a.ambient && !a.visible
}
fn ability_effect(key: EffectKey, duration: i32, amplifier: i32) -> ActiveEffect {
    ActiveEffect::new(key, duration, amplifier, true, false, true)
}

#[allow(clippy::too_many_arguments)]
fn run_ability(host: &mut dyn ServerHost, player: u128, e: EntityRef, ty: &BackpackType, pk: Peek, rt: &mut Rt, must_flush: &mut bool) {
    let Some(fx) = effect_keys() else { return };
    let living = LivingRef::new(e);
    match ty.id {
        "sunflower" => {
            // itemSunflower: every 120 s, +2 food / 0.2 saturation in the daytime sun.
            if rt.last_time <= 0 {
                if let (Some(level), Some(pos)) = (e.level(&*host), e.position(&*host)) {
                    let day = level.get_sky_darken(&*host).is_some_and(|d| d < 4);
                    let at = [pos[0].floor() as i32, (pos[1] + 1.0).floor() as i32, pos[2].floor() as i32];
                    if day && level.can_see_sky(&*host, at).unwrap_or(false)
                        && let Some(p) = host.player(player)
                    {
                        let _ = p.feed(host, 2, 0.2);
                    }
                }
                rt.last_time = secs(120);
            } else {
                rt.last_time -= 1;
            }
        }
        "bat" => item_bat(host, living, fx, pk.disable_nvision),
        "squid" => {
            // itemSquid: water breathing (and the bat's night vision) while under water.
            if e.is_under_water(&*host).unwrap_or(false) {
                let _ = living.add_effect(host, &ability_effect(fx.water_breathing, 19, 0));
                item_bat(host, living, fx, pk.disable_nvision);
            } else if living.effect(&*host, fx.water_breathing).is_some_and(|a| ours(&a)) {
                remove_ours(host, living, fx.night_vision, None);
                remove_ours(host, living, fx.water_breathing, None);
            }
        }
        "pigman" => item_pigman(host, living, fx),
        "dragon" => {
            item_bat(host, living, fx, pk.disable_nvision);
            item_pigman(host, living, fx);
            if DRAGON_BACKPACK_REGEN != 0 {
                let regen = living.effect(&*host, fx.regeneration);
                let hurt = matches!((living.health(&*host), living.max_health(&*host)), (Some(h), Some(m)) if h < m);
                if hurt {
                    if regen.is_none_or(|a| a.amplifier < DRAGON_BACKPACK_REGEN - 1 || a.duration < 20) {
                        let _ = living.add_effect(host, &ability_effect(fx.regeneration, 900, DRAGON_BACKPACK_REGEN - 1));
                    }
                } else if regen.is_some_and(|a| a.amplifier == DRAGON_BACKPACK_REGEN - 1 && ours(&a)) {
                    let _ = living.remove_effect(host, fx.regeneration);
                }
            }
            if DRAGON_BACKPACK_DAMAGE != 0 {
                let s = living.effect(&*host, fx.strength);
                if s.is_none_or(|a| a.amplifier < DRAGON_BACKPACK_DAMAGE - 1 || a.duration < 222) {
                    let _ = living.add_effect(host, &ability_effect(fx.strength, 239, DRAGON_BACKPACK_DAMAGE - 1));
                }
            }
        }
        "rainbow" => {
            // itemRainbow: 150 s of Nyan after a golden apple (lastTime), then the steady speed.
            let note = rt.last_time - 1;
            if (0..secs(147)).contains(&note) {
                if RAINBOW_BACKPACK_SSPEED != 0 {
                    let _ = living.add_effect(host, &ability_effect(fx.speed, 60, RAINBOW_BACKPACK_SSPEED - 1));
                }
                if RAINBOW_BACKPACK_SJUMP != 0 {
                    let _ = living.add_effect(host, &ability_effect(fx.jump_boost, 60, RAINBOW_BACKPACK_SJUMP - 1));
                }
                if note % 2 == 0 {
                    nyan_particles(host, e);
                }
            }
            let speed = living.effect(&*host, fx.speed);
            if RAINBOW_BACKPACK_SPEED != 0 && speed.is_none_or(|a| a.duration < 222) {
                let _ = living.add_effect(host, &ability_effect(fx.speed, 239, RAINBOW_BACKPACK_SPEED - 1));
            }
            rt.last_time = note;
        }
        "cactus" | "melon" => {
            // itemCactus/itemMelon: 2 mB in water and 1 mB in rain, every 5 ticks, into both tanks.
            let mut drops = 0;
            if e.is_in_water(&*host).unwrap_or(false) {
                drops += 2;
            }
            if is_under_rain(host, e) {
                drops += 1;
            }
            if rt.last_time <= 0 && drops > 0 {
                rt.last_time = 5;
                if rt.room > 0 {
                    rt.drops += drops;
                }
            } else {
                rt.last_time -= 1;
            }
        }
        "pig" => {
            // itemPig: oinks every 0..60 s.
            let mut oink = rt.last_time - 1;
            if oink <= 0 {
                let _ = e.play_sound(host, "minecraft:entity.pig.ambient", 0.8, 1.0);
                oink = secs(crate::abilities::rand_int(61));
            }
            rt.last_time = oink;
        }
        "slime" => {
            // itemSlime: speed under the full moon at night; a slime sound and trail while sprinting on ground.
            if let Some(level) = e.level(&*host) {
                let night = level.get_sky_darken(&*host).is_some_and(|d| d >= 4);
                let full_moon = level.day_time(&*host).is_some_and(|t| (t / 24000).rem_euclid(8) == 0);
                if full_moon && night {
                    let _ = living.add_effect(host, &ability_effect(fx.speed, 100, 0));
                }
            }
            if e.on_ground(&*host).unwrap_or(false) && e.is_sprinting(&*host).unwrap_or(false) {
                let mut slime = if rt.last_time > 0 { rt.last_time - 1 } else { 5 };
                if slime <= 0 {
                    slime_particles(host, e);
                    let pitch = rand_float() - rand_float();
                    let _ = e.play_sound(host, "minecraft:entity.slime.squish_small", 0.6, pitch);
                    slime = 5;
                }
                rt.last_time = slime;
            }
        }
        "chicken" => {
            // itemChicken: plops an egg every 200..290 s.
            let mut egg = rt.last_time - 1;
            if egg <= 0 {
                let pitch = (rand_float() - rand_float()) * 0.3 + 1.0;
                let _ = e.play_sound(host, "minecraft:entity.chicken.egg", 1.0, pitch);
                if let Some(k) = keys() {
                    let _ = living.drop(host, ItemStack::of(k.egg), false, false);
                }
                egg = secs(200 + 10 * rand_int(10));
            }
            rt.last_time = egg;
        }
        "creeper" => item_creeper(host, e, rt),
        "cow" | "mooshroom" => item_cow(host, player, e, ty, rt, must_flush),
        "wolf" => {
            // itemWolf: every 20 ticks, wolves within 16 that are angry at the player forget it.
            let mut check = rt.last_time - 1;
            if check <= 0 {
                check = 20;
                calm_wolves(host, e);
            }
            rt.last_time = check;
        }
        "ocelot" => {
            // itemOcelot: every 20 ticks Java gives nearby creepers the avoid task; ours have it from birth
            // (goals.rs) and read OCELOT_WEARERS, which the tick keeps.
            let mut check = rt.last_time - 1;
            if check <= 0 {
                check = 20;
            }
            rt.last_time = check;
        }
        // itemIronGolem and itemBlaze do nothing.
        _ => {}
    }
}

/// `itemBat`: night vision, refreshed below 222 ticks, unless toggled off; toggled off removes ours.
fn item_bat(host: &mut dyn ServerHost, living: LivingRef, fx: &EffectKeys, disabled: bool) {
    let nv = living.effect(&*host, fx.night_vision);
    if nv.as_ref().is_none_or(|a| a.duration < 222) && !disabled {
        let _ = living.add_effect(host, &ability_effect(fx.night_vision, 239, 0));
    } else if nv.is_some() && disabled {
        remove_ours(host, living, fx.night_vision, None);
    }
}

/// `itemPigman`: fire resistance, refreshed below 222 ticks.
fn item_pigman(host: &mut dyn ServerHost, living: LivingRef, fx: &EffectKeys) {
    if living.effect(&*host, fx.fire_resistance).is_none_or(|a| a.duration < 222) {
        let _ = living.add_effect(host, &ability_effect(fx.fire_resistance, 239, 0));
    }
}

/// Removes `key` if it is one of ours (and of `amplifier` when given), as BackpackRemovals does.
fn remove_ours(host: &mut dyn ServerHost, living: LivingRef, key: EffectKey, amplifier: Option<i32>) {
    if living.effect(&*host, key).is_some_and(|a| ours(&a) && amplifier.is_none_or(|m| a.amplifier == m)) {
        let _ = living.remove_effect(host, key);
    }
}

/// `isUnderRain`: lightning could strike at the feet or the head (raining, open sky, a rainy biome).
fn is_under_rain(host: &mut dyn ServerHost, e: EntityRef) -> bool {
    let (Some(level), Some(pos)) = (e.level(&*host), e.position(&*host)) else { return false };
    let h = e.dimensions(&*host).map_or(1.8, |d| d[1]);
    let feet = [pos[0].floor() as i32, pos[1].floor() as i32, pos[2].floor() as i32];
    let head = [feet[0], (pos[1] + h).floor() as i32, feet[2]];
    level.is_raining_at(&*host, feet).unwrap_or(false) || level.is_raining_at(&*host, head).unwrap_or(false)
}

/// `itemCreeper`: while sneaking, every 20 ticks, a primed hiss when another player is within 3 blocks (then
/// quiet for 120 s). Alone, Java keeps looking every tick without saving the timer.
fn item_creeper(host: &mut dyn ServerHost, e: EntityRef, rt: &mut Rt) {
    let mut pssst = rt.last_time - 1;
    if pssst <= 0 {
        pssst = 20;
        if e.is_shift_key_down(&*host).unwrap_or(false) {
            let (Some(level), Some(pos)) = (e.level(&*host), e.position(&*host)) else { return };
            let min = [pos[0] - 5.0, pos[1] - 1.0, pos[2] - 5.0];
            let max = [pos[0] + 6.0, pos[1] + 2.0, pos[2] + 6.0];
            let mut any = false;
            let mut near_player = false;
            let me = e.id();
            let _ = level.visit_entities_in(&*host, min, max, &mut |o| {
                if o.id() != me {
                    any = true;
                    if host.living(o).and_then(|l| l.player(&*host)).is_some()
                        && o.position(&*host).is_some_and(|q| dist(q, pos) <= 3.0)
                    {
                        near_player = true;
                    }
                }
                std::ops::ControlFlow::Continue(())
            });
            if !any {
                return;
            }
            if near_player {
                let _ = e.play_sound(host, "minecraft:entity.creeper.primed", 1.2, 0.5);
                pssst = secs(120);
            }
        }
    }
    rt.last_time = pssst;
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// `itemCow` / `itemMooshroom`: eats a wheat every 20 ticks; 16 wheat make 1000 mB, 1 mB a tick.
fn item_cow(host: &mut dyn ServerHost, player: u128, e: EntityRef, ty: &BackpackType, rt: &mut Rt, must_flush: &mut bool) {
    // Both tanks full of something else, or full: Java returns before touching anything.
    if rt.room - rt.milk <= 0 {
        return;
    }
    let mut wheat = 0;
    let mut milk_time = -1;
    if rt.cow_keys {
        wheat = rt.wheat;
        milk_time = rt.milk_time - 1;
    }
    let mut eat = (rt.last_time - 1).max(0);
    if eat <= 0 && milk_time <= 0 {
        let has_wheat = rt.eaten == 0
            && wearable_key()
                .and_then(|k| {
                    k.get_existing(host, Holder::Player(player), |v| v.and_then(data_ref).map(|d| has_item(d, "minecraft:wheat")))
                        .ok()
                        .flatten()
                })
                .unwrap_or(false);
        if has_wheat {
            eat = 20;
            rt.eaten += 1;
            wheat += 1;
            *must_flush = true;
        }
    }
    if wheat == 16 {
        wheat = 0;
        milk_time = 999;
        let _ = e.play_sound(host, "minecraft:entity.cow.ambient", 1.0, 1.0);
    }
    if milk_time >= 0 {
        rt.milk += 1;
    }
    if milk_time < -1 {
        milk_time = -1;
    }
    rt.wheat = wheat;
    rt.milk_time = milk_time;
    rt.cow_keys = true;
    rt.last_time = eat;
    let _ = ty;
}

/// `itemWolf`'s reset: `setAngry(false)`, no attack or revenge target. 26.3 wolves keep their anger as a target
/// UUID and a timer (NeutralMob); clearing both and the target is the same.
fn calm_wolves(host: &mut dyn ServerHost, e: EntityRef) {
    let (Some(level), Some(pos)) = (e.level(&*host), e.position(&*host)) else { return };
    let min = [pos[0] - 16.0, pos[1] - 4.0, pos[2] - 16.0];
    let max = [pos[0] + 17.0, pos[1] + 5.0, pos[2] + 17.0];
    let me = e.id();
    let mut angry = Vec::new();
    let _ = level.visit_entities_in(&*host, min, max, &mut |o| {
        if o.kind(&*host).and_then(|k| k.id(&*host)).is_some_and(|n| n.as_ref() == "minecraft:wolf")
            && let Some(m) = host.mob(o)
            && m.target(&*host).is_some_and(|t| t.entity().id() == me)
        {
            angry.push(m);
        }
        std::ops::ControlFlow::Continue(())
    });
    for m in angry {
        let _ = m.set_target(host, None);
        let mut calm = Compound::new();
        set(&mut calm, "AngerTime", Tag::Int(0));
        set(&mut calm, "AngryAt", Tag::IntArray(vec![0, 0, 0, 0]));
        let _ = m.entity().merge_nbt(host, calm);
    }
}

/// `Visuals.NyanParticles` (sent as EntityParticlePacket NYAN_PARTICLE): a trail of colored notes behind the player.
fn nyan_particles(host: &mut dyn ServerHost, e: EntityRef) {
    let (Some(k), Some(level), Some(pos)) = (keys(), e.level(&*host), e.position(&*host)) else { return };
    let opts = ParticleOptions::simple(k.note_particle);
    let _ = level.send_particles(host, &opts, None, [pos[0], pos[1] + 1.0, pos[2]], [0.3, 0.3, 0.3], 1.0, 2);
}

/// `Visuals.SlimeParticles` (EntityParticlePacket SLIME_PARTICLE): slime crumbs at the feet.
fn slime_particles(host: &mut dyn ServerHost, e: EntityRef) {
    let (Some(k), Some(level), Some(pos)) = (keys(), e.level(&*host), e.position(&*host)) else { return };
    let opts = ParticleOptions::simple(k.slime_particle);
    let _ = level.send_particles(host, &opts, None, [pos[0], pos[1] + 0.1, pos[2]], [0.25, 0.0, 0.25], 0.0, 4);
}

// ---- Removals

/// `onUnequipped` → `BackpackAbilities.executeRemoval` (`BackpackRemovals.item*`), for the REMOVAL types; also
/// writes the in-memory `lastTime` back and clears the runtime state.
pub(crate) fn removal(host: &mut dyn ServerHost, player: u128, meta: u8) {
    let ty = types::by_meta(meta);
    let rt = with_rt(|m| m.remove(&player));
    forget_registries(player, "");
    let (Some(p), Some(fx)) = (host.player(player), effect_keys()) else { return };
    let living = LivingRef::new(p.entity());
    if let Some(mut rt) = rt
        && rt.meta == meta
        && ty.special
    {
        // The backpack still on the back when onUnequipped runs: keep its counters (and pending drops).
        flush(host, player, &mut rt);
    }
    if !ty.removal {
        return;
    }
    match ty.id {
        "bat" => remove_ours(host, living, fx.night_vision, None),
        "squid" => {
            remove_ours(host, living, fx.night_vision, None);
            remove_ours(host, living, fx.water_breathing, None);
        }
        "pigman" => remove_ours(host, living, fx.fire_resistance, None),
        "dragon" => {
            remove_ours(host, living, fx.night_vision, None);
            remove_ours(host, living, fx.fire_resistance, None);
            remove_ours(host, living, fx.strength, Some(DRAGON_BACKPACK_DAMAGE - 1));
            remove_ours(host, living, fx.regeneration, Some(DRAGON_BACKPACK_REGEN - 1));
        }
        "rainbow" => {
            // BackpackRemovals.itemRainbow: only once the Nyan time is over, then the steady speed goes.
            let last = wearable_key()
                .and_then(|k| k.get_existing(host, Holder::Player(player), |v| v.and_then(data_ref).map(|d| tag_int(d, TAG_LAST_TIME))).ok().flatten())
                .unwrap_or(0);
            if last > 0 {
                return;
            }
            edit_worn_data(host, player, |d| set(d, TAG_LAST_TIME, Tag::Int(0)));
            remove_ours(host, living, fx.speed, Some(RAINBOW_BACKPACK_SPEED - 1));
        }
        _ => {}
    }
}

// ---- Tile abilities

/// `TileAdventureBackpack.updateEntity` → `executeTileAbility` (`tileCactus`, `tileMelon` → `fillWithRain`): while it
/// rains on the open sky, 2 mB into both tanks every 5 ticks. Returns true when the tanks changed.
pub(crate) fn tile_tick(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], data: &mut Compound) -> bool {
    if !BACKPACK_ABILITIES {
        return false;
    }
    let ty = types::by_meta(get_byte(data, TAG_TYPE) as u8);
    let fluid = match ty.id {
        "cactus" => "minecraft:water",
        "melon" => FLUID_MELON_JUICE,
        _ => return false,
    };
    if !(level.is_raining(&*host).unwrap_or(false) && level.can_see_sky(&*host, pos).unwrap_or(false)) {
        return false;
    }
    let mut drop = get_int(data, TAG_LAST_TIME) - 1;
    let mut changed = false;
    if drop <= 0 {
        let (mut l, mut r) = tanks_of(data);
        let got = r.fill(fluid, 2, true) + l.fill(fluid, 2, true);
        if got > 0 {
            set(data, TAG_LEFT_TANK, Tag::Compound(l.write()));
            set(data, TAG_RIGHT_TANK, Tag::Compound(r.write()));
            changed = true;
        }
        drop = 5;
    }
    set(data, TAG_LAST_TIME, Tag::Int(drop));
    changed
}

// ---- Toggles and events

/// `ServerActions.toggleNightVision`: flips `disableNVision` on the worn backpack, with the bat's sound and the chat
/// line (Java plays and prints them on the client; here the server sends them to the player).
pub(crate) fn toggle_night_vision(host: &mut dyn ServerHost, player: u128) {
    let Some(meta) = worn_backpack_meta(host, player) else { return };
    if !types::by_meta(meta).night_vision {
        return;
    }
    let mut now_disabled = false;
    edit_worn_data(host, player, |d| {
        now_disabled = !get_bool(d, TAG_DISABLE_NVISION);
        set_bool(d, TAG_DISABLE_NVISION, now_disabled);
    });
    let Some(p) = host.player(player) else { return };
    if now_disabled {
        let _ = p.play_sound(host, "minecraft:entity.bat.death", SoundSource::Players, 0.2, 2.0);
    } else {
        let _ = p.play_sound(host, "minecraft:entity.bat.ambient", SoundSource::Players, 0.2, 1.0);
    }
    if CHAT_SPAM {
        let msg = if now_disabled { "adventurebackpack:messages.nightvision.off" } else { "adventurebackpack:messages.nightvision.on" };
        let _ = p.tell(host, Text::translate(msg, Vec::new()));
    }
}

/// `PlayerEventHandler.playerDies`: a Creeper backpack explodes with its wearer (power 4, no fire).
pub(crate) fn on_player_death(host: &mut dyn ServerHost, player: u128) {
    if !is_wearing(host, player, "creeper") {
        return;
    }
    let Some(p) = host.player(player) else { return };
    let e = p.entity();
    let (Some(level), Some(pos)) = (e.level(&*host), e.position(&*host)) else { return };
    let _ = level.explode(host, Some(e), pos, 4.0, false, ExplosionInteraction::Mob, ExplosionSettings::default());
}

/// `GeneralEventHandler.eatGoldenApple`: a Rainbow wearer who ate a golden apple gets 150 s of Nyan.
pub(crate) fn on_golden_apple(host: &mut dyn ServerHost, player: u128) {
    if !BACKPACK_ABILITIES || !is_wearing(host, player, "rainbow") {
        return;
    }
    let meta = types::by_id("rainbow").map_or(57, |t| t.meta);
    let mut rt = with_rt(|m| m.get(&player).filter(|r| r.meta == meta).cloned()).unwrap_or_else(|| {
        let ty = types::by_meta(meta);
        load_rt(host, player, ty)
    });
    if rt.last_time > 0 {
        return;
    }
    rt.last_time = secs(150);
    with_rt(|m| m.insert(player, rt));
    let Some(p) = host.player(player) else { return };
    let _ = p.tell(host, rainbow_text("NYANCAT"));
    let _ = p.entity().play_sound(host, "adventurebackpack:nyan", 1.0, 1.0);
}

/// `Utils.makeItRainbow`: each letter in the next of the rainbow's chat colors.
fn rainbow_text(s: &str) -> Text {
    const COLORS: [&str; 7] = ["§c", "§6", "§e", "§a", "§b", "§9", "§d"];
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        out.push_str(COLORS[i % COLORS.len()]);
        out.push(ch);
    }
    Text::literal(out)
}

/// `ServerActions.electrify` (GeneralEventHandler.detectLightning): lightning turns a worn Pig pack into a Pigman
/// one and a Diamond pack into an Electric one.
pub(crate) fn on_struck_by_lightning(host: &mut dyn ServerHost, entity: EntityRef) {
    let Some(player) = host.living(entity).and_then(|l| l.player(&*host)) else { return };
    let Some(uuid) = player.entity().uuid(host) else { return };
    let Some(meta) = worn_backpack_meta(host, uuid) else { return };
    let to = match types::by_meta(meta).id {
        "pig" => "pigman",
        "diamond" => "electric",
        _ => return,
    };
    if let Some(t) = types::by_id(to) {
        edit_worn_data(host, uuid, |d| set(d, TAG_TYPE, Tag::Byte(t.meta as i8)));
    }
}

/// `PlayerEventHandler.onFall` (Host-less loop hook): no fall damage with an Iron Golem pack; a ridden friendly
/// spider takes none under 5 blocks. True cancels the fall.
pub(crate) fn cancel_fall(entity: u32, kind: &str, distance: f64) -> bool {
    match kind {
        "minecraft:player" => BACKPACK_ABILITIES && IRON_GOLEM_WEARERS.has_entity(entity),
        ENTITY_FRIENDLY_SPIDER => distance < 5.0 && spider::is_ridden(entity),
        _ => false,
    }
}

/// `minecraft:custom_name` (a stack's `hasDisplayName`), read raw.
struct CustomName;
impl Component for CustomName {
    type Value = Tag;
    fn id(&self) -> &str {
        "minecraft:custom_name"
    }
    fn decode(&self, value: &Tag) -> Option<Tag> {
        Some(value.clone())
    }
    fn encode(&self, value: Tag) -> Tag {
        value
    }
}

/// `entity_join_level`: a friendly spider's goals; a tame named horse's follow range (`makeHorsesFollowOwner`).
pub(crate) fn on_entity_join(host: &mut dyn ServerHost, kind: &str, entity: EntityRef) {
    if kind == ENTITY_FRIENDLY_SPIDER {
        spider::on_join(host, entity);
    } else if BACKPACK_ABILITIES && goals::HORSES.contains(&kind) {
        goals::on_horse_join(host, entity);
    }
}

/// `PlayerEventHandler.interactWithCreatures` (server): the Spider pack's spiders, and naming a tame horse.
pub(crate) fn on_entity_interact(host: &mut dyn ServerHost, entity: i32, kind: &str, stack: Option<&ItemStack>) -> Option<InteractionResult> {
    let player = host.players().acting_player()?;
    let target = host.entity(entity as u32)?;
    match kind {
        "minecraft:spider" | "minecraft:cave_spider" | ENTITY_FRIENDLY_SPIDER => {
            spider::on_interact(host, player, target, kind).then_some(InteractionResult::Success)
        }
        k if goals::HORSES.contains(&k) => {
            let named_tag = stack.is_some_and(|s| keys().is_some_and(|k| s.item() == k.name_tag) && s.get(&CustomName).is_some());
            if named_tag && let Some(uuid) = player.entity().uuid(host) {
                goals::on_name_horse(host, uuid, target);
            }
            // The name tag still names it, as vanilla does.
            None
        }
        _ => None,
    }
}

// ---- Randomness (Java's world.rand draws; not world-seeded)

fn rng_next() -> u64 {
    use std::sync::atomic::AtomicU64;
    static STATE: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    let mut x = STATE.load(Ordering::Relaxed);
    if x == 0x9E37_79B9_7F4A_7C15 {
        x ^= std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    STATE.store(x, Ordering::Relaxed);
    x
}
/// `rand.nextInt(bound)`.
pub(crate) fn rand_int(bound: i32) -> i32 {
    if bound <= 0 {
        return 0;
    }
    (rng_next() % bound as u64) as i32
}
/// `rand.nextFloat()`.
pub(crate) fn rand_float() -> f32 {
    (rng_next() >> 40) as f32 / (1u64 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv_entry(slot: i32, id: &str, count: i32) -> Tag {
        let mut c = Compound::new();
        set(&mut c, TAG_SLOT, Tag::Byte(slot as i8));
        set(&mut c, "id", Tag::String(JavaString::from(id)));
        set(&mut c, "count", Tag::Int(count));
        Tag::Compound(c)
    }

    #[test]
    fn consume_takes_lowest_slot_below_end() {
        let mut d = Compound::new();
        set(&mut d, TAG_INVENTORY, Tag::List(vec![inv_entry(5, "minecraft:wheat", 1), inv_entry(2, "minecraft:wheat", 3), inv_entry(47, "minecraft:wheat", 9)]));
        assert!(has_item(&d, "minecraft:wheat"));
        consume_item(&mut d, "minecraft:wheat");
        let Some(Tag::List(l)) = d.get(&key(TAG_INVENTORY)) else { panic!() };
        assert_eq!(l.len(), 3);
        consume_item(&mut d, "minecraft:wheat");
        consume_item(&mut d, "minecraft:wheat");
        consume_item(&mut d, "minecraft:wheat");
        let Some(Tag::List(l)) = d.get(&key(TAG_INVENTORY)) else { panic!() };
        // Slots 2 (3) and 5 (1) are gone; slot 47 (END_OF_INVENTORY) is never taken, as Java's loop stops before it.
        assert_eq!(l.len(), 1);
        consume_item(&mut d, "minecraft:wheat");
        let Some(Tag::List(l)) = d.get(&key(TAG_INVENTORY)) else { panic!() };
        assert_eq!(l.len(), 1);
    }

    #[test]
    fn tank_room() {
        let mut t = Tank::new(BASIC_TANK_CAPACITY);
        assert_eq!(room_for(&t, FLUID_MILK), 4000);
        t.fill("minecraft:water", 10, true);
        assert_eq!(room_for(&t, FLUID_MILK), 0);
        assert_eq!(room_for(&t, "minecraft:water"), 3990);
    }

    #[test]
    fn rand_bounds() {
        for _ in 0..1000 {
            let v = rand_int(61);
            assert!((0..61).contains(&v));
            let f = rand_float();
            assert!((0.0..1.0).contains(&f));
        }
    }
}
