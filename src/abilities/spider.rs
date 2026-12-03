//! The Spider backpack's `entity/EntityFriendlySpider` (`adventurebackpack:rideable_spider`) and its
//! `client/render/RenderRideableSpider`, with `PlayerEventHandler.interactWithCreatures` (spider part) and
//! PlayerActionPacket SPIDER_JUMP.
//!
//! 26.3 has no spider template for a mod's living type, so the type (`data/.../entity_type/rideable_spider.json`)
//! copies the zombie's class for its body, health, melee and saving, and this module makes it Java's spider:
//! - its goals (EntityFriendlySpider's constructor + `findPlayerToAttack`/`attackEntity`): the zombie's own are
//!   taken out when it joins, and swim, wander (0.7), watch players (6), look idle, leap and melee go in, with a
//!   target goal that hunts the nearest player within 16 blocks in the dark (brightness < 0.5) while unridden;
//! - riding (`interact`, `moveEntityWithHeading`, `canBeSteered`): a player wearing the Spider pack mounts it with a
//!   right click (a vanilla spider or cave spider turns into one first); the rider steers it with the movement
//!   keys (forward, strafe at half speed, back at a quarter), it faces the rider's way, steps a full block, jumps
//!   on the jump key (`setJumping`, 10 ticks apart) and climbs walls (`isOnLadder` = beside a climbable block);
//! - no fall damage under 5 blocks while ridden (`onFall`), spider sounds and loot, never drowning into a drowned;
//! - the client draws it with the vanilla spider model, its texture and eyes (RenderRideableSpider), legs walking.

use crate::core::*;
use mod_api::*;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Per ridden spider: the rider's input and facing, kept by the spider's server tick for the Host-less travel hook.
#[derive(Clone, Copy, Debug, Default)]
struct Ride {
    yaw: f32,
    forward: f32,
    strafe: f32,
    jump: bool,
    on_ground: bool,
    climbing: bool,
    ridden: bool,
    jump_ticks: i32,
}

static RIDES: OnceLock<Mutex<HashMap<u32, Ride>>> = OnceLock::new();
/// Each player's last `PlayerInput` flags (`player_input`).
static INPUTS: OnceLock<Mutex<HashMap<u128, i32>>> = OnceLock::new();

fn rides<R>(f: impl FnOnce(&mut HashMap<u32, Ride>) -> R) -> R {
    f(&mut RIDES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner()))
}

/// Whether a player rides this friendly spider (the fall hook and the goals read it).
pub(crate) fn is_ridden(entity: u32) -> bool {
    rides(|m| m.get(&entity).is_some_and(|r| r.ridden))
}

// PlayerInput's flag bits (ServerboundPlayerInputPacket).
const IN_FORWARD: i32 = 1;
const IN_BACKWARD: i32 = 2;
const IN_LEFT: i32 = 4;
const IN_RIGHT: i32 = 8;
const IN_JUMP: i32 = 16;

/// `player_input`: the movement keys the server knows a player holds.
pub(crate) fn on_player_input(player: u128, flags: i32) {
    INPUTS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner()).insert(player, flags);
}

pub(crate) fn forget_player(player: u128) {
    if let Some(m) = INPUTS.get() {
        m.lock().unwrap_or_else(|e| e.into_inner()).remove(&player);
    }
}

struct SpiderGoals;
#[mod_api::sunrise_part]
impl EntityPart for SpiderGoals {
    fn register_goals(&self, _host: &mut dyn ServerHost, event: &mut RegisterGoalsEvent<'_, '_>) {
        // `EntityAIControlledByPlayer` (2): while ridden, nothing else moves, turns or jumps it.
        event.goals.add_goal(1, RiderControl);
        // `findPlayerToAttack`: the old AI's target, in the dark, while unridden.
        event.goals.add_target_goal(2, DarkTarget);
    }
}

pub(crate) fn register(r: &mut dyn Registrar) {
    r.entity_part(ENTITY_FRIENDLY_SPIDER, SpiderGoals);
}

struct RiderControl;
impl Goal for RiderControl {
    fn flags(&self) -> GoalFlags {
        GoalFlags::MOVE.union(GoalFlags::LOOK).union(GoalFlags::JUMP)
    }
    fn name(&self) -> &'static str {
        "SpiderRiderControl"
    }
    fn can_use(&mut self, cx: &mut GoalContext<'_>) -> bool {
        is_ridden(cx.mob().entity().id())
    }
    fn start(&mut self, cx: &mut GoalContext<'_>) {
        cx.stop_navigation();
    }
}

struct DarkTarget;
impl Goal for DarkTarget {
    fn flags(&self) -> GoalFlags {
        GoalFlags::TARGET
    }
    fn name(&self) -> &'static str {
        "SpiderDarkTarget"
    }
    fn can_use(&mut self, cx: &mut GoalContext<'_>) -> bool {
        let e = cx.mob().entity();
        if is_ridden(e.id()) || cx.random().next_int_bound(10) != 0 {
            return false;
        }
        let host = cx.host();
        let (Some(level), Some(pos)) = (e.level(host), e.position(host)) else { return false };
        let at = [pos[0].floor() as i32, (pos[1] + 0.5).floor() as i32, pos[2].floor() as i32];
        // `getBrightness(1.0F) < 0.5F`: a light level under 12 (1.7.10's brightness table).
        let block = level.brightness(host, LightLayer::Block, at).unwrap_or(0);
        let sky = level.brightness(host, LightLayer::Sky, at).unwrap_or(0) - level.get_sky_darken(host).unwrap_or(0);
        if block.max(sky) >= 12 {
            return false;
        }
        // `getClosestVulnerablePlayerToEntity(this, 16)`.
        let mut best: Option<(f64, LivingRef)> = None;
        let _ = level.visit_online_players(host, &mut |p| {
            let pe = p.entity();
            if let Some(q) = pe.position(host)
                && p.is_creative(host) != Some(true)
                && p.is_spectator(host) != Some(true)
            {
                let d = (q[0] - pos[0]).powi(2) + (q[1] - pos[1]).powi(2) + (q[2] - pos[2]).powi(2);
                if d < 256.0 && best.is_none_or(|b| d < b.0) {
                    best = Some((d, LivingRef::new(pe)));
                }
            }
            std::ops::ControlFlow::Continue(())
        });
        match best {
            Some((_, t)) => cx.set_target(Some(t)),
            None => false,
        }
    }
    fn can_continue(&mut self, _cx: &mut GoalContext<'_>) -> bool {
        false
    }
}

/// `entity_join_level` for a friendly spider: the zombie class's own goals out, the spider's in.
pub(crate) fn on_join(host: &mut dyn ServerHost, entity: EntityRef) {
    let Some(mob) = host.mob(entity) else { return };
    // The zombie's (ZombieAttackGoal, MoveThroughVillageGoal, its stroll and look) and its target goals.
    let keep = ["float", "random_look_around", "hurt_by_target", "SpiderRiderControl", "SpiderDarkTarget"];
    if let Some(goals) = mob.goals(&*host) {
        for g in goals {
            if !keep.contains(&g.id) {
                let _ = mob.remove_goal(host, g.id);
            }
        }
    }
    if let Some(goals) = mob.target_goals(&*host) {
        for g in goals {
            if !keep.contains(&g.id) {
                let _ = mob.remove_target_goal(host, g.id);
            }
        }
    }
    let goals = [
        (0, GoalSpec::Float),
        (3, GoalSpec::LeapAtTarget { yd: 0.4 }),
        (4, GoalSpec::MeleeAttack { speed: 1.0, follow_unseen: true }),
        (6, GoalSpec::Stroll { speed: 0.7, interval: 120, water_avoiding: None, swim: false, flying: false }),
        (7, GoalSpec::LookAtPlayer { range: 6.0, probability: 0.02, only_horizontal: false, mobs: false, only: None }),
        (8, GoalSpec::RandomLookAround),
    ];
    for (p, g) in goals {
        let _ = mob.add_goal(host, p, &g);
    }
    let _ = mob.set_can_pick_up_loot(host, false);
}

/// `interactWithCreatures` (spider) and `EntityFriendlySpider.interact`: a Spider pack wearer tames a spider into a
/// friendly one and rides it, or mounts a friendly one. True when it handled the click.
pub(crate) fn on_interact(host: &mut dyn ServerHost, player: PlayerRef, target: EntityRef, kind: &str) -> bool {
    let Some(uuid) = player.entity().uuid(host) else { return false };
    if !super::is_wearing(host, uuid, "spider") {
        return false;
    }
    let mount = match kind {
        "minecraft:spider" | "minecraft:cave_spider" => {
            let (Some(level), Some(pos)) = (target.level(&*host), target.position(&*host)) else { return false };
            let rot = target.rotation(&*host).unwrap_or([0.0, 0.0]);
            let mut nbt = Compound::new();
            set(&mut nbt, "IsBaby", Tag::Byte(0));
            set(&mut nbt, "CanPickUpLoot", Tag::Byte(0));
            let Ok(Some(pet)) = level.summon(host, ENTITY_FRIENDLY_SPIDER, pos, nbt) else { return false };
            let _ = pet.set_rotation(host, rot[0], rot[1]);
            if let Some(m) = host.mob(pet) {
                let _ = m.set_baby(host, false);
            }
            if let Some(l) = host.living(pet) {
                for slot in [EquipmentSlot::MainHand, EquipmentSlot::OffHand, EquipmentSlot::Head, EquipmentSlot::Chest, EquipmentSlot::Legs, EquipmentSlot::Feet] {
                    let _ = l.set_equipment(host, slot, None);
                }
            }
            let _ = target.discard(host);
            pet
        }
        ENTITY_FRIENDLY_SPIDER => target,
        _ => return false,
    };
    player.entity().start_riding(host, mount, true).is_ok()
}

/// The friendly spider's server tick (`onUpdate` / `onLivingUpdate`): who rides it and how they steer, its climbing
/// flag, and the jump; it also keeps the zombie class from turning it into a drowned under water.
pub(crate) fn tick(host: &mut dyn ServerHost, entity_id: u32) {
    let Some(e) = host.entity(entity_id) else {
        rides(|m| m.remove(&entity_id));
        return;
    };
    let mut ride = rides(|m| m.get(&entity_id).copied()).unwrap_or_default();
    ride.on_ground = e.on_ground(&*host).unwrap_or(false);
    ride.climbing = e.horizontal_collision(&*host).unwrap_or(false);
    let rider = e.controlling_passenger(&*host).and_then(|l| l.player(&*host)).or_else(|| {
        let mut first = None;
        let _ = e.visit_passengers(&*host, &mut |p| {
            first = Some(p);
            std::ops::ControlFlow::Break(())
        });
        first.and_then(|p| host.living(p)).and_then(|l| l.player(&*host))
    });
    ride.ridden = rider.is_some();
    if let Some(p) = rider {
        let pe = p.entity();
        let rot = pe.rotation(&*host).unwrap_or([0.0, 0.0]);
        let uuid = pe.uuid(host).unwrap_or(0);
        let flags = INPUTS.get().and_then(|m| m.lock().unwrap_or_else(|e| e.into_inner()).get(&uuid).copied()).unwrap_or(0);
        let axis = |pos: i32, neg: i32| f32::from(i8::from(flags & pos != 0) - i8::from(flags & neg != 0));
        ride.yaw = rot[0];
        ride.forward = axis(IN_FORWARD, IN_BACKWARD);
        ride.strafe = axis(IN_LEFT, IN_RIGHT);
        // `moveEntityWithHeading`: the spider faces the rider's way, its pitch half the rider's.
        let _ = e.set_rotation(host, rot[0], rot[1] * 0.5);
        let _ = e.set_head_yaw(host, rot[0]);
        let _ = e.set_body_yaw(host, rot[0]);
        if let Some(m) = host.mob(e) {
            let _ = m.stop(host);
            let _ = m.set_target(host, None);
        }
        // `normalLivingUpdateWithNoAI`'s jump: on the ground, 10 ticks apart.
        if ride.jump_ticks > 0 {
            ride.jump_ticks -= 1;
        }
        let jump = flags & IN_JUMP != 0;
        if jump && ride.on_ground && ride.jump_ticks == 0 {
            if let Some(v) = e.delta_movement(&*host) {
                let _ = e.set_delta_movement(host, [v[0], 0.42, v[2]]);
            }
            ride.jump_ticks = 10;
        }
        ride.jump = jump;
    } else {
        ride.jump_ticks = 0;
    }
    // Zombie.convertsInWater: reset the time under water so it stays a spider.
    if e.is_under_water(&*host).unwrap_or(false) {
        let mut t = Compound::new();
        set(&mut t, "InWaterTime", Tag::Int(-1));
        let _ = e.merge_nbt(host, t);
    }
    rides(|m| m.insert(entity_id, ride));
}

/// `living_travel` for a friendly spider (Host-less): the rider's steering (`moveEntityWithHeading` with
/// `moveFlying` at the spider's 0.15 speed, a fifth of it in the air), and climbing walls (`isOnLadder`).
pub(crate) fn travel(entity: u32, input: &mut [f64; 3], velocity: &mut [f64; 3]) {
    let Some(r) = rides(|m| m.get(&entity).copied()) else { return };
    if r.ridden {
        let strafe = f64::from(r.strafe) * 0.5;
        let mut forward = f64::from(r.forward);
        if forward <= 0.0 {
            forward *= 0.25;
        }
        let speed = if r.on_ground { 0.15 } else { 0.15 * 0.2 };
        let mut len = (strafe * strafe + forward * forward).sqrt();
        if len >= 0.01 {
            len = len.max(1.0);
            let (s, f) = (strafe / len * speed, forward / len * speed);
            let yaw = f64::from(r.yaw).to_radians();
            let (sin, cos) = (yaw.sin(), yaw.cos());
            velocity[0] += s * cos - f * sin;
            velocity[2] += f * cos + s * sin;
        }
        *input = [0.0; 3];
    }
    if r.climbing {
        // `isOnLadder` → EntityLivingBase.moveEntityWithHeading: climb at 0.2 a tick.
        velocity[1] = velocity[1].max(0.2);
    }
}

/// The entity left: drop its state.
pub(crate) fn on_leave(entity: u32) {
    rides(|m| m.remove(&entity));
}

// ---- Client: RenderRideableSpider

static MODEL: Mutex<Option<ModelPart>> = Mutex::new(None);

/// Bakes the vanilla spider model once (and again after a resource reload empties it).
pub(crate) fn client_tick(host: &mut dyn ClientHost) {
    let mut m = MODEL.lock().unwrap_or_else(|e| e.into_inner());
    if m.is_none() {
        *m = host.bake_layer("minecraft:spider#main");
    }
}

pub(crate) struct RideableSpiderRenderer;

impl EntityRenderer for RideableSpiderRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let mut guard = MODEL.lock().unwrap_or_else(|e| e.into_inner());
        let Some(model) = guard.as_mut() else { return Err("spider model not baked yet".into()) };
        let Some(living) = entity.living.as_ref() else { return Ok(()) };
        pose_spider(model, living.y_rot, living.x_rot, living.walk_animation_pos, living.walk_animation_speed);
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            // `getDeathMaxRotation`: 180 degrees over, as the spider rolls when it dies.
            let f = (((living.death_time - 1.0) / 20.0 * 1.6).sqrt()).min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 180.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.translate([0.0, -1.501, 0.0]);
        let tint = if living.has_red_overlay { 0xFF9999 } else { 0xFFFFFF };
        model.visible = true;
        draw.model_part(model, "minecraft:entity/spider/spider", tint);
        // `shouldRenderPass`: the eyes on top.
        draw.model_part(model, "minecraft:entity/spider_eyes", 0xFFFFFF);
        Ok(())
    }
}

/// Vanilla `SpiderModel.setupAnim`.
fn pose_spider(root: &mut ModelPart, head_yaw: f32, head_pitch: f32, pos: f32, speed: f32) {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
    if let Some(h) = root.get_child_mut("head") {
        h.y_rot = head_yaw.to_radians();
        h.x_rot = head_pitch.to_radians();
    }
    let f = pos * 0.6662;
    let g = speed;
    let h = -((f * 2.0).cos() * 0.4) * g;
    let i = -((f * 2.0 + PI).cos() * 0.4) * g;
    let j = -((f * 2.0 + FRAC_PI_2).cos() * 0.4) * g;
    let k = -((f * 2.0 + PI * 1.5).cos() * 0.4) * g;
    let l = (f.sin() * 0.4).abs() * g;
    let m = ((f + PI).sin() * 0.4).abs() * g;
    let n = ((f + FRAC_PI_2).sin() * 0.4).abs() * g;
    let o = ((f + PI * 1.5).sin() * 0.4).abs() * g;
    let legs: [(&str, f32, f32); 8] = [
        ("right_hind_leg", FRAC_PI_4 + h, -FRAC_PI_4 + l),
        ("left_hind_leg", -FRAC_PI_4 - h, FRAC_PI_4 - l),
        ("right_middle_hind_leg", 0.392_699_1 + i, -0.581_194_64 + m),
        ("left_middle_hind_leg", -0.392_699_1 - i, 0.581_194_64 - m),
        ("right_middle_front_leg", -0.392_699_1 + j, -0.581_194_64 + n),
        ("left_middle_front_leg", 0.392_699_1 - j, 0.581_194_64 - n),
        ("right_front_leg", -FRAC_PI_4 + k, -FRAC_PI_4 + o),
        ("left_front_leg", FRAC_PI_4 - k, FRAC_PI_4 - o),
    ];
    for (name, y, z) in legs {
        if let Some(p) = root.get_child_mut(name) {
            p.y_rot = y;
            p.z_rot = z;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steering_follows_yaw() {
        let id = 991_234;
        rides(|m| m.insert(id, Ride { ridden: true, on_ground: true, forward: 1.0, yaw: 0.0, ..Ride::default() }));
        let (mut input, mut v) = ([0.0, 0.0, 1.0], [0.0; 3]);
        travel(id, &mut input, &mut v);
        // Yaw 0 faces south (+z), at 0.15 a tick.
        assert!((v[2] - 0.15).abs() < 1e-9 && v[0].abs() < 1e-9);
        assert_eq!(input, [0.0; 3]);
        rides(|m| m.insert(id, Ride { ridden: true, on_ground: true, forward: -1.0, yaw: 90.0, ..Ride::default() }));
        let mut v = [0.0; 3];
        travel(id, &mut input, &mut v);
        // Backwards at a quarter: yaw 90 faces west (-x), so back is +x.
        assert!((v[0] - 0.0375).abs() < 1e-9);
        on_leave(id);
        assert!(!is_ridden(id));
    }
}
