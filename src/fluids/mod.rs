//! Fluids (worker C): `init/ModFluids` (milk, melon juice and mushroom stew as tank-only 26.3 fluids, with their
//! looks in `data/adventurebackpack/sunrise/fluid/`), the container table Java registered with
//! `FluidContainerRegistry` (and the vanilla buckets it already knew), `fluids/FluidEffectRegistry` with
//! `fluids/effects/*` and `init/ConditionalFluidEffect` (what drinking a fluid with the hose does), and the hose and
//! melon juice bottle items (`hose.rs`).
//!
//! Shared API for the other modules (the backpack's bucket slots, the copter's fuel slot):
//! - [`fill_container`] / [`drain_container`]: Java's `FluidContainerRegistry.fillFluidContainer` /
//!   `getFluidForFilledItem` + `drainFluidContainer`, by item id.
//! - [`has_fluid_effect`], [`execute_fluid_effects`]: `FluidEffectRegistry.hasFluidEffect` /
//!   `executeFluidEffectsForFluid`.

pub(crate) mod hose;

use crate::core::*;
use mod_api::*;

/// Java's `FluidContainerRegistry` rows this mod uses: (filled item, fluid, amount, empty item). The vanilla rows
/// (water and lava buckets) are Forge's own; milk, melon juice and mushroom stew are `ModFluids.init`'s.
#[allow(dead_code)] // the table for slots that fill containers by item id (the backpack has its own)
pub(crate) const CONTAINERS: &[(&str, &str, i32, &str)] = &[
    ("minecraft:water_bucket", "minecraft:water", BUCKET, "minecraft:bucket"),
    ("minecraft:lava_bucket", "minecraft:lava", BUCKET, "minecraft:bucket"),
    ("minecraft:milk_bucket", FLUID_MILK, BUCKET, "minecraft:bucket"),
    (MELON_JUICE_BOTTLE, FLUID_MELON_JUICE, BUCKET, "minecraft:glass_bottle"),
    ("minecraft:mushroom_stew", FLUID_MUSHROOM_STEW, BUCKET, "minecraft:bowl"),
];

/// `FluidContainerRegistry.fillFluidContainer`: the filled item an empty `container` becomes with `fluid`, and how
/// much it takes.
#[allow(dead_code)] // the table for slots that fill containers by item id (the backpack has its own)
pub(crate) fn fill_container(container: &str, fluid: &str) -> Option<(&'static str, i32)> {
    CONTAINERS.iter().find(|r| r.3 == container && r.1 == fluid).map(|r| (r.0, r.2))
}

/// `FluidContainerRegistry.getFluidForFilledItem` + `drainFluidContainer`: what a filled `container` holds and the
/// item left when it is emptied.
#[allow(dead_code)] // the table for slots that fill containers by item id (the backpack has its own)
pub(crate) fn drain_container(container: &str) -> Option<(&'static str, i32, &'static str)> {
    CONTAINERS.iter().find(|r| r.0 == container).map(|r| (r.1, r.2, r.3))
}

/// `FluidUtils.isContainerForFluid`: the item is the empty or filled container of a row of `fluid`.
#[allow(dead_code)] // the table for slots that fill containers by item id (the backpack has its own)
pub(crate) fn is_container_for_fluid(container: &str, fluid: &str) -> bool {
    CONTAINERS.iter().any(|r| r.1 == fluid && (r.0 == container || r.3 == container))
}

/// `FluidUtils.isEmptyContainerForFluid`.
#[allow(dead_code)] // the table for slots that fill containers by item id (the backpack has its own)
pub(crate) fn is_empty_container_for_fluid(container: &str, fluid: &str) -> bool {
    CONTAINERS.iter().any(|r| r.1 == fluid && r.3 == container)
}

/// `ModFluids.init`: the three fluids (tank-only, as Java's had no block), and the hose and bottle items' parts.
pub(crate) fn register(r: &mut dyn Registrar) {
    for path in ["milk", "melon_juice", "mushroom_stew"] {
        let _ = r.declare_fluid(path);
    }
    hose::register(r);
}

// ---- FluidEffectRegistry and fluids/effects/*

/// One `FluidEffect`: which fluids it is for, and its `timeInSeconds`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FluidEffect {
    /// `LavaEffect` (15 s).
    Lava,
    /// `MilkEffect` (7 s).
    Milk,
    /// `MelonJuiceEffect` (30 s).
    MelonJuice,
    /// `MushroomStewEffect` (5 s).
    MushroomStew,
    /// `OilEffect` (20 s): `ConditionalFluidEffect`, for any mod's `oil` fluid (Java: BuildCraft's).
    Oil,
    /// `FuelEffect` (20 s), for any mod's `fuel` fluid.
    Fuel,
}

impl FluidEffect {
    pub(crate) fn time_in_seconds(self) -> i32 {
        match self {
            Self::Lava => 15,
            Self::Milk => 7,
            Self::MelonJuice => 30,
            Self::MushroomStew => 5,
            Self::Oil | Self::Fuel => 20,
        }
    }
    pub(crate) fn time_in_ticks(self) -> i32 {
        self.time_in_seconds() * 20
    }
}

/// `FluidEffectRegistry.getEffectsForFluid`: the effects of a fluid (26.3 id). Java keyed them by Forge fluid name:
/// `lava`, `milk`, `melonJuice`, `mushroomstew` and BuildCraft's `oil` and `fuel`.
pub(crate) fn effect_for(fluid: &str) -> Option<FluidEffect> {
    match fluid {
        "minecraft:lava" => Some(FluidEffect::Lava),
        FLUID_MILK => Some(FluidEffect::Milk),
        FLUID_MELON_JUICE => Some(FluidEffect::MelonJuice),
        FLUID_MUSHROOM_STEW => Some(FluidEffect::MushroomStew),
        _ => match fluid.rsplit(':').next() {
            Some("oil") => Some(FluidEffect::Oil),
            Some("fuel") => Some(FluidEffect::Fuel),
            _ => None,
        },
    }
}

/// `FluidEffectRegistry.hasFluidEffect`.
pub(crate) fn has_fluid_effect(fluid: &str) -> bool {
    effect_for(fluid).is_some()
}

/// `FluidEffectRegistry.executeFluidEffectsForFluid`: runs the fluid's effects on the drinker; false when it has none.
pub(crate) fn execute_fluid_effects(host: &mut dyn ServerHost, fluid: &str, drinker: EntityRef) -> bool {
    let Some(effect) = effect_for(fluid) else { return false };
    let living = LivingRef::new(drinker);
    let Some(e) = crate::abilities::effect_keys() else { return true };
    let add = |host: &mut dyn ServerHost, key: EffectKey, duration: i32, amplifier: i32| {
        // `new PotionEffect(id, duration, amplifier)`: not ambient, particles shown.
        let _ = living.add_effect(host, &ActiveEffect::new(key, duration, amplifier, false, true, true));
    };
    let secs = effect.time_in_seconds();
    let ticks = effect.time_in_ticks();
    match effect {
        // LavaEffect: on fire for timeInSeconds, Speed III, Jump Boost I and Mining Fatigue IV for 6x as long.
        FluidEffect::Lava => {
            let _ = drinker.set_remaining_fire_ticks(host, secs * 20);
            add(host, e.speed, secs * 20 * 6, 2);
            add(host, e.jump_boost, secs * 20 * 6, 0);
            add(host, e.mining_fatigue, secs * 20 * 6, 3);
        }
        // MilkEffect: `curePotionEffects(new ItemStack(Items.milk_bucket))`, every effect milk cures.
        FluidEffect::Milk => {
            let _ = living.remove_all_effects(host);
        }
        // MelonJuiceEffect: Haste I for timeInTicks, Regeneration I for timeInSeconds seconds.
        FluidEffect::MelonJuice => {
            add(host, e.haste, ticks, 0);
            add(host, e.regeneration, secs * 20, 0);
        }
        // MushroomStewEffect: `getFoodStats().addStats(6, 0.6F)`.
        FluidEffect::MushroomStew => {
            if let Some(p) = living.player(&*host) {
                let _ = p.feed(host, 6, 0.6);
            }
        }
        // OilEffect: Nausea III for timeInTicks, Poison II for half.
        FluidEffect::Oil => {
            add(host, e.nausea, ticks, 2);
            add(host, e.poison, ticks / 2, 1);
        }
        // FuelEffect: Nausea III and Slowness II for timeInTicks, Poison I for 8 s.
        FluidEffect::Fuel => {
            add(host, e.nausea, ticks, 2);
            add(host, e.slowness, ticks, 1);
            add(host, e.poison, 8 * 20, 0);
        }
    }
    true
}

/// `ServerActions.setFluidEffect`: drinks a bucket from `tank` if it holds one of a fluid with an effect (the caller
/// drains it when this says true).
pub(crate) fn set_fluid_effect(host: &mut dyn ServerHost, drinker: EntityRef, tank: &Tank) -> bool {
    if tank.is_empty() || tank.amount < BUCKET || !has_fluid_effect(&tank.fluid) {
        return false;
    }
    execute_fluid_effects(host, &tank.fluid, drinker)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn containers_match_java_registry() {
        assert_eq!(fill_container("minecraft:bucket", FLUID_MILK), Some(("minecraft:milk_bucket", BUCKET)));
        assert_eq!(fill_container("minecraft:glass_bottle", FLUID_MELON_JUICE), Some((MELON_JUICE_BOTTLE, BUCKET)));
        assert_eq!(fill_container("minecraft:bowl", FLUID_MUSHROOM_STEW), Some(("minecraft:mushroom_stew", BUCKET)));
        assert_eq!(fill_container("minecraft:bowl", FLUID_MILK), None);
        assert_eq!(drain_container("minecraft:mushroom_stew"), Some((FLUID_MUSHROOM_STEW, BUCKET, "minecraft:bowl")));
        assert!(is_empty_container_for_fluid("minecraft:bucket", "minecraft:water"));
        assert!(is_container_for_fluid("minecraft:lava_bucket", "minecraft:lava"));
    }

    #[test]
    fn effects_registry() {
        assert_eq!(effect_for("minecraft:lava"), Some(FluidEffect::Lava));
        assert_eq!(effect_for("minecraft:water"), None);
        assert_eq!(effect_for("othermod:oil"), Some(FluidEffect::Oil));
        assert_eq!(FluidEffect::MelonJuice.time_in_ticks(), 600);
        assert_eq!(FluidEffect::MushroomStew.time_in_seconds(), 5);
    }
}
