//! `InventoryActions.transferContainerTank`, `SlotFluid` and `FluidUtils`: fluid containers in the backpack's bucket
//! slots fill or drain its tanks. 1.7.10's `FluidContainerRegistry` becomes the 26.3 buckets (every fluid with a
//! bucket, through `ItemKey::bucket_fluid` / `FluidKey::bucket`) plus the containers Adventure Backpack registers
//! (`ModFluids`): the milk bucket (milk), the melon juice bottle (melon juice) and mushroom stew (mushroom stew).
//! Every container holds one bucket, 1000 mB, as Java's registrations do.

use crate::core::*;
use mod_api::*;

/// `ModFluids`' containers: (filled item, fluid, empty item).
const MOD_CONTAINERS: [(&str, &str, &str); 3] = [
    ("minecraft:milk_bucket", FLUID_MILK, "minecraft:bucket"),
    (MELON_JUICE_BOTTLE, FLUID_MELON_JUICE, "minecraft:glass_bottle"),
    ("minecraft:mushroom_stew", FLUID_MUSHROOM_STEW, "minecraft:bowl"),
];
const EMPTY_BUCKET: &str = "minecraft:bucket";

/// What a stack is to the fluid registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Container {
    /// `isFilledContainer`: holds `amount` of `fluid`, and leaves `empty` once drained.
    Filled { fluid: String, amount: i32, empty: Option<ItemKey> },
    /// `isEmptyContainer`.
    Empty,
    /// Not a fluid container.
    No,
}

fn item_id(host: &dyn Host, key: ItemKey) -> &str {
    key.id(host).unwrap_or("")
}

/// `FluidContainerRegistry.isContainer` & co. for one stack.
pub(crate) fn classify(host: &dyn Host, stack: &ItemStack) -> Container {
    let id = item_id(host, stack.item());
    if let Some((_, fluid, empty)) = MOD_CONTAINERS.iter().find(|(f, _, _)| *f == id) {
        return Container::Filled { fluid: (*fluid).to_owned(), amount: BUCKET, empty: super::data::item_key(host, empty) };
    }
    if id == EMPTY_BUCKET || MOD_CONTAINERS.iter().any(|(_, _, e)| *e == id) {
        return Container::Empty;
    }
    if let Some(fluid) = stack.item().bucket_fluid(&host.block_states()) {
        if let Some(name) = fluid.id(host) {
            return Container::Filled { fluid: name.to_owned(), amount: BUCKET, empty: super::data::item_key(host, EMPTY_BUCKET) };
        }
    }
    Container::No
}

/// `FluidContainerRegistry.fillFluidContainer`: the filled container `empty` becomes with `fluid`, if any.
pub(crate) fn filled_with(host: &dyn Host, empty: ItemKey, fluid: &str) -> Option<ItemKey> {
    let id = item_id(host, empty);
    if let Some((filled, _, _)) = MOD_CONTAINERS.iter().find(|(_, f, e)| *f == fluid && *e == id) {
        return super::data::item_key(host, filled);
    }
    if id == EMPTY_BUCKET {
        return host.fluid_key(fluid)?.bucket(&host.block_states());
    }
    None
}

/// `SlotFluid.isContainer`.
pub(crate) fn is_container(host: &dyn Host, stack: &ItemStack) -> bool {
    classify(host, stack) != Container::No
}

/// `SlotFluid.isItemValid`: a container, or the hose (which empties the tank from the out slot).
pub(crate) fn fluid_slot_takes(host: &dyn Host, stack: &ItemStack) -> bool {
    item_id(host, stack.item()) == HOSE || is_container(host, stack)
}

/// `SlotFluid.getSlotStackLimit`: a tank's worth of buckets.
pub(crate) const FLUID_SLOT_LIMIT: u32 = (BASIC_TANK_CAPACITY / BUCKET) as u32;

fn max_stack(host: &dyn Host, key: ItemKey) -> u32 {
    host.max_stack_size(key).unwrap_or(64)
}

/// Whether `out` (the out slot) can take one more `item`: Java's same-item-and-damage check, then
/// `stackSize + 1 <= maxStack` with `maxStack > 1`.
fn out_takes_one(host: &dyn Host, out: &ItemStack, item: ItemKey) -> bool {
    let Some(one) = ItemStack::new(item, 1) else { return false };
    let max = max_stack(host, item);
    out.is_stackable_with(&one) && max > 1 && out.count() < max
}

fn shrink_one(slot: &mut Option<ItemStack>) {
    if let Some(s) = slot.take() {
        *slot = s.shrink(1);
    }
}

fn grow_one(slot: &mut Option<ItemStack>) {
    if let Some(s) = slot.as_mut() {
        let _ = s.grow(1);
    }
}

/// `InventoryActions.transferContainerTank`: one move between the container in `slots[slot_in]` and `tank`, the
/// emptied or filled container going to `slots[slot_in + 1]`. True when something moved (call it again until it
/// says false, as `updateTankSlots` does).
pub(crate) fn transfer_container_tank(host: &dyn Host, slots: &mut [Option<ItemStack>], tank: &mut Tank, slot_in: usize) -> bool {
    let slot_out = slot_in + 1;
    // A hose in the out slot empties the tank.
    if let Some(out) = &slots[slot_out]
        && item_id(host, out.item()) == HOSE
        && tank.amount > 0
    {
        let all = tank.amount;
        tank.drain(all, true);
        return true;
    }
    let Some(stack_in) = slots[slot_in].clone() else { return false };
    match classify(host, &stack_in) {
        // CONTAINER ===> TANK
        Container::Filled { fluid, amount, empty } => {
            if tank.fill(&fluid, amount, false) <= 0 || amount + tank_amount(tank) > tank.capacity {
                return false;
            }
            match (&slots[slot_out], empty) {
                (None, _) | (_, None) => {
                    tank.fill(&fluid, amount, true);
                    shrink_one(&mut slots[slot_in]);
                    if let Some(e) = empty {
                        slots[slot_out] = ItemStack::new(e, 1);
                    }
                    true
                }
                (Some(out), Some(e)) => {
                    if out_takes_one(host, out, e) {
                        tank.fill(&fluid, amount, true);
                        shrink_one(&mut slots[slot_in]);
                        grow_one(&mut slots[slot_out]);
                        true
                    } else {
                        false
                    }
                }
            }
        }
        // TANK ===> CONTAINER
        Container::Empty => {
            if tank.is_empty() {
                return false;
            }
            let Some(filled) = filled_with(host, stack_in.item(), &tank.fluid) else { return false };
            let amount = BUCKET;
            if tank.drain(amount, false).map(|(_, a)| a) != Some(amount) {
                return false;
            }
            match &slots[slot_out] {
                None => {
                    tank.drain(amount, true);
                    shrink_one(&mut slots[slot_in]);
                    slots[slot_out] = ItemStack::new(filled, 1);
                    true
                }
                Some(out) => {
                    if out_takes_one(host, out, filled) {
                        tank.drain(amount, true);
                        shrink_one(&mut slots[slot_in]);
                        grow_one(&mut slots[slot_out]);
                        true
                    } else {
                        false
                    }
                }
            }
        }
        Container::No => false,
    }
}

fn tank_amount(t: &Tank) -> i32 {
    if t.is_empty() { 0 } else { t.amount }
}

/// `updateTankSlots`: both tanks against their bucket slots, until nothing moves. True when anything changed.
pub(crate) fn update_tank_slots(host: &dyn Host, slots: &mut [Option<ItemStack>], left: &mut Tank, right: &mut Tank) -> bool {
    let mut changed = false;
    // Bounded: each move takes an item out of the in slot (or empties the tank), so 64 + 1 moves at most.
    for _ in 0..100 {
        if !transfer_container_tank(host, slots, left, BUCKET_IN_LEFT) {
            break;
        }
        changed = true;
    }
    for _ in 0..100 {
        if !transfer_container_tank(host, slots, right, BUCKET_IN_RIGHT) {
            break;
        }
        changed = true;
    }
    changed
}

/// `SlotFluid.isEqualAndCanFit`.
pub(crate) fn equal_and_fits(c: &Container, tank: &Tank) -> bool {
    match c {
        Container::Filled { fluid, amount, .. } => {
            !tank.is_empty() && tank.fluid == *fluid && tank.amount + amount <= tank.capacity
        }
        _ => false,
    }
}

/// `InventoryActions.areContainersOfSameType`: whether `out` (the out slot) is where `container`'s result stacks.
pub(crate) fn same_type(host: &dyn Host, container: &ItemStack, out: Option<&ItemStack>) -> bool {
    let Some(out) = out else { return false };
    match (classify(host, container), classify(host, out)) {
        (Container::Filled { empty: Some(e), .. }, Container::Empty) => {
            max_stack(host, out.item()) > 1 && ItemStack::new(e, 1).is_some_and(|one| out.is_stackable_with(&one))
        }
        (Container::Empty, Container::Filled { empty: Some(e), .. }) => {
            max_stack(host, out.item()) > 1 && e == container.item()
        }
        _ => false,
    }
}
