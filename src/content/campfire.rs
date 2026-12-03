//! BlockCampFire + TileCampfire + RendererCampFire/ModelCampFire. The block: light 11, bounds 0.2..0.8 x 0..0.15
//! (data), a tile entity that holds nothing (TileCampfire's fields are never used) and draws ModelCampFire, smoke and
//! flames each display tick (`randomDisplayTick`), and a bed (`isBed`) whose spawn is the nearest free spot around it
//! (`getBedSpawnPosition`): what a forced campfire respawn (BackpackProperty campFire/forceCampFire, sleeping) uses.

use super::model;
use super::models;
use crate::core::*;
use mod_api::*;
use std::sync::OnceLock;

static PARTICLES: OnceLock<(ParticleKey, ParticleKey)> = OnceLock::new();
static MODEL: OnceLock<ModelPart> = OnceLock::new();

pub(crate) struct CampFire;

pub(crate) fn register(r: &mut dyn Registrar) {
    let _ = PARTICLES.set((r.particle_key("minecraft:large_smoke"), r.particle_key("minecraft:flame")));
    let ty = r.block_entity_type("camp_fire").blocks(&[BLOCK_CAMP_FIRE]).build();
    if let Err(e) = r.block_entity_part(&ty, CampFire) {
        eprintln!("[adventurebackpack] campfire block entity refused: {e:?}");
    }
}

#[mod_api::sunrise_part]
impl BlockPart for CampFire {
    /// BlockCampFire.randomDisplayTick: a large smoke puff on top, four flames in the middle.
    fn animate_tick(&self, host: &mut dyn ClientHost, event: &mut AnimateTickEvent<'_>) {
        let Some((smoke, flame)) = PARTICLES.get().copied() else { return };
        let (x, y, z) = (f64::from(event.pos.x), f64::from(event.pos.y), f64::from(event.pos.z));
        let rnd = &mut *event.random;
        let at = [x + f64::from(rnd.next_float()), (y + 1.0) - f64::from(rnd.next_float()) * 0.1, z + f64::from(rnd.next_float())];
        host.add_particle(&ParticleOptions::simple(smoke), at, [0.0; 3]);
        for _ in 0..4 {
            let rx = x + 0.5 - (rnd.next_gaussian() as f32 * 0.08) as f64;
            let ry = y + 1.0 - f64::from(((rnd.next_gaussian() as f32) * 0.1).cos());
            let rz = z + 0.5 - (rnd.next_gaussian() as f32 * 0.08) as f64;
            host.add_particle(&ParticleOptions::simple(flame), [rx, ry + 0.16, rz], [0.0; 3]);
        }
    }

    /// BlockCampFire.getBedSpawnPosition: from 5 below to 5 above, the nearest spot within 8 blocks a player fits.
    fn respawn_position(&self, host: &dyn Host, event: &mut RespawnPositionEvent<'_>) {
        let Some(level) = host.level(host.dimension()) else { return };
        let c = [event.pos.x, event.pos.y, event.pos.z];
        *event.position = nearest_free(host, level, c).map(|p| ([f64::from(p[0]) + 0.5, f64::from(p[1]), f64::from(p[2]) + 0.5], event.orientation, 0.0));
    }
}

/// CoordsUtils.getNearestEmptyChunkCoordinatesSpiral over y-5..=y+5, radius 8: a non-solid two-block space over a
/// solid floor, nearest the campfire first.
fn nearest_free(host: &dyn Host, level: LevelRef, c: [i32; 3]) -> Option<[i32; 3]> {
    let air = |p: [i32; 3]| level.has_collisions(host, [f64::from(p[0]) + 0.1, f64::from(p[1]), f64::from(p[2]) + 0.1, f64::from(p[0]) + 0.9, f64::from(p[1]) + 1.8, f64::from(p[2]) + 0.9]) == Some(false);
    let floor = |p: [i32; 3]| level.has_collisions(host, [f64::from(p[0]) + 0.2, f64::from(p[1]) - 0.5, f64::from(p[2]) + 0.2, f64::from(p[0]) + 0.8, f64::from(p[1]) - 0.01, f64::from(p[2]) + 0.8]) == Some(true);
    for y in c[1] - 5..=c[1] + 5 {
        for r in 0i32..=8 {
            for dx in -r..=r {
                for dz in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    let p = [c[0] + dx, y, c[2] + dz];
                    if (dx != 0 || dz != 0) && air(p) && floor(p) {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

#[mod_api::sunrise_part]
impl BlockEntityPart for CampFire {
    fn block_entity(&self, _level: LevelSide, _event: &mut BlockEntityEvent<'_>) -> Option<Compound> {
        Some(Compound::new())
    }

    /// RendererCampFire: at (0.5, 1.2, 0.5), turned 180 about z, ModelCampFire at 1/20 a texel. Kept: it never
    /// changes.
    fn block_entity_submit(&self, _host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let root = MODEL.get_or_init(|| model::bake(models::CAMPFIRE, 32, 32));
        let draw = &mut *event.draw;
        draw.push();
        draw.translate([0.5, 1.2, 0.5]);
        draw.rotate_about([0.0, 0.0, 1.0], 180.0, [0.0; 3]);
        draw.scale([16.0 / 20.0; 3]);
        draw.model_part(root, "adventurebackpack:entity/camp_fire", 0xFFFFFF);
        draw.pop();
        draw.keep();
    }
}

/// CoordsUtils.findBlock3D(world, x, y, z, blockCampFire, 8, 2): the nearest campfire within 8 blocks across and 2
/// up or down of the sleeping bag.
pub(crate) fn find_near(host: &dyn Host, level: LevelRef, at: [i32; 3]) -> Option<[i32; 3]> {
    let key = host.block_key(BLOCK_CAMP_FIRE)?;
    let mut best: Option<([i32; 3], i32)> = None;
    for dy in -2..=2 {
        for dx in -8..=8 {
            for dz in -8..=8 {
                let p = [at[0] + dx, at[1] + dy, at[2] + dz];
                if level.block(host, p) == Some(key) {
                    let d = dx * dx + dy * dy + dz * dz;
                    if best.is_none_or(|(_, b)| d < b) {
                        best = Some((p, d));
                    }
                }
            }
        }
    }
    best.map(|(p, _)| p)
}
