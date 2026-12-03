//! The worn copter's or jetpack's `wearable_data`, read from and written back to the `adventurebackpack:wearable`
//! attachment, with a per-player cache so a tick neither decodes the stack nor syncs it when nothing a player can see
//! changed.
//!
//! Java ran `onEquippedUpdate` on both sides and synced the worn stack only on login, equip and dimension change.
//! Here the server is authoritative: each tick works on the cached exact state, and the attachment (saved, synced
//! to the player and their trackers) is written only when a gauge would show the change (status, flags, the HUD
//! tank's pixel, the temperature, the fuel item) or every [`SLOW_SYNC`] ticks otherwise. A change made elsewhere
//! (the menu, another module) is seen as a different `wearable_data` than the one last written, and reloads.

use crate::core;
use crate::wearing::{self, WearableKind};
use mod_api::*;
use std::collections::HashMap;
use std::sync::Mutex;

/// The longest the attachment trails the exact state, in ticks.
pub(crate) const SLOW_SYNC: u32 = 20;

/// One player's cached worn data.
pub(crate) struct Cached {
    pub kind: WearableKind,
    /// The `wearable_data` as the attachment holds it (what this cache last read or wrote).
    pub written: Compound,
    /// The exact state, which may be ahead of `written`.
    pub data: Compound,
    /// Ticks since `data` drifted from `written`.
    pub dirty_ticks: u32,
    /// `ItemCopterPack.fuelSpent`'s fraction (Java keeps it on the item, shared; here per player).
    pub fuel_carry: f32,
    /// The last effect state sent to trackers (copter status / jetpack use), and ticks since.
    pub fx_sent: Option<u8>,
    pub fx_age: u32,
}

static CACHE: Mutex<Option<HashMap<u128, Cached>>> = Mutex::new(None);

pub(crate) fn with_cache<R>(f: impl FnOnce(&mut HashMap<u128, Cached>) -> R) -> R {
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(HashMap::new))
}

/// The worn stack's saved compound and its kind, for a copter or jetpack only.
pub(crate) fn worn_flight(host: &mut dyn ServerHost, player: u128) -> Option<(WearableKind, Compound)> {
    let nbt = wearing::worn_nbt(host, player);
    let kind = wearing::kind_of_id(&wearing::worn_id_of(&nbt))?;
    (kind != WearableKind::Backpack).then_some((kind, nbt))
}

/// Writes `data` as the worn stack's `wearable_data` (attachment set: saved and synced).
pub(crate) fn write_worn_data(host: &mut dyn ServerHost, player: u128, data: &Compound) -> bool {
    let Some(key) = core::wearable_key() else { return false };
    let mut nbt = wearing::worn_nbt(host, player);
    if nbt.is_empty() {
        return false;
    }
    let mut components = core::get_compound(&nbt, "components");
    core::set(&mut components, core::COMP_WEARABLE, Tag::Compound(data.clone()));
    core::set(&mut nbt, "components", Tag::Compound(components));
    key.set(host, Holder::Player(player), nbt).is_ok()
}

/// The cached exact data for `player`'s worn flight item, loading it when the attachment changed under the cache.
/// Runs `f` on it (with the host, which must not reach this cache); the caller then calls [`commit`].
pub(crate) fn with_worn<R>(
    host: &mut dyn ServerHost,
    player: u128,
    f: impl FnOnce(&mut dyn ServerHost, &mut Cached) -> R,
) -> Option<R> {
    let (kind, nbt) = worn_flight(host, player)?;
    let current = wearing::wearable_data_of(&nbt);
    Some(with_cache(|cache| {
        let entry = cache.entry(player).or_insert_with(|| Cached {
            kind,
            written: current.clone(),
            data: current.clone(),
            dirty_ticks: 0,
            fuel_carry: 0.0,
            fx_sent: None,
            fx_age: 0,
        });
        if entry.kind != kind || entry.written != current {
            entry.kind = kind;
            entry.written = current.clone();
            entry.data = current;
            entry.dirty_ticks = 0;
        }
        f(host, entry)
    }))
}

/// Writes the cached data to the attachment when `urgent` or when it has trailed for [`SLOW_SYNC`] ticks.
pub(crate) fn commit(host: &mut dyn ServerHost, player: u128, urgent: bool) {
    let pending = with_cache(|cache| {
        let entry = cache.get_mut(&player)?;
        if entry.data == entry.written {
            entry.dirty_ticks = 0;
            return None;
        }
        entry.dirty_ticks += 1;
        (urgent || entry.dirty_ticks >= SLOW_SYNC).then(|| entry.data.clone())
    });
    if let Some(data) = pending
        && write_worn_data(host, player, &data)
    {
        with_cache(|cache| {
            if let Some(entry) = cache.get_mut(&player) {
                entry.written = data;
                entry.dirty_ticks = 0;
            }
        });
    }
}

/// Writes whatever the cache holds now (unequip, logout, menu open) and forgets the player.
pub(crate) fn flush(host: &mut dyn ServerHost, player: u128) {
    commit(host, player, true);
}

pub(crate) fn forget(player: u128) {
    with_cache(|cache| {
        cache.remove(&player);
    });
}

/// Edits the worn data in place, now (toggles, the menu): through the cache when there is one, then written.
pub(crate) fn edit_now(host: &mut dyn ServerHost, player: u128, f: impl FnOnce(&mut Compound)) -> bool {
    if with_worn(host, player, |_, c| f(&mut c.data)).is_none() {
        return false;
    }
    commit(host, player, true);
    true
}

/// The `wearable_data` of a held stack (the hand the menu was opened from).
pub(crate) fn held(host: &mut dyn ServerHost, player: u128) -> Option<(usize, ItemStack)> {
    let p = host.player(player)?;
    let slot = p.selected_slot(&*host)?;
    let stack = p.with_inventory(&*host, |view| view.get(slot as u32).and_then(|s| s.project())).flatten()?;
    Some((slot, stack))
}

/// Writes `data` into the held stack's `wearable_data`.
pub(crate) fn write_held(host: &mut dyn ServerHost, player: u128, slot: usize, mut stack: ItemStack, data: Compound) -> bool {
    if stack.set(&core::WearableData, data).is_err() {
        return false;
    }
    let Some(p) = host.player(player) else { return false };
    p.set_inventory_slot(host, slot as u32, Some(stack)).is_ok()
}
