//! `Wearing` and `BackpackProperty.wearable`: what a player wears on their back (a backpack, a copter pack or a coal
//! jetpack), kept in the `adventurebackpack:wearable` player attachment as the stack's saved compound.
//! Shared API: the backpack, abilities, flight and render modules call these; the backpack module owns the rest of the
//! equip/unequip behaviour (packets, `onEquipped`/`onUnequipped` calls, death placement).

use crate::core::*;
use mod_api::*;

/// What kind of wearable a stack is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WearableKind {
    Backpack,
    Copter,
    Jetpack,
}

pub(crate) fn kind_of_id(item_id: &str) -> Option<WearableKind> {
    match item_id {
        BACKPACK => Some(WearableKind::Backpack),
        COPTER_PACK => Some(WearableKind::Copter),
        COAL_JETPACK => Some(WearableKind::Jetpack),
        _ => None,
    }
}

/// The worn stack's saved compound (`ItemStack::to_nbt`), empty when nothing is worn. Works on both sides: on the
/// client it is the synced copy (the player and those tracking them).
pub(crate) fn worn_nbt(host: &mut dyn ServerHost, player: u128) -> Compound {
    let Some(k) = wearable_key() else { return Compound::new() };
    k.get_existing(host, Holder::Player(player), |v| v.cloned()).ok().flatten().unwrap_or_default()
}

/// The worn stack (`BackpackProperty.getWearable`), None when nothing is worn.
pub(crate) fn worn(host: &mut dyn ServerHost, player: u128) -> Option<ItemStack> {
    let nbt = worn_nbt(host, player);
    if nbt.is_empty() {
        return None;
    }
    ItemStack::from_nbt(&*host, &nbt)
}

/// `BackpackProperty.setWearable` (+ sync, which the attachment does): None takes it off. Doesn't run the
/// equip/unequip callbacks; the backpack module's `equip`/`unequip` do.
pub(crate) fn set_worn(host: &mut dyn ServerHost, player: u128, stack: Option<&ItemStack>) -> bool {
    let Some(k) = wearable_key() else { return false };
    let nbt = match stack {
        Some(s) if s.count() > 0 => match s.to_nbt(&*host) {
            Some(n) => n,
            None => return false,
        },
        _ => Compound::new(),
    };
    k.set(host, Holder::Player(player), nbt).is_ok()
}

/// The worn item's id, without decoding the stack.
pub(crate) fn worn_id_of(nbt: &Compound) -> String {
    get_string(nbt, "id")
}

/// The `wearable_data` compound inside a saved stack compound (`components."adventurebackpack:wearable_data"`).
pub(crate) fn wearable_data_of(nbt: &Compound) -> Compound {
    get_compound(&get_compound(nbt, "components"), COMP_WEARABLE)
}

pub(crate) fn worn_kind(host: &mut dyn ServerHost, player: u128) -> Option<WearableKind> {
    kind_of_id(&worn_id_of(&worn_nbt(host, player)))
}
