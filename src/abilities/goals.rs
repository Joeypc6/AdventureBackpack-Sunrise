//! `entity/ai/EntityAIAvoidPlayerWithBackpack` (+ `AvoidEntitySelector`) on creepers (the Ocelot pack) and
//! `entity/ai/EntityAIHorseFollowOwner` on horses (the Horse pack), as 26.3 mob goals.
//!
//! Java adds the avoid task to creepers within 16 blocks of an Ocelot wearer (`itemOcelot`, every 20 ticks) and the
//! follow task to tame named horses (`makeHorsesFollowOwner`, on join, and on naming). Goals here are given at the
//! mob's construction (the only time 26.3 takes a mod goal); each starts only when Java's would have: the creeper's
//! when an Ocelot wearer is within 10 blocks, the horse's when it is tame, named, unleashed and its owner wears the
//! Horse pack. Both read the wearer registries the backpack tick keeps, so a creeper or horse far from any wearer
//! costs one atomic load a tick.

use super::{HORSE_WEARERS, OCELOT_WEARERS, Wearer};
use mod_api::*;

struct CreeperGoals;
#[mod_api::sunrise_part]
impl EntityPart for CreeperGoals {
    fn register_goals(&self, _host: &mut dyn ServerHost, event: &mut RegisterGoalsEvent<'_, '_>) {
        // `creeper.tasks.addTask(3, new EntityAIAvoidPlayerWithBackpack(creeper, EntityPlayer.class, 10, 1.0, 1.3, OCELOT))`.
        event.goals.add_goal(3, AvoidPlayerWithBackpack::new(10.0, 1.0, 1.3));
    }
}

struct HorseGoals;
#[mod_api::sunrise_part]
impl EntityPart for HorseGoals {
    fn register_goals(&self, _host: &mut dyn ServerHost, event: &mut RegisterGoalsEvent<'_, '_>) {
        // `horse.tasks.addTask(4, new EntityAIHorseFollowOwner(horse, 1.5d, 2.0f, 20.0f))`.
        event.goals.add_goal(4, HorseFollowOwner::new(1.5, 2.0, 20.0));
    }
}

/// Java's `EntityHorse` is every horse kind.
pub(crate) const HORSES: [&str; 5] =
    ["minecraft:horse", "minecraft:donkey", "minecraft:mule", "minecraft:skeleton_horse", "minecraft:zombie_horse"];

pub(crate) fn register(r: &mut dyn Registrar) {
    r.entity_part("minecraft:creeper", CreeperGoals);
    for h in HORSES {
        r.entity_part(h, HorseGoals);
    }
}

fn mob_place(cx: &GoalContext<'_>) -> Option<(LevelRef, [f64; 3], i64)> {
    let e = cx.mob().entity();
    let level = e.level(cx.host())?;
    let pos = e.position(cx.host())?;
    let now = level.game_time(cx.host())?;
    Some((level, pos, now))
}

fn dist_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// `EntityAIAvoidPlayerWithBackpack(creature, EntityPlayer.class, distance, farSpeed, nearSpeed, OCELOT)`.
struct AvoidPlayerWithBackpack {
    distance: f64,
    far_speed: f64,
    near_speed: f64,
    /// `closestLivingEntity`'s position, and the spot the path leads to.
    threat: Option<[f64; 3]>,
    target: [f64; 3],
    near: bool,
}

impl AvoidPlayerWithBackpack {
    fn new(distance: f64, far_speed: f64, near_speed: f64) -> Self {
        Self { distance, far_speed, near_speed, threat: None, target: [0.0; 3], near: false }
    }
}

impl Goal for AvoidPlayerWithBackpack {
    fn flags(&self) -> GoalFlags {
        // `setMutexBits(1)`: the move bit.
        GoalFlags::MOVE
    }
    fn name(&self) -> &'static str {
        "AvoidPlayerWithBackpack"
    }
    fn can_use(&mut self, cx: &mut GoalContext<'_>) -> bool {
        if OCELOT_WEARERS.is_empty() {
            return false;
        }
        let Some((level, pos, now)) = mob_place(cx) else { return false };
        // `selectEntitiesWithinAABB(EntityPlayer, boundingBox.expand(distance, 3, distance))`: the last wearer found.
        let mut threat: Option<[f64; 3]> = None;
        OCELOT_WEARERS.visit(now, |w: &Wearer| {
            if w.level == level
                && (w.pos[0] - pos[0]).abs() <= self.distance + 0.3
                && (w.pos[2] - pos[2]).abs() <= self.distance + 0.3
                && (w.pos[1] - pos[1]).abs() <= 3.0 + 1.7
            {
                threat = Some(w.pos);
            }
        });
        let Some(t) = threat else { return false };
        // `RandomPositionGenerator.findRandomTargetBlockAwayFrom(creature, 16, 7, threat)`: a spot up to 16 blocks
        // further away from the threat, up to 7 up or down.
        let (dx, dz) = (pos[0] - t[0], pos[2] - t[2]);
        let len = (dx * dx + dz * dz).sqrt().max(1e-3);
        let reach = 8.0 + f64::from(cx.random().next_int_bound(9));
        let spread = |r: i32| f64::from(r) - 3.0;
        let sx = spread(cx.random().next_int_bound(7) as i32);
        let sz = spread(cx.random().next_int_bound(7) as i32);
        let sy = f64::from(cx.random().next_int_bound(15) as i32 - 7);
        let target = [pos[0] + dx / len * reach + sx, pos[1] + sy, pos[2] + dz / len * reach + sz];
        // A spot closer to the threat than the creeper is is no escape.
        if dist_sq(t, target) < dist_sq(t, pos) {
            return false;
        }
        self.threat = Some(t);
        self.target = target;
        true
    }
    fn start(&mut self, cx: &mut GoalContext<'_>) {
        self.near = false;
        if !cx.move_to(self.target, self.far_speed) {
            self.threat = None;
        }
    }
    fn can_continue(&mut self, cx: &mut GoalContext<'_>) -> bool {
        // `!entityPathNavigate.noPath()`.
        self.threat.is_some() && cx.mob().is_done(cx.host()) == Some(false)
    }
    fn tick(&mut self, cx: &mut GoalContext<'_>) {
        // `updateTask`: the near speed within 7 blocks of the threat, else the far one.
        let (Some(t), Some((_, pos, _))) = (self.threat, mob_place(cx)) else { return };
        let near = dist_sq(pos, t) < 49.0;
        if near != self.near {
            self.near = near;
            let speed = if near { self.near_speed } else { self.far_speed };
            let _ = cx.move_to(self.target, speed);
        }
    }
    fn stop(&mut self, _cx: &mut GoalContext<'_>) {
        // `resetTask`.
        self.threat = None;
    }
}

/// `EntityAIHorseFollowOwner(horse, speed, minDist, maxDist)`.
struct HorseFollowOwner {
    speed: f64,
    min_dist: f64,
    max_dist: f64,
    tick_counter: i32,
    owner: Option<Wearer>,
}

impl HorseFollowOwner {
    fn new(speed: f64, min_dist: f64, max_dist: f64) -> Self {
        Self { speed: speed * 2.0, min_dist, max_dist, tick_counter: 0, owner: None }
    }
    /// The owner while they wear the Horse pack, near enough to be seen this tick.
    fn owner(cx: &GoalContext<'_>, level: LevelRef, now: i64) -> Option<Wearer> {
        let horse = LivingRef::new(cx.mob().entity());
        let owner = horse.owner(cx.host())?;
        let mut found = None;
        HORSE_WEARERS.visit(now, |w| {
            if w.uuid == owner && w.level == level {
                found = Some(*w);
            }
        });
        found
    }
}

impl Goal for HorseFollowOwner {
    fn flags(&self) -> GoalFlags {
        GoalFlags::NONE
    }
    fn name(&self) -> &'static str {
        "HorseFollowOwner"
    }
    fn can_use(&mut self, cx: &mut GoalContext<'_>) -> bool {
        if HORSE_WEARERS.is_empty() {
            return false;
        }
        let e = cx.mob().entity();
        let horse = LivingRef::new(e);
        // `!isTame() || getLeashed() || !hasCustomNameTag()`.
        if horse.is_tamed(cx.host()) != Some(true)
            || e.leash_holder(cx.host()).is_some()
            || !matches!(e.custom_name(cx.host()), Ok(Some(_)))
        {
            return false;
        }
        let Some((level, pos, now)) = mob_place(cx) else { return false };
        let Some(owner) = Self::owner(cx, level, now) else { return false };
        self.owner = Some(owner);
        dist_sq(pos, owner.pos) >= self.min_dist * self.min_dist * 20.0
    }
    fn can_continue(&mut self, cx: &mut GoalContext<'_>) -> bool {
        let Some((level, pos, now)) = mob_place(cx) else { return false };
        let Some(owner) = Self::owner(cx, level, now) else { return false };
        self.owner = Some(owner);
        cx.mob().is_done(cx.host()) == Some(false) && dist_sq(pos, owner.pos) > self.max_dist * self.max_dist * 2.0
    }
    fn start(&mut self, cx: &mut GoalContext<'_>) {
        self.tick_counter = 0;
        // Java's first `updateTask` comes a tick later; start the path at once so `continueExecuting` has one.
        if let Some(o) = self.owner {
            let _ = cx.move_to(o.pos, self.speed);
        }
    }
    fn stop(&mut self, cx: &mut GoalContext<'_>) {
        self.owner = None;
        cx.stop_navigation();
    }
    fn tick(&mut self, cx: &mut GoalContext<'_>) {
        self.tick_counter -= 1;
        if self.tick_counter <= 0 {
            self.tick_counter = 10;
            if let Some(o) = self.owner
                && cx.mob().entity().leash_holder(cx.host()).is_none()
            {
                let _ = cx.move_to(o.pos, self.speed);
            }
        }
    }
}

/// `PlayerEventHandler.interactWithCreatures` (horse part) and `GeneralEventHandler.makeHorsesFollowOwner`: a tame
/// horse renamed with a name tag becomes the player's, and a tame named horse's follow range is 100.
pub(crate) fn on_name_horse(host: &mut dyn ServerHost, player: u128, horse: EntityRef) {
    let living = LivingRef::new(horse);
    if living.is_tamed(&*host) != Some(true) || matches!(horse.custom_name(&*host), Ok(Some(_))) {
        return;
    }
    // `horse.setTamedBy(player)`: the owner is saved as `Owner`.
    let (a, b) = ((player >> 64) as u64, player as u64);
    let owner = vec![(a >> 32) as i32, a as i32, (b >> 32) as i32, b as i32];
    let mut tag = Compound::new();
    crate::core::set(&mut tag, "Owner", Tag::IntArray(owner));
    let _ = horse.merge_nbt(host, tag);
    let _ = living.set_attribute_base(host, "minecraft:follow_range", 100.0);
}

/// `makeHorsesFollowOwner`: on join, a tame named horse follows from up to 100 blocks.
pub(crate) fn on_horse_join(host: &mut dyn ServerHost, horse: EntityRef) {
    let living = LivingRef::new(horse);
    if living.is_tamed(&*host) == Some(true) && matches!(horse.custom_name(&*host), Ok(Some(_))) {
        let _ = living.set_attribute_base(host, "minecraft:follow_range", 100.0);
    }
}
