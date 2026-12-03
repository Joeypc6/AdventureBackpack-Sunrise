//! `InventoryBackpack` / `TileAdventureBackpack`'s data: the backpack's `wearableData` compound decoded into slots,
//! tanks and flags (`loadFromNBT`), and written back (`saveToNBT`). The same compound is the item's
//! `adventurebackpack:wearable_data` component, the worn stack's component and the placed backpack's
//! `wearableData` block entity field, so a backpack moves between the three by copying it.

use crate::core::*;
use mod_api::*;

/// Java's `extendedProperties` key.
pub(crate) const TAG_EXTENDED: &str = "extendedProperties";
/// The placed backpack's block entity field holding the wearable compound (Java `TAG_WEARABLE_COMPOUND`).
pub(crate) const TAG_WEARABLE_COMPOUND: &str = "wearableData";

/// One backpack's contents and settings (Java `InventoryBackpack`).
#[derive(Clone, Debug)]
pub(crate) struct Pack {
    /// The compound it was read from: keys this port doesn't know (another module's) survive a save.
    pub base: Compound,
    /// `TAG_TYPE`, the skin's meta byte.
    pub kind: u8,
    /// The 54 slots: 0..48 the main inventory, 48/49 the tools, 50..54 the bucket in/out slots.
    pub slots: Vec<Option<ItemStack>>,
    pub left: Tank,
    pub right: Tank,
    pub extended: Compound,
    pub disable_cycling: bool,
    pub disable_nvision: bool,
    pub last_time: i32,
}

impl Pack {
    /// `InventoryBackpack.loadFromNBT` on a `wearableData` compound.
    pub fn load(host: &dyn Host, data: &Compound) -> Self {
        let mut slots = vec![None; INVENTORY_SIZE];
        read_slots(host, data, &mut slots);
        Self {
            base: data.clone(),
            kind: get_byte(data, TAG_TYPE) as u8,
            slots,
            left: Tank::read(&get_compound(data, TAG_LEFT_TANK), BASIC_TANK_CAPACITY),
            right: Tank::read(&get_compound(data, TAG_RIGHT_TANK), BASIC_TANK_CAPACITY),
            extended: get_compound(data, TAG_EXTENDED),
            disable_cycling: get_bool(data, TAG_DISABLE_CYCLING),
            disable_nvision: get_bool(data, TAG_DISABLE_NVISION),
            last_time: get_int(data, TAG_LAST_TIME),
        }
    }

    /// Everything but the stacks (their slots read empty): for a write-back that takes the stacks from a menu.
    pub fn load_settings(data: &Compound) -> Self {
        Self {
            base: data.clone(),
            kind: get_byte(data, TAG_TYPE) as u8,
            slots: vec![None; INVENTORY_SIZE],
            left: Tank::read(&get_compound(data, TAG_LEFT_TANK), BASIC_TANK_CAPACITY),
            right: Tank::read(&get_compound(data, TAG_RIGHT_TANK), BASIC_TANK_CAPACITY),
            extended: get_compound(data, TAG_EXTENDED),
            disable_cycling: get_bool(data, TAG_DISABLE_CYCLING),
            disable_nvision: get_bool(data, TAG_DISABLE_NVISION),
            last_time: get_int(data, TAG_LAST_TIME),
        }
    }

    /// `InventoryBackpack.saveToNBT`: the compound with every field written (the base's other keys kept).
    pub fn save(&self, host: &dyn Host) -> Compound {
        let mut c = self.base.clone();
        set(&mut c, TAG_TYPE, Tag::Byte(self.kind as i8));
        set(&mut c, TAG_INVENTORY, write_slots(host, &self.slots));
        set(&mut c, TAG_RIGHT_TANK, Tag::Compound(self.right.write()));
        set(&mut c, TAG_LEFT_TANK, Tag::Compound(self.left.write()));
        set(&mut c, TAG_EXTENDED, Tag::Compound(self.extended.clone()));
        set_bool(&mut c, TAG_DISABLE_CYCLING, self.disable_cycling);
        set_bool(&mut c, TAG_DISABLE_NVISION, self.disable_nvision);
        set(&mut c, TAG_LAST_TIME, Tag::Int(self.last_time));
        c
    }
}

/// `setInventoryFromTagList`: each entry's `Slot` byte names its slot; the rest is the 26.3 stack compound.
pub(crate) fn read_slots(host: &dyn Host, data: &Compound, slots: &mut [Option<ItemStack>]) {
    let Some(Tag::List(items)) = data.get(&key(TAG_INVENTORY)) else { return };
    let slot_key = key(TAG_SLOT);
    for item in items {
        let Tag::Compound(entry) = item else { continue };
        let slot = get_byte(entry, TAG_SLOT);
        if slot < 0 || slot as usize >= slots.len() {
            continue;
        }
        let mut stack_nbt = entry.clone();
        stack_nbt.remove(&slot_key);
        slots[slot as usize] = ItemStack::from_nbt(host, &stack_nbt);
    }
}

/// `getInventoryTagList`: one compound per occupied slot, in slot order, each with its `Slot` byte.
pub(crate) fn write_slots(host: &dyn Host, slots: &[Option<ItemStack>]) -> Tag {
    let mut list = Vec::new();
    for (i, s) in slots.iter().enumerate() {
        let Some(s) = s else { continue };
        let Some(mut entry) = s.to_nbt(host) else { continue };
        set(&mut entry, TAG_SLOT, Tag::Byte(i as i8));
        list.push(Tag::Compound(entry));
    }
    Tag::List(list)
}

/// The slot numbers in a saved `inventory` list, without decoding the stacks (tooltips, the fullness bar).
pub(crate) fn saved_slot_numbers(data: &Compound) -> impl Iterator<Item = i32> + '_ {
    let list = match data.get(&key(TAG_INVENTORY)) {
        Some(Tag::List(items)) => items.as_slice(),
        _ => &[],
    };
    list.iter().filter_map(|t| match t {
        Tag::Compound(c) => Some(get_int(c, TAG_SLOT)),
        _ => None,
    })
}

/// `BackpackUtils.createBackpackStack(type)`: a backpack of `meta` with an empty inventory.
pub(crate) fn backpack_stack(host: &dyn Host, meta: u8) -> Option<ItemStack> {
    let mut data = Compound::new();
    set(&mut data, TAG_TYPE, Tag::Byte(meta as i8));
    set(&mut data, TAG_INVENTORY, Tag::List(Vec::new()));
    backpack_stack_with(host, data)
}

/// A backpack stack carrying `data` as its wearable data (`transferCompoundToStack`).
pub(crate) fn backpack_stack_with(host: &dyn Host, data: Compound) -> Option<ItemStack> {
    let mut stack = ItemStack::new(item_key(host, BACKPACK)?, 1)?;
    stack.set(&WearableData, data).ok()?;
    Some(stack)
}

/// The wearable data of a stack (`getOrCreateWearableCompound`, without creating it).
pub(crate) fn data_of(stack: &ItemStack) -> Compound {
    stack.get(&WearableData).unwrap_or_default()
}

/// `Host::item_key` from an id string.
pub(crate) fn item_key(host: &dyn Host, id: &str) -> Option<ItemKey> {
    host.item_key(&Identifier::parse(id).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_numbers_read_without_stacks() {
        let mut data = Compound::new();
        let mut a = Compound::new();
        set(&mut a, TAG_SLOT, Tag::Byte(3));
        let mut b = Compound::new();
        set(&mut b, TAG_SLOT, Tag::Byte(49));
        set(&mut data, TAG_INVENTORY, Tag::List(vec![Tag::Compound(a), Tag::Compound(b)]));
        let got: Vec<i32> = saved_slot_numbers(&data).collect();
        assert_eq!(got, vec![3, 49]);
    }
}
