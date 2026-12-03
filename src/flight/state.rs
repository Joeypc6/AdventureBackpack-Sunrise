//! `InventoryCopterPack` and `InventoryCoalJetpack`: the copter's and the jetpack's state as Java keeps it in the
//! stack's `wearableData` compound (same keys), read and written as a whole. Pure, so the boiler and fuel rules are
//! unit tested; `inventory` (the slot list) is carried through untouched except where the jetpack burns its fuel.

use crate::core::{self, Tank, copter, jetpack};
use mod_api::*;

/// `ItemCopterPack.OFF_MODE` / `NORMAL_MODE` / `HOVER_MODE`.
pub(crate) const OFF_MODE: i8 = 0;
pub(crate) const NORMAL_MODE: i8 = 1;
pub(crate) const HOVER_MODE: i8 = 2;

/// `InventoryCopterPack`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Copter {
    pub fuel: Tank,
    pub status: i8,
    pub tick_counter: i32,
}

impl Copter {
    /// `loadFromNBT` (and `detectAndConvertFromOldNBTFormat` has nothing to convert in 26.3 data).
    pub fn read(data: &Compound) -> Self {
        Self {
            fuel: Tank::read(&core::get_compound(data, copter::TAG_FUEL_TANK), copter::FUEL_CAPACITY),
            status: core::get_byte(data, copter::TAG_STATUS),
            tick_counter: core::get_int(data, "tickCounter"),
        }
    }

    /// `saveToNBT` over `data`, keeping its other keys (the inventory).
    pub fn write_into(&self, data: &mut Compound) {
        core::set(data, copter::TAG_FUEL_TANK, Tag::Compound(self.fuel.write()));
        core::set(data, copter::TAG_STATUS, Tag::Byte(self.status));
        core::set(data, "tickCounter", Tag::Int(self.tick_counter));
    }

    /// `canConsumeFuel`.
    pub fn can_consume_fuel(&self, quantity: i32) -> bool {
        self.fuel.clone().drain(quantity, false).is_some_and(|(_, n)| n > 0)
    }
}

/// `InventoryCoalJetpack` (the inventory list stays in the compound).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Jetpack {
    pub water: Tank,
    pub steam: Tank,
    pub in_use: bool,
    pub status: bool,
    pub boiling: bool,
    pub leaking: bool,
    pub temperature: i32,
    pub burn_ticks: i32,
    pub cool_ticks: i32,
    pub current_burn: i32,
}

/// `GeneralReference.getSteamFluid`: real steam where a mod has it, else water (Java's own fallback).
pub(crate) const STEAM_FALLBACK: &str = "minecraft:water";

impl Jetpack {
    /// `loadFromNBT`.
    pub fn read(data: &Compound) -> Self {
        Self {
            water: Tank::read(&core::get_compound(data, jetpack::TAG_WATER_TANK), jetpack::WATER_CAPACITY),
            steam: Tank::read(&core::get_compound(data, jetpack::TAG_STEAM_TANK), jetpack::STEAM_CAPACITY),
            in_use: core::get_bool(data, "inUse"),
            status: core::get_bool(data, "status"),
            boiling: core::get_bool(data, "boiling"),
            leaking: core::get_bool(data, "leaking"),
            temperature: core::get_int(data, "temperature"),
            burn_ticks: core::get_int(data, "burnTicks"),
            cool_ticks: core::get_int(data, "coolTicks"),
            current_burn: core::get_int(data, "currentBurn"),
        }
    }

    /// `saveToNBT` over `data`, keeping the inventory.
    pub fn write_into(&self, data: &mut Compound) {
        core::set(data, jetpack::TAG_WATER_TANK, Tag::Compound(self.water.write()));
        core::set(data, jetpack::TAG_STEAM_TANK, Tag::Compound(self.steam.write()));
        core::set_bool(data, "inUse", self.in_use);
        core::set_bool(data, "status", self.status);
        core::set_bool(data, "boiling", self.boiling);
        core::set_bool(data, "leaking", self.leaking);
        core::set(data, "temperature", Tag::Int(self.temperature));
        core::set(data, "burnTicks", Tag::Int(self.burn_ticks));
        core::set(data, "coolTicks", Tag::Int(self.cool_ticks));
        core::set(data, "currentBurn", Tag::Int(self.current_burn));
    }

    /// `getBurnTimeRemainingScaled` (Java sets a zero `currentItemBurnTime` to 200 as it reads it).
    pub fn burn_scaled(burn_ticks: i32, current_burn: i32, scale: i32) -> i32 {
        let current = if current_burn == 0 { 200 } else { current_burn };
        burn_ticks * scale / current
    }

    /// `getIncreasingFactor`.
    pub fn increasing_factor(&self) -> i32 {
        match self.temperature {
            t if t < 50 => 20,
            t if t < 100 => 15,
            t if t < 150 => 10,
            _ => 5,
        }
    }

    /// `getDecreasingFactor`.
    pub fn decreasing_factor(&self) -> i32 {
        match self.temperature {
            t if t > 150 => 40,
            t if t > 100 => 80,
            t if t > 50 => 120,
            _ => 5,
        }
    }

    /// `ItemCoalJetpack.runHeater`.
    pub fn run_heater(&mut self, biome_min: i32) {
        let mut temperature = self.temperature;
        let burn_ticks = self.burn_ticks - 1;
        let mut cool_ticks = self.cool_ticks - 1;
        if burn_ticks > 0 {
            if temperature < jetpack::MAX_TEMPERATURE && burn_ticks % self.increasing_factor() == 0 {
                temperature += 1;
                cool_ticks = if cool_ticks < 5000 { cool_ticks + 100 } else { cool_ticks };
            }
        } else {
            self.current_burn = 0;
            if cool_ticks % self.decreasing_factor() == 0 {
                temperature = if temperature - 1 >= biome_min { temperature - 1 } else { 0 };
            }
        }
        self.temperature = temperature;
        self.cool_ticks = cool_ticks;
        self.burn_ticks = burn_ticks.max(0);
    }

    /// `ItemCoalJetpack.runBoiler`: what changed so the caller plays Java's sounds (became boiling, began leaking).
    pub fn run_boiler(&mut self, steam_fluid: &str) -> BoilerChange {
        let temperature = self.temperature;
        let was_boiling = self.boiling;
        let was_leaking = self.leaking;
        let mut change = BoilerChange::default();
        let mut leaking = self.leaking;
        let boiling = temperature >= 100 && self.water.amount > 0;
        change.started_boiling = boiling && !was_boiling;
        if boiling && self.steam.amount < self.steam.capacity && !self.water.is_empty() {
            let steam = self.water.drain(temperature / 100, true).map_or(0, |(_, n)| n);
            // FluidTank.fill refuses another fluid: steam written as water by an old save is converted on load.
            self.steam.fill(steam_fluid, steam * 4, true);
        }
        if self.steam.amount < self.steam.capacity - 100 {
            leaking = false;
        } else if !leaking {
            leaking = true;
            change.started_leaking = !was_leaking;
        }
        change.stopped_boiling = was_boiling && !boiling;
        change.stopped_leaking = was_leaking && !leaking;
        self.boiling = boiling;
        self.leaking = leaking;
        change
    }

    /// `loadFromNBT`'s steam fix: steam saved as water reads as steam.
    pub fn convert_steam(&mut self, steam_fluid: &str) {
        if !self.steam.is_empty() && self.steam.fluid != steam_fluid && crate::flight::fuel::java_name(&self.steam.fluid) == "water" {
            self.steam.fluid = steam_fluid.to_owned();
        }
    }
}

/// What a boiler tick changed, for the sounds Java sends (`EntitySoundPacket.BOILING_BUBBLES`, `LEAKING_STEAM`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BoilerChange {
    pub started_boiling: bool,
    pub stopped_boiling: bool,
    pub started_leaking: bool,
    pub stopped_leaking: bool,
}

/// `ItemCopterPack.getFuelSpent`: the whole mB of `f` plus the carried fraction; the rest carries.
pub(crate) fn fuel_spent(carry: &mut f32, f: f32) -> i32 {
    let f = f + *carry;
    *carry = f % 1.0;
    (f - *carry) as i32
}

/// `ItemCopterPack.elevate`: the vertical speed with the jump key held.
pub(crate) fn copter_elevate(y: f64, vy: f64) -> f64 {
    if y < 100.0 {
        vy.max(0.18)
    } else if y < 250.0 {
        0.18 - (y - 100.0) / 1000.0
    } else {
        vy
    }
}

/// `ItemCoalJetpack.elevate`.
pub(crate) fn jetpack_elevate(y: f64, vy: f64) -> f64 {
    let cutoff = if y < 135.0 {
        0.32
    } else if y < 185.0 {
        0.32 - (y - 135.0) / 160.0
    } else {
        return vy;
    };
    if vy <= cutoff { vy + 0.1 } else { vy }
}

/// `Entity.moveFlying(strafe, forward, factor)` (1.7.10): the velocity added for the input at `yaw` degrees.
pub(crate) fn move_flying(strafe: f32, forward: f32, factor: f32, yaw: f32) -> [f64; 2] {
    let mut f3 = strafe * strafe + forward * forward;
    if f3 < 1.0e-4 {
        return [0.0, 0.0];
    }
    f3 = f3.sqrt();
    if f3 < 1.0 {
        f3 = 1.0;
    }
    f3 = factor / f3;
    let (s, f) = (strafe * f3, forward * f3);
    let rad = yaw * std::f32::consts::PI / 180.0;
    let (sin, cos) = (rad.sin(), rad.cos());
    [f64::from(s * cos - f * sin), f64::from(f * cos + s * sin)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jet() -> Jetpack {
        Jetpack::read(&Compound::new())
    }

    #[test]
    fn copter_round_trips_with_java_keys() {
        let mut c = Copter::read(&Compound::new());
        assert_eq!(c.status, OFF_MODE);
        c.fuel.fill("minecraft:lava", 3000, true);
        c.status = HOVER_MODE;
        c.tick_counter = 2;
        let mut data = Compound::new();
        c.write_into(&mut data);
        assert_eq!(core::get_byte(&data, "status"), HOVER_MODE);
        assert_eq!(Copter::read(&data), c);
    }

    #[test]
    fn fuel_spent_carries_fractions() {
        let mut carry = 0.0;
        assert_eq!(fuel_spent(&mut carry, 0.4), 0);
        assert_eq!(fuel_spent(&mut carry, 0.4), 0);
        assert_eq!(fuel_spent(&mut carry, 0.4), 1);
        assert!((carry - 0.2).abs() < 1e-5);
    }

    #[test]
    fn heater_warms_while_burning_and_cools_after() {
        let mut j = jet();
        j.temperature = 25;
        j.cool_ticks = 5000;
        j.burn_ticks = 41;
        j.run_heater(25);
        // 40 % 20 == 0: one degree up, cooling pushed back.
        assert_eq!(j.temperature, 26);
        assert_eq!(j.burn_ticks, 40);
        j.burn_ticks = 1;
        j.cool_ticks = 6;
        j.run_heater(25);
        // Burnt out, 5 % 5 == 0: down a degree, never under the biome's minimum.
        assert_eq!(j.temperature, 25);
        assert_eq!(j.current_burn, 0);
    }

    #[test]
    fn boiler_makes_four_steam_per_water() {
        let mut j = jet();
        j.temperature = 200;
        j.water.fill("minecraft:water", 1000, true);
        let c = j.run_boiler("minecraft:water");
        assert!(c.started_boiling);
        assert_eq!(j.water.amount, 998);
        assert_eq!(j.steam.amount, 8);
        j.steam.fill("minecraft:water", 16000, true);
        let c = j.run_boiler("minecraft:water");
        assert!(j.leaking && c.started_leaking);
    }

    #[test]
    fn elevations_follow_java() {
        assert_eq!(copter_elevate(64.0, -0.5), 0.18);
        assert!((copter_elevate(200.0, 0.0) - 0.08).abs() < 1e-9);
        assert_eq!(copter_elevate(260.0, -0.2), -0.2);
        assert!((jetpack_elevate(64.0, 0.0) - 0.1).abs() < 1e-9);
        assert_eq!(jetpack_elevate(64.0, 0.5), 0.5);
        assert_eq!(jetpack_elevate(190.0, 0.0), 0.0);
    }

    #[test]
    fn move_flying_pushes_forward_at_yaw_zero() {
        let [x, z] = move_flying(0.0, 1.0, 0.05, 0.0);
        assert!(x.abs() < 1e-6 && (z - 0.05).abs() < 1e-6);
    }
}
