//! What clients draw (worker B): the worn backpack, copter pack and coal jetpack on players (ModelBackpackArmor,
//! ModelCopterPack, ModelCoalJetpack, RendererWearableEquipped, RendererStack), the placed backpack
//! (ModelBackpackBlock + RendererAdventureBackpackBlock), the item models' skin and hose-mode selection
//! (RendererItemAdventureBackpack, ItemHose.getIcon) and the holiday skin (ModDates, Resources.getBackpackTexture).
//!
//! Performance (PORT-PLAN's budget): parts are baked once; the worn layer compares a few borrowed tags of the
//! synced worn stack per frame and decodes (stacks, fluids) only when they change, on the next client tick; the
//! placed backpack is drawn once and kept (`draw.keep`) until its block entity changes.

pub(crate) mod block;
pub(crate) mod items;
pub(crate) mod models;
pub(crate) mod visuals;
pub(crate) mod worn;

use crate::types::{self, BackpackType};
use mod_api::prelude::*;
use mod_api::*;
use std::sync::OnceLock;

/// `tag[key]` without allocating a key (as sunrise-core's own `with_key`).
pub(crate) fn cget<'a>(c: &'a Compound, key: &str) -> Option<&'a Tag> {
    thread_local! {
        static KEY: std::cell::RefCell<JavaString> = Default::default();
    }
    KEY.with_borrow_mut(|k| {
        k.0.clear();
        k.0.extend(key.encode_utf16());
        c.get(k)
    })
}

pub(crate) fn cget_compound<'a>(c: &'a Compound, key: &str) -> Option<&'a Compound> {
    match cget(c, key) {
        Some(Tag::Compound(v)) => Some(v),
        _ => None,
    }
}

pub(crate) fn tag_int(t: Option<&Tag>) -> i32 {
    match t {
        Some(Tag::Byte(v)) => i32::from(*v),
        Some(Tag::Short(v)) => i32::from(*v),
        Some(Tag::Int(v)) => *v,
        Some(Tag::Long(v)) => *v as i32,
        _ => 0,
    }
}

/// Whether a JavaString tag spells `s`, without allocating.
#[allow(dead_code)]
pub(crate) fn tag_is_str(t: Option<&Tag>, s: &str) -> bool {
    match t {
        Some(Tag::String(j)) => j.0.iter().copied().eq(s.encode_utf16()),
        _ => false,
    }
}

/// ModDates' holiday skins (textures/backpack/<name>.png; Java lists them by their texture names).
pub(crate) const HOLIDAYS: [&str; 8] = ["new_year", "shuttle", "valentines", "patrick", "fools", "usa", "bolivar", "christmas"];

/// A skin: an index into `types::TYPES`, then the holidays after them.
pub(crate) type Skin = u16;

/// `ModDates.setHoliday` for a month (1..=12) and day: None is "Standard".
pub(crate) fn holiday_on(month: u32, day: u32) -> Option<&'static str> {
    let mut r = None;
    match month {
        1 => {
            if day == 1 {
                r = Some("new_year");
            }
            if day == 28 {
                r = Some("shuttle"); // Challenger
            }
        }
        2 => {
            if day == 1 {
                r = Some("shuttle"); // Columbia
            }
            if day == 14 {
                r = Some("valentines");
            }
        }
        3 if day == 17 => r = Some("patrick"),
        4 if day == 1 => r = Some("fools"),
        7 => {
            if day == 4 {
                r = Some("usa");
            }
            if day == 24 {
                r = Some("bolivar");
            }
        }
        12 => {
            if (22..=26).contains(&day) {
                r = Some("christmas");
            }
            if day == 31 {
                r = Some("new_year");
            }
        }
        _ => {}
    }
    r
}

/// The civil date (month, day) of a count of days since 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn month_day(days: i64) -> (u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (m, d)
}

/// `ModDates.getHoliday`, decided once at start as Java's `ModDates.init` does (UTC date).
fn holiday_skin() -> Option<Skin> {
    static H: OnceLock<Option<Skin>> = OnceLock::new();
    *H.get_or_init(|| {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let (m, d) = month_day(secs.div_euclid(86_400));
        let name = holiday_on(m, d)?;
        HOLIDAYS.iter().position(|h| *h == name).map(|i| (types::TYPES.len() + i) as Skin)
    })
}

/// `Resources.getBackpackTexture(type)`'s skin: the type's own, or for STANDARD the holiday's.
pub(crate) fn skin_of_meta(meta: u8) -> Skin {
    let t: &BackpackType = types::by_meta(meta);
    if t.id == types::STANDARD.id {
        if let Some(h) = holiday_skin() {
            return h;
        }
    }
    types::TYPES.iter().position(|x| x.id == t.id).unwrap_or(0) as Skin
}

/// A skin's id (`brown_mushroom`, `christmas`).
pub(crate) fn skin_id(skin: Skin) -> &'static str {
    let i = skin as usize;
    if i < types::TYPES.len() {
        types::TYPES[i].id
    } else {
        HOLIDAYS.get(i - types::TYPES.len()).copied().unwrap_or("standard")
    }
}

pub(crate) fn skin_by_id(id: &str) -> Option<Skin> {
    if let Some(i) = types::TYPES.iter().position(|t| t.id == id) {
        return Some(i as Skin);
    }
    HOLIDAYS.iter().position(|h| *h == id).map(|i| (types::TYPES.len() + i) as Skin)
}

/// The skin's entity texture (`adventurebackpack:entity/backpack/<id>`), made once for every skin.
pub(crate) fn skin_sprite(skin: Skin) -> &'static str {
    static S: OnceLock<Vec<String>> = OnceLock::new();
    let all = S.get_or_init(|| {
        (0..(types::TYPES.len() + HOLIDAYS.len())).map(|i| format!("adventurebackpack:entity/backpack/{}", skin_id(i as Skin))).collect()
    });
    all.get(skin as usize).map(String::as_str).unwrap_or("adventurebackpack:entity/backpack/standard")
}

/// The skin's backpack type (holidays are STANDARD).
pub(crate) fn skin_type(skin: Skin) -> &'static BackpackType {
    types::TYPES.get(skin as usize).unwrap_or(types::STANDARD)
}

pub(crate) const COPTER_TEXTURE: &str = "adventurebackpack:entity/copter_pack";
pub(crate) const JETPACK_TEXTURE: &str = "adventurebackpack:entity/coal_jetpack";

/// `FluidBoxOptions.uv_shrink_ratio` as the SDK's example passes it.
pub(crate) const FLUID_UV_SHRINK: f32 = 4.0 / 1024.0;

/// `RenderUtils.renderFluidCuboid(fluid, cuboid, density, _)`: a still fluid filling the box from `y_full` (its
/// "min y" in Java, the bottom in the model's y-down frame) towards `y_empty` by `fill`; bounds are normalised as
/// `fluid_box` wants them.
pub(crate) fn fluid_cuboid(
    draw: &mut dyn BlockEntityDrawContext,
    stack: &FluidStack,
    fill: f32,
    x: [f32; 2],
    y_full: f32,
    y_empty: f32,
    z: [f32; 2],
) {
    if fill <= 0.0 {
        return;
    }
    let y_top = y_full + (y_empty - y_full) * fill.min(1.0);
    let (y0, y1) = if y_top < y_full { (y_top, y_full) } else { (y_full, y_top) };
    draw.fluid_box(stack, [x[0].min(x[1]), y0, z[0].min(z[1]), x[0].max(x[1]), y1, z[0].max(z[1])], FluidBoxOptions::new(true, FLUID_UV_SHRINK));
}

/// A tank as the renderers keep it: its fluid (resolved) and how full it is.
#[derive(Clone)]
pub(crate) struct ShownTank {
    pub stack: FluidStack,
    pub fill: f32,
}

/// `Tank::read` of `c[key]`, resolved to a drawable stack (None when empty or the fluid is unknown here).
pub(crate) fn shown_tank(host: &dyn Host, c: &Compound, key: &str, capacity: i32) -> Option<ShownTank> {
    let t = crate::core::Tank::read(cget_compound(c, key)?, capacity);
    if t.is_empty() {
        return None;
    }
    let fluid = host.fluid_key(&t.fluid)?;
    Some(ShownTank { stack: FluidStack::new(fluid, t.amount as u32), fill: t.amount as f32 / capacity.max(1) as f32 })
}

/// Turns the draw by a model part's pose, as `ModelPart.translateAndRotate` does (texels, then z-y-x radians,
/// then scale).
pub(crate) fn apply_pose(draw: &mut dyn BlockEntityDrawContext, p: &[f32; 9]) {
    let [x, y, z, xr, yr, zr, sx, sy, sz] = *p;
    if x != 0.0 || y != 0.0 || z != 0.0 {
        draw.translate([x / 16.0, y / 16.0, z / 16.0]);
    }
    if zr != 0.0 {
        draw.rotate_about([0.0, 0.0, 1.0], zr.to_degrees(), [0.0; 3]);
    }
    if yr != 0.0 {
        draw.rotate_about([0.0, 1.0, 0.0], yr.to_degrees(), [0.0; 3]);
    }
    if xr != 0.0 {
        draw.rotate_about([1.0, 0.0, 0.0], xr.to_degrees(), [0.0; 3]);
    }
    if sx != 1.0 || sy != 1.0 || sz != 1.0 {
        draw.scale([sx, sy, sz]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn holidays() {
        assert_eq!(holiday_on(12, 24), Some("christmas"));
        assert_eq!(holiday_on(12, 31), Some("new_year"));
        assert_eq!(holiday_on(2, 1), Some("shuttle"));
        assert_eq!(holiday_on(5, 5), None);
        // 2026-11-28 is day 20_785 since the epoch.
        assert_eq!(month_day(20_785), (11, 28));
        assert_eq!(month_day(0), (1, 1));
    }
    #[test]
    fn skins_round_trip() {
        for i in 0..(types::TYPES.len() + HOLIDAYS.len()) {
            assert_eq!(skin_by_id(skin_id(i as Skin)), Some(i as Skin));
        }
        assert_eq!(skin_sprite(0), "adventurebackpack:entity/backpack/standard");
    }
}
