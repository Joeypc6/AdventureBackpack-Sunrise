//! `FluidContainerRegistry` as the copter's and jetpack's bucket slots use it, and
//! `InventoryActions.transferContainerTank` (the bucket-in / bucket-out pair over one tank).
//!
//! Containers are the game's buckets (`ItemKey::bucket_fluid` / `FluidKey::bucket`, so a mod fluid's generated
//! bucket works too) and the milk bucket for `adventurebackpack:milk` (26.3's milk bucket holds no fluid). Bottles
//! are not containers here (see GAPS.md).

use crate::core::{self, Tank};
use mod_api::*;
use std::collections::HashMap;
use std::sync::OnceLock;

pub(crate) const BUCKET: &str = "minecraft:bucket";
const MILK_BUCKET: &str = "minecraft:milk_bucket";

fn item_ids(host: &dyn Host) -> &'static HashMap<String, ItemKey> {
    static IDS: OnceLock<HashMap<String, ItemKey>> = OnceLock::new();
    IDS.get_or_init(|| host.item_keys().into_iter().filter_map(|k| Some((k.id(host)?.to_owned(), k))).collect())
}

pub(crate) fn item_key(host: &dyn Host, id: &str) -> Option<ItemKey> {
    item_ids(host).get(id).copied()
}

pub(crate) fn id_of(host: &dyn Host, item: ItemKey) -> String {
    item.id(host).unwrap_or_default().to_owned()
}

pub(crate) fn stack_of(host: &dyn Host, id: &str, count: u32) -> Option<ItemStack> {
    ItemStack::new(item_key(host, id)?, count)
}

/// `FluidContainerRegistry.getFluidForFilledItem`: the fluid a filled container holds and how much.
pub(crate) fn filled_fluid(host: &dyn Host, stack: &ItemStack) -> Option<(String, i32)> {
    let id = id_of(host, stack.item());
    if id == MILK_BUCKET {
        return Some((core::FLUID_MILK.to_owned(), core::BUCKET));
    }
    let fluid = stack.item().bucket_fluid(&host.block_states())?;
    let name = fluid.id(host)?.to_owned();
    (name != "minecraft:empty").then_some((name, core::BUCKET))
}

/// `FluidContainerRegistry.isEmptyContainer`.
pub(crate) fn is_empty_container(host: &dyn Host, stack: &ItemStack) -> bool {
    id_of(host, stack.item()) == BUCKET
}

/// `FluidContainerRegistry.isContainer`.
pub(crate) fn is_container(host: &dyn Host, stack: &ItemStack) -> bool {
    is_empty_container(host, stack) || filled_fluid(host, stack).is_some()
}

/// The filled bucket for `fluid` (`FluidContainerRegistry.fillFluidContainer`), None where it has none.
pub(crate) fn filled_container(host: &dyn Host, fluid: &str) -> Option<ItemStack> {
    if fluid == core::FLUID_MILK {
        return stack_of(host, MILK_BUCKET, 1);
    }
    let key = host.fluid_key(fluid)?;
    let bucket = key.bucket(&host.block_states())?;
    ItemStack::new(bucket, 1)
}

/// The hose (`ItemHose`) in the bucket-out slot empties the tank.
fn is_hose(host: &dyn Host, stack: &ItemStack) -> bool {
    id_of(host, stack.item()) == core::HOSE
}

fn max_stack(host: &dyn Host, stack: &ItemStack) -> u32 {
    host.max_stack_size(stack.item()).unwrap_or(64)
}

fn take_one(slot: &mut Option<ItemStack>) {
    *slot = slot.take().and_then(|s| s.shrink(1));
}

fn put_out(host: &dyn Host, out: &mut Option<ItemStack>, result: Option<ItemStack>) -> bool {
    match (out.as_mut(), result) {
        (None, r) => {
            *out = r;
            true
        }
        (Some(_), None) => true,
        (Some(o), Some(r)) => {
            if o.same_item(&r) && o.same_components(&r) && max_stack(host, o) > 1 && o.count() < max_stack(host, o) {
                o.grow(1).is_ok()
            } else {
                false
            }
        }
    }
}

/// `InventoryActions.transferContainerTank`: one move between the bucket slots and `tank`; true when it moved.
pub(crate) fn transfer(host: &dyn Host, tank: &mut Tank, slot_in: &mut Option<ItemStack>, slot_out: &mut Option<ItemStack>) -> bool {
    if slot_out.as_ref().is_some_and(|s| is_hose(host, s)) && tank.amount > 0 {
        tank.drain(tank.amount, true);
        return true;
    }
    let Some(stack_in) = slot_in.clone() else { return false };
    if let Some((fluid, amount)) = filled_fluid(host, &stack_in) {
        // CONTAINER -> TANK
        if tank.clone().fill(&fluid, amount, false) > 0 && amount + tank.amount.max(0) <= tank.capacity {
            let empty = stack_of(host, BUCKET, 1);
            let fits = match slot_out.as_ref() {
                None => true,
                Some(o) => match &empty {
                    None => true,
                    Some(e) => o.same_item(e) && max_stack(host, o) > 1 && o.count() < max_stack(host, o),
                },
            };
            if fits {
                tank.fill(&fluid, amount, true);
                take_one(slot_in);
                return put_out(host, slot_out, empty);
            }
        }
        return false;
    }
    // TANK -> CONTAINER
    if !tank.is_empty() && is_empty_container(host, &stack_in) {
        let Some(filled) = filled_container(host, &tank.fluid) else { return false };
        let amount = core::BUCKET;
        if tank.clone().drain(amount, false).map(|(_, n)| n) != Some(amount) {
            return false;
        }
        let fits = match slot_out.as_ref() {
            None => true,
            Some(o) => o.same_item(&filled) && max_stack(host, o) > 1 && o.count() < max_stack(host, o),
        };
        if fits {
            tank.drain(amount, true);
            take_one(slot_in);
            return put_out(host, slot_out, Some(filled));
        }
    }
    false
}

/// `updateTankSlots`: transfer while anything moves (bounded, as a stack holds at most 64).
pub(crate) fn update_tank_slots(host: &dyn Host, tank: &mut Tank, slot_in: &mut Option<ItemStack>, slot_out: &mut Option<ItemStack>) -> bool {
    let mut changed = false;
    for _ in 0..64 {
        if !transfer(host, tank, slot_in, slot_out) {
            break;
        }
        changed = true;
    }
    changed
}
