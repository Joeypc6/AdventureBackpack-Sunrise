//! `ConfigHandler.copterFuels` + `GeneralReference.parseLiquidFuelsConfig`/`isValidFuel`/`getFuelRate`: the fluids
//! the copter pack burns and how fast. Java keys the list by Forge fluid name (`lava`, `oil`); a 26.3 fluid id
//! (`minecraft:lava`, `somemod:oil`) matches by its path, so a mod's `oil` is a fuel as Java's was.

/// `ConfigHandler.defaultFuels`, as parsed: rates clamped to `MIN_RATE..=MAX_RATE`.
const DEFAULT_FUELS: &[(&str, f32)] = &[
    ("biodiesel", 1.0),
    ("biofuel", 1.0),
    ("bioethanol", 1.5),
    ("creosote", 7.0),
    ("fuel", 0.8),
    ("highoctanegasoline", 0.16),
    ("lava", 5.0),
    ("liquid_light_oil", 3.0),
    ("liquid_medium_oil", 3.0),
    ("liquid_heavy_oil", 3.0),
    ("liquid_light_fuel", 1.0),
    ("liquid_heavy_fuel", 1.3),
    ("nitrofuel", 0.4),
    ("oil", 3.0),
    ("rocket_fuel", 0.8),
];

/// `GeneralReference.MAX_RATE` / `MIN_RATE`.
pub(crate) const MAX_RATE: f32 = 20.0;
pub(crate) const MIN_RATE: f32 = 0.05;

/// Java's fluid name for a 26.3 fluid id: its path.
pub(crate) fn java_name(fluid: &str) -> &str {
    fluid.rsplit_once(':').map_or(fluid, |(_, path)| path)
}

/// `GeneralReference.getFuelRate`: the rate of a fuel, None for a fluid that isn't one.
pub(crate) fn rate(fluid: &str) -> Option<f32> {
    let name = java_name(fluid);
    DEFAULT_FUELS.iter().find(|(n, _)| *n == name).map(|(_, r)| r.clamp(MIN_RATE, MAX_RATE))
}

/// `GeneralReference.isValidFuel`.
pub(crate) fn is_valid(fluid: &str) -> bool {
    rate(fluid).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lava_is_fuel_by_path() {
        assert_eq!(rate("minecraft:lava"), Some(5.0));
        assert_eq!(rate("othermod:oil"), Some(3.0));
        assert!(!is_valid("minecraft:water"));
        assert_eq!(rate("highoctanegasoline"), Some(0.16));
    }
}
