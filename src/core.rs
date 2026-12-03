//! Shared ids and data shapes every module uses. Owned by the lead session: change a shape here only with a note in
//! PORT-PLAN.md, since the backpack, render, abilities and flight modules all read them.
//!
//! Data model (1:1 with Java's NBT, so the Java code ports line for line):
//! - A wearable item (backpack, copter pack, coal jetpack) keeps Java's `wearableData` compound in the component
//!   `adventurebackpack:wearable_data` (a Compound, same keys as Java: `type`, `inventory`, `leftTank`, `rightTank`,
//!   `disableCycling`, `disableNVision`, `lastTime` for a backpack; `fuelTank`, `status`, `inventory` for the copter;
//!   `waterTank`, `steamTank`, `inventory`, ... for the jetpack). Inventory entries are 26.3 item stack compounds
//!   (`ItemStack::to_nbt`) with an extra byte `Slot`. A tank is `{FluidName: "minecraft:water", Amount: <mB>}` (Java's
//!   `FluidTank.writeToNBT`, with 26.3 fluid ids); an empty tank is `{Empty: ""}` or absent.
//! - The worn item (`BackpackProperty.wearable`) is the player attachment `adventurebackpack:wearable`: the worn
//!   stack's saved compound (`ItemStack::to_nbt`), an empty compound when nothing is worn. Saved, synced to the
//!   player and its trackers (the worn model reads it from `EntityRenderState::attachments`), copied on death (the
//!   death handler empties it first unless the stack should stay: keepInventory or soulbound).
//! - The rest of `BackpackProperty` (stored spawn, campfire, forceCampFire, sleeping flags) is the player attachment
//!   `adventurebackpack:property` (saved, not synced, copied on death), same keys as Java's `saveNBTData`.

use mod_api::*;
use std::sync::{Mutex, OnceLock};

pub(crate) const NS: &str = "adventurebackpack";

// ---- Items (Java registry names in snake case; `backpackComponent`'s metas are split into their own items, as 26.3
// flattens metadata).
pub(crate) const MACHETE: &str = "adventurebackpack:machete";
pub(crate) const CLOCKWORK_CROSSBOW: &str = "adventurebackpack:clockwork_crossbow";
pub(crate) const ADVENTURE_HAT: &str = "adventurebackpack:adventure_hat";
pub(crate) const ADVENTURE_SUIT: &str = "adventurebackpack:adventure_suit";
pub(crate) const ADVENTURE_PANTS: &str = "adventurebackpack:adventure_pants";
pub(crate) const PISTON_BOOTS: &str = "adventurebackpack:piston_boots";
pub(crate) const COPTER_PACK: &str = "adventurebackpack:copter_pack";
pub(crate) const COAL_JETPACK: &str = "adventurebackpack:coal_jetpack";
pub(crate) const BACKPACK: &str = "adventurebackpack:adventure_backpack";
pub(crate) const HOSE: &str = "adventurebackpack:backpack_hose";
pub(crate) const MELON_JUICE_BOTTLE: &str = "adventurebackpack:melon_juice_bottle";
// backpackComponent metas 1..=9
pub(crate) const SLEEPING_BAG_ITEM: &str = "adventurebackpack:sleeping_bag";
pub(crate) const BACKPACK_TANK: &str = "adventurebackpack:backpack_tank";
pub(crate) const HOSE_HEAD: &str = "adventurebackpack:hose_head";
pub(crate) const MACHETE_HANDLE: &str = "adventurebackpack:machete_handle";
pub(crate) const COPTER_ENGINE: &str = "adventurebackpack:copter_engine";
pub(crate) const COPTER_BLADES: &str = "adventurebackpack:copter_blades";
pub(crate) const INFLATABLE_BOAT: &str = "adventurebackpack:inflatable_boat";
pub(crate) const INFLATABLE_BOAT_MOTORIZED: &str = "adventurebackpack:inflatable_boat_motorized";
pub(crate) const HYDRO_BLADES: &str = "adventurebackpack:hydro_blades";

// ---- Blocks
pub(crate) const BLOCK_BACKPACK: &str = "adventurebackpack:block_backpack";
// E1: the id ends in `_bed` because Sunrise tells beds by that suffix (BlockPropsGame.is_bed); Java's blockSleepingBag.
pub(crate) const BLOCK_SLEEPING_BAG: &str = "adventurebackpack:sleeping_bag_bed";
pub(crate) const BLOCK_CAMP_FIRE: &str = "adventurebackpack:block_camp_fire";

// ---- Fluids (Java's FluidMilk, FluidMelonJuice, FluidMushroomStew)
pub(crate) const FLUID_MILK: &str = "adventurebackpack:milk";
pub(crate) const FLUID_MELON_JUICE: &str = "adventurebackpack:melon_juice";
pub(crate) const FLUID_MUSHROOM_STEW: &str = "adventurebackpack:mushroom_stew";

// ---- Entities
pub(crate) const ENTITY_INFLATABLE_BOAT: &str = "adventurebackpack:inflatable_boat";
pub(crate) const ENTITY_FRIENDLY_SPIDER: &str = "adventurebackpack:rideable_spider";

// ---- Components and attachments
pub(crate) const COMP_WEARABLE: &str = "adventurebackpack:wearable_data";
pub(crate) const ATT_WEARABLE: &str = "adventurebackpack:wearable";
pub(crate) const ATT_PROPERTY: &str = "adventurebackpack:property";

// ---- Constants (common/Constants.java)
pub(crate) const BUCKET: i32 = 1000;
pub(crate) const BASIC_TANK_CAPACITY: i32 = BUCKET * 4;
pub(crate) const INVENTORY_SIZE: usize = 54;
pub(crate) const INVENTORY_SPECIAL_SIZE: usize = 6;
pub(crate) const INVENTORY_MAIN_SIZE: usize = INVENTORY_SIZE - INVENTORY_SPECIAL_SIZE;
pub(crate) const END_OF_INVENTORY: usize = INVENTORY_MAIN_SIZE - 1;
pub(crate) const TOOL_UPPER: usize = END_OF_INVENTORY + 1;
pub(crate) const TOOL_LOWER: usize = TOOL_UPPER + 1;
pub(crate) const BUCKET_IN_LEFT: usize = TOOL_LOWER + 1;
pub(crate) const BUCKET_OUT_LEFT: usize = BUCKET_IN_LEFT + 1;
pub(crate) const BUCKET_IN_RIGHT: usize = BUCKET_OUT_LEFT + 1;
pub(crate) const BUCKET_OUT_RIGHT: usize = BUCKET_IN_RIGHT + 1;

pub(crate) const TAG_TYPE: &str = "type";
pub(crate) const TAG_INVENTORY: &str = "inventory";
pub(crate) const TAG_SLOT: &str = "Slot";
pub(crate) const TAG_LEFT_TANK: &str = "leftTank";
pub(crate) const TAG_RIGHT_TANK: &str = "rightTank";
pub(crate) const TAG_DISABLE_CYCLING: &str = "disableCycling";
pub(crate) const TAG_DISABLE_NVISION: &str = "disableNVision";
pub(crate) const TAG_LAST_TIME: &str = "lastTime";

pub(crate) mod jetpack {
    use super::BUCKET;
    pub(crate) const MAX_TEMPERATURE: i32 = 200;
    pub(crate) const WATER_CAPACITY: i32 = BUCKET * 8;
    pub(crate) const STEAM_CAPACITY: i32 = BUCKET * 16;
    pub(crate) const INVENTORY_SIZE: usize = 3;
    pub(crate) const BUCKET_IN: usize = 0;
    pub(crate) const BUCKET_OUT: usize = 1;
    pub(crate) const FUEL_SLOT: usize = 2;
    pub(crate) const TAG_WATER_TANK: &str = "waterTank";
    pub(crate) const TAG_STEAM_TANK: &str = "steamTank";
}

pub(crate) mod copter {
    use super::BUCKET;
    pub(crate) const FUEL_CAPACITY: i32 = BUCKET * 16;
    pub(crate) const INVENTORY_SIZE: usize = 2;
    pub(crate) const BUCKET_IN: usize = 0;
    pub(crate) const BUCKET_OUT: usize = 1;
    pub(crate) const TAG_STATUS: &str = "status";
    pub(crate) const TAG_FUEL_TANK: &str = "fuelTank";
}

// ---- The wearable_data component

/// `adventurebackpack:wearable_data`: Java's `wearableData` compound on a backpack, copter pack or jetpack stack.
pub(crate) struct WearableData;
impl Component for WearableData {
    type Value = Compound;
    fn id(&self) -> &str {
        COMP_WEARABLE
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

// ---- Compound helpers (Java's NBTTagCompound getters: a missing or mistyped key reads as 0 / false / empty)

pub(crate) fn key(k: &str) -> JavaString {
    JavaString::from(k)
}
pub(crate) fn get_byte(c: &Compound, k: &str) -> i8 {
    match c.get(&key(k)) {
        Some(Tag::Byte(v)) => *v,
        Some(Tag::Short(v)) => *v as i8,
        Some(Tag::Int(v)) => *v as i8,
        _ => 0,
    }
}
pub(crate) fn get_int(c: &Compound, k: &str) -> i32 {
    match c.get(&key(k)) {
        Some(Tag::Byte(v)) => i32::from(*v),
        Some(Tag::Short(v)) => i32::from(*v),
        Some(Tag::Int(v)) => *v,
        Some(Tag::Long(v)) => *v as i32,
        _ => 0,
    }
}
pub(crate) fn get_long(c: &Compound, k: &str) -> i64 {
    match c.get(&key(k)) {
        Some(Tag::Int(v)) => i64::from(*v),
        Some(Tag::Long(v)) => *v,
        _ => 0,
    }
}
pub(crate) fn get_bool(c: &Compound, k: &str) -> bool {
    get_byte(c, k) != 0
}
pub(crate) fn get_string(c: &Compound, k: &str) -> String {
    match c.get(&key(k)) {
        Some(Tag::String(s)) => s.to_string_lossy().to_string(),
        _ => String::new(),
    }
}
pub(crate) fn get_compound(c: &Compound, k: &str) -> Compound {
    match c.get(&key(k)) {
        Some(Tag::Compound(v)) => v.clone(),
        _ => Compound::new(),
    }
}
pub(crate) fn set(c: &mut Compound, k: &str, v: Tag) {
    c.insert(key(k), v);
}
pub(crate) fn set_bool(c: &mut Compound, k: &str, v: bool) {
    set(c, k, Tag::Byte(i8::from(v)));
}

// ---- Tanks: Java's FluidTank in NBT

/// A fluid tank as Java's `FluidTank`: a fluid id (26.3, `minecraft:water`) and an amount in mB, with a capacity.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tank {
    pub fluid: String,
    pub amount: i32,
    pub capacity: i32,
}
impl Tank {
    pub fn new(capacity: i32) -> Self {
        Self { fluid: String::new(), amount: 0, capacity }
    }
    pub fn is_empty(&self) -> bool {
        self.amount <= 0 || self.fluid.is_empty()
    }
    /// `FluidTank.readFromNBT`: `{FluidName, Amount}`, else empty.
    pub fn read(c: &Compound, capacity: i32) -> Self {
        let fluid = get_string(c, "FluidName");
        let amount = get_int(c, "Amount");
        if fluid.is_empty() || amount <= 0 {
            return Self::new(capacity);
        }
        Self { fluid, amount, capacity }
    }
    /// `FluidTank.writeToNBT`.
    pub fn write(&self) -> Compound {
        let mut c = Compound::new();
        if self.is_empty() {
            set(&mut c, "Empty", Tag::String(JavaString::from("")));
        } else {
            set(&mut c, "FluidName", Tag::String(JavaString::from(self.fluid.as_str())));
            set(&mut c, "Amount", Tag::Int(self.amount));
        }
        c
    }
    /// `FluidTank.fill`: how much of `amount` of `fluid` fits (and is added when `doFill`).
    pub fn fill(&mut self, fluid: &str, amount: i32, do_fill: bool) -> i32 {
        if amount <= 0 || fluid.is_empty() {
            return 0;
        }
        if !self.is_empty() && self.fluid != fluid {
            return 0;
        }
        let room = self.capacity - if self.is_empty() { 0 } else { self.amount };
        let filled = amount.min(room).max(0);
        if do_fill && filled > 0 {
            if self.is_empty() {
                self.fluid = fluid.to_owned();
                self.amount = 0;
            }
            self.amount += filled;
        }
        filled
    }
    /// `FluidTank.drain`: up to `amount`, returning the fluid and the amount drained.
    pub fn drain(&mut self, amount: i32, do_drain: bool) -> Option<(String, i32)> {
        if self.is_empty() || amount <= 0 {
            return None;
        }
        let drained = amount.min(self.amount);
        let fluid = self.fluid.clone();
        if do_drain {
            self.amount -= drained;
            if self.amount <= 0 {
                self.fluid.clear();
                self.amount = 0;
            }
        }
        Some((fluid, drained))
    }
}

// ---- Attachments

static WEARABLE_KEY: OnceLock<Mutex<Option<AttachmentKey<Compound>>>> = OnceLock::new();
static PROPERTY_KEY: OnceLock<Mutex<Option<AttachmentKey<Compound>>>> = OnceLock::new();

fn compound_encode(v: &Compound, _context: &CodecContext) -> Result<Option<Compound>, AttachmentError> {
    Ok(Some(v.clone()))
}
fn compound_decode(v: &Compound, _context: &CodecContext) -> Result<Compound, AttachmentError> {
    Ok(v.clone())
}
pub(crate) const COMPOUND_CODEC: AttachmentCodec<Compound> =
    AttachmentCodec::new(compound_encode, compound_decode);

pub(crate) const COMPOUND_SYNC_CODEC: AttachmentSyncCodec<Compound> =
    AttachmentSyncCodec::new(|value, context, _initial| compound_encode(value, context), compound_decode);

/// Declares the core attachments, from `Hooks::register`.
pub(crate) fn register(r: &mut dyn Registrar) {
    let wearable = AttachmentDescriptor::new(ATT_WEARABLE, Compound::new)
        .serialize(COMPOUND_CODEC)
        .sync(COMPOUND_SYNC_CODEC)
        .copy_on_death();
    match r.register_attachment_type(wearable) {
        Ok(k) => *WEARABLE_KEY.get_or_init(|| Mutex::new(None)).lock().unwrap_or_else(|e| e.into_inner()) = Some(k),
        Err(e) => eprintln!("[adventurebackpack] {ATT_WEARABLE} refused: {e}"),
    }
    let property = AttachmentDescriptor::new(ATT_PROPERTY, Compound::new).serialize(COMPOUND_CODEC).copy_on_death();
    match r.register_attachment_type(property) {
        Ok(k) => *PROPERTY_KEY.get_or_init(|| Mutex::new(None)).lock().unwrap_or_else(|e| e.into_inner()) = Some(k),
        Err(e) => eprintln!("[adventurebackpack] {ATT_PROPERTY} refused: {e}"),
    }
}

/// The `adventurebackpack:wearable` key (None before `register` or if refused).
pub(crate) fn wearable_key() -> Option<AttachmentKey<Compound>> {
    WEARABLE_KEY.get()?.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
/// The `adventurebackpack:property` key.
pub(crate) fn property_key() -> Option<AttachmentKey<Compound>> {
    PROPERTY_KEY.get()?.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
