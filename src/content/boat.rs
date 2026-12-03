//! EntityInflatableBoat (an EntityBoat that inflates over 30 ticks after it is placed, motorized or not) with
//! RendererInflatableBoat/ModelInflatableBoat, and ItemComponent.placeBoat (metas 7 and 8).
//!
//! The boat is a general entity: its state (Java's `Inflation`, `Inflated`, `Motorized` and EntityBoat's hit wobble
//! `TimeSinceHit`, `DamageTaken`, `ForwardDirection`) is the synced, saved attachment `adventurebackpack:boat`. Its
//! server tick is `onUpdate`'s server branch: buoyancy from the water in five slices of its box, the rider's push in
//! the way they look (`moveForward` from the rider's keys, sent by their client: `RIDER_INPUT`), speed 0.07..0.35,
//! snow layers and lily pads broken, `moveEntity`, and the yaw following the motion by at most 20 degrees a tick.

use super::model;
use super::models;
use crate::core::*;
use mod_api::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

pub(crate) const ATT_BOAT: &str = "adventurebackpack:boat";

static BOAT_KEY: OnceLock<AttachmentKey<Compound>> = OnceLock::new();
/// The server's last `moveForward`/`moveStrafing` of each rider (uuid), from their client.
static INPUTS: Mutex<Option<HashMap<u128, (f32, f32)>>> = Mutex::new(None);
/// The client's last sampled keys (forward, strafe), and the last ones sent.
static LOCAL_INPUT: Mutex<((f32, f32), Option<(f32, f32)>)> = Mutex::new(((0.0, 0.0), None));
const RIDER_CHANNEL: &str = "adventurebackpack:rider_input";
/// Per-boat speed multipliers (`speedMultiplier`, not saved in Java either), by entity id.
static SPEED: Mutex<Option<HashMap<u32, f64>>> = Mutex::new(None);

/// The rider's keys as two signed bytes (forward, strafe: -1, 0 or 1 at full push; a stick's partial push scaled).
struct RiderInput;
impl IPayloadHandler for RiderInput {
    fn handle(&self, payload: PayloadBytes, cx: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        if let Ok(player) = cx.player()
            && let [f, s] = payload.0[..]
        {
            let f = f32::from(f as i8) / 100.0;
            let s = f32::from(s as i8) / 100.0;
            INPUTS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(player.uuid(), (f.clamp(-1.0, 1.0), s.clamp(-1.0, 1.0)));
        }
        Ok(())
    }
}

pub(crate) struct Boat;

pub(crate) fn register(r: &mut dyn Registrar) {
    // EntityBoat.setSize(1.5, 0.6); tracked as ModEntities registered it (64 blocks: 4 chunks, every tick).
    if let Err(e) = r.declare_general_entity(
        "inflatable_boat",
        GeneralEntityCategory::Misc,
        1.5,
        0.6,
        Some([0.0, 0.15, 0.0]),
        GeneralSavePolicy::Save,
        true,
        true,
        false,
        None,
        4,
        1,
        1,
        &[],
    ) {
        eprintln!("[adventurebackpack] inflatable boat refused: {e:?}");
    }
    let desc = AttachmentDescriptor::new(ATT_BOAT, Compound::new).serialize(COMPOUND_CODEC).sync(COMPOUND_SYNC_CODEC);
    match r.register_attachment_type(desc) {
        Ok(k) => {
            let _ = BOAT_KEY.set(k);
        }
        Err(e) => eprintln!("[adventurebackpack] {ATT_BOAT} refused: {e}"),
    }
    r.entity_part(ENTITY_INFLATABLE_BOAT, Boat);
    let mut payloads = r.payload_handlers();
    let mut view = payloads.registrar("1");
    view.play_to_server(PayloadId(RIDER_CHANNEL.into()), Arc::new(RiderInput));
}

fn state(host: &mut dyn ServerHost, id: u32) -> Compound {
    let Some(k) = BOAT_KEY.get() else { return Compound::new() };
    k.get_existing(host, Holder::Entity(id), |v| v.cloned()).ok().flatten().unwrap_or_default()
}

fn set_state(host: &mut dyn ServerHost, id: u32, c: Compound) {
    if let Some(k) = BOAT_KEY.get() {
        let _ = k.set(host, Holder::Entity(id), c);
    }
}

fn get_float(c: &Compound, k: &str) -> f32 {
    match c.get(&key(k)) {
        Some(Tag::Float(v)) => f32::from_bits(*v),
        Some(Tag::Double(v)) => f64::from_bits(*v) as f32,
        _ => 0.0,
    }
}

/// ItemComponent.placeBoat: on the block looked at within 5 blocks (water stops the look), unless an entity is in
/// the way or the boat would collide; one item used unless creative.
pub(crate) fn place(host: &mut dyn ServerHost, event: &UseItemEvent<'_>, motorized: bool) -> Option<InteractionResult> {
    let player = host.player(event.player)?;
    let entity = player.entity();
    let hit = entity.pick(&*host, 5.0, true)?;
    if hit.miss {
        return Some(InteractionResult::Pass);
    }
    let pos = hit.block;
    let level = entity.level(&*host)?;
    let mut at = pos;
    if let Some(snow) = host.block_key("minecraft:snow")
        && level.block(&*host, at) == Some(snow)
    {
        at[1] -= 1;
    }
    let yaw = entity.rotation(&*host).map_or(0.0, |r| r[0]);
    let facing = ((((f64::from(yaw) * 4.0 / 360.0) + 0.5).floor() as i32 & 3) - 1) as f32 * 90.0;
    let spot = [f64::from(at[0]) + 0.5, f64::from(at[1]) + 1.0, f64::from(at[2]) + 0.5];
    // getCollidingBoundingBoxes(boat, boundingBox.expand(-0.1, -0.1, -0.1)).
    let aabb = [spot[0] - 0.65, spot[1] + 0.1, spot[2] - 0.65, spot[0] + 0.65, spot[1] + 0.5, spot[2] + 0.65];
    if level.has_collisions(&*host, aabb) != Some(false) {
        return Some(InteractionResult::Consume);
    }
    let mut spawn = EntitySpawn::new(SpawnBody::General);
    spawn.rotation = Some([facing, 0.0]);
    let boat = level.spawn_entity(host, ENTITY_INFLATABLE_BOAT, spot, &spawn)?;
    let mut c = Compound::new();
    set_bool(&mut c, "Motorized", motorized);
    set(&mut c, "Inflation", Tag::Float(0.25f32.to_bits()));
    set_bool(&mut c, "Inflated", false);
    set(&mut c, "ForwardDirection", Tag::Int(1));
    set_state(host, boat.id(), c);
    if !player.is_creative(&*host).unwrap_or(false)
        && let Some(less) = event.stack.clone().shrink(1)
    {
        let _ = LivingRef::new(player.entity()).set_hand_item(host, event.hand, Some(less));
    } else if !player.is_creative(&*host).unwrap_or(false) {
        let _ = LivingRef::new(player.entity()).set_hand_item(host, event.hand, None);
    }
    Some(InteractionResult::Consume)
}

/// EntityInflatableBoat.interactFirst: an inflated boat takes the player, unless another player rides it.
pub(crate) fn interact(host: &mut dyn ServerHost, event: &EntityInteractEvent<'_>) -> Option<InteractionResult> {
    let boat = host.entity(u32::try_from(event.entity).ok()?)?;
    let c = state(host, boat.id());
    if get_float(&c, "Inflation") < 1.0 {
        return Some(InteractionResult::Pass);
    }
    let player = host.players().acting_player()?;
    if boat.controlling_passenger(&*host).is_some() {
        return Some(InteractionResult::Consume);
    }
    let _ = player.entity().start_riding(host, boat, false);
    Some(InteractionResult::Consume)
}

/// EntityInflatableBoat.attackEntityFrom: a hit wobbles the boat; over 40 damage (or any creative hit) it breaks,
/// dropping its item unless creative.
pub(crate) fn attacked(host: &mut dyn ServerHost, event: &mut AttackEntityEvent<'_>) {
    event.cancelled = true;
    let Some(boat) = u32::try_from(event.entity).ok().and_then(|e| host.entity(e)) else { return };
    let attacker = host.players().acting_player();
    let creative = attacker.and_then(|p| p.is_creative(&*host)).unwrap_or(false);
    let damage = attacker.and_then(|p| LivingRef::new(p.entity()).attribute_value(&*host, "minecraft:attack_damage")).unwrap_or(1.0) as f32;
    let mut c = state(host, boat.id());
    let dir = get_int(&c, "ForwardDirection");
    set(&mut c, "ForwardDirection", Tag::Int(if dir == 0 { -1 } else { -dir }));
    set(&mut c, "TimeSinceHit", Tag::Int(10));
    let taken = get_float(&c, "DamageTaken") + damage * 10.0;
    set(&mut c, "DamageTaken", Tag::Float((taken).to_bits()));
    if creative || taken > 40.0 {
        let _ = boat.eject_passengers(host);
        if !creative && let Some(at) = boat.position(&*host) && let Some(level) = boat.level(&*host) {
            let item = if get_bool(&c, "Motorized") { INFLATABLE_BOAT_MOTORIZED } else { INFLATABLE_BOAT };
            if let Some(stack) = item_by_id(&*host, item).and_then(|k| ItemStack::new(k, 1)) {
                let _ = level.spawn_item(host, at[0], at[1], at[2], stack, 10);
            }
        }
        let _ = boat.discard(host);
        SPEED.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(|m| m.remove(&boat.id()));
        return;
    }
    set_state(host, boat.id(), c);
}

#[mod_api::sunrise_part]
impl EntityPart for Boat {
    fn general_entity_tick(&self, event: &mut GeneralEntityTickEvent<'_>) {
        let Some((handle, pos, vel, rot)) = event.subject.with_view(|v| (v.handle(), v.position(), v.delta_movement(), v.rotation())) else { return };
        let host = event.subject.host();
        tick(host, handle, pos, vel, rot);
    }
}

fn is_water(host: &dyn Host, level: LevelRef, p: [i32; 3]) -> bool {
    let Some(fs) = level.fluid_state(host, p) else { return false };
    !fs.is_empty() && (Some(fs.fluid) == host.fluid_key("minecraft:water") || Some(fs.fluid) == host.fluid_key("minecraft:flowing_water"))
}

/// EntityInflatableBoat.onUpdate, server side.
fn tick(host: &mut dyn ServerHost, boat: EntityRef, pos: [f64; 3], vel: [f64; 3], rot: [f32; 2]) {
    let id = boat.id();
    let Some(level) = boat.level(&*host) else { return };
    let mut c = state(host, id);
    let mut changed = false;
    if !get_bool(&c, "Inflated") {
        let inflation = (get_float(&c, "Inflation").max(0.25) + 0.025).min(1.0);
        set(&mut c, "Inflation", Tag::Float((inflation).to_bits()));
        if inflation >= 1.0 {
            set_bool(&mut c, "Inflated", true);
        }
        changed = true;
    }
    let since = get_int(&c, "TimeSinceHit");
    if since > 0 {
        set(&mut c, "TimeSinceHit", Tag::Int(since - 1));
        changed = true;
    }
    let taken = get_float(&c, "DamageTaken");
    if taken > 0.0 {
        set(&mut c, "DamageTaken", Tag::Float(((taken - 1.0).max(0.0)).to_bits()));
        changed = true;
    }
    if changed {
        set_state(host, id, c);
    }
    // Water in five slices of the box (minY - 0.125 .. maxY - 0.125).
    let (min_y, height) = (pos[1], 0.6);
    let col = [pos[0].floor() as i32, pos[2].floor() as i32];
    let mut d0 = 0.0;
    for i in 0..5 {
        let mid = min_y + height * (f64::from(i) + 0.5) / 5.0 - 0.125;
        if is_water(&*host, level, [col[0], mid.floor() as i32, col[1]]) {
            d0 += 0.2;
        }
    }
    let horizontal = (vel[0] * vel[0] + vel[2] * vel[2]).sqrt();
    let [mut mx, mut my, mut mz] = vel;
    if d0 < 1.0 {
        my += 0.039_999_999_105_930_33 * (d0 * 2.0 - 1.0);
    } else {
        if my < 0.0 {
            my /= 2.0;
        }
        my += 0.007_000_000_216_066_837;
    }
    let mut speeds = SPEED.lock().unwrap_or_else(|e| e.into_inner());
    let speed = speeds.get_or_insert_with(HashMap::new).entry(id).or_insert(0.07);
    if let Some(rider) = boat.controlling_passenger(&*host) {
        let re = rider.entity();
        let ryaw = re.rotation(&*host).map_or(0.0, |r| r[0]);
        let uuid = re.uuid(host).unwrap_or(0);
        let (forward, strafe) = INPUTS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&uuid).copied()).unwrap_or((0.0, 0.0));
        let f = (ryaw + -strafe * 90.0).to_radians();
        mx += -f64::from(f.sin()) * *speed * f64::from(forward) * 0.050_000_000_745_058_06;
        mz += f64::from(f.cos()) * *speed * f64::from(forward) * 0.050_000_000_745_058_06;
    }
    let mut d2 = (mx * mx + mz * mz).sqrt();
    if d2 > 0.35 {
        let d4 = 0.35 / d2;
        mx *= d4;
        mz *= d4;
        d2 = 0.35;
    }
    if d2 > horizontal && *speed < 0.35 {
        *speed = (*speed + (0.35 - *speed) / 35.0).min(0.35);
    } else {
        *speed = (*speed - (*speed - 0.07) / 35.0).max(0.07);
    }
    drop(speeds);
    // Snow layers and lily pads at the four corners, at the boat's feet and one up.
    let snow = host.block_key("minecraft:snow");
    let lily = host.block_key("minecraft:lily_pad");
    for l in 0..4 {
        let bx = (pos[0] + (f64::from(l % 2) - 0.5) * 0.8).floor() as i32;
        let bz = (pos[2] + (f64::from(l / 2) - 0.5) * 0.8).floor() as i32;
        for j in 0..2 {
            let p = [bx, pos[1].floor() as i32 + j, bz];
            let b = level.block(&*host, p);
            if b.is_some() && b == snow {
                let _ = level.remove_block(host, p, false);
            } else if b.is_some() && b == lily {
                let _ = level.destroy_block(host, p, true, None, Some(boat), false);
            }
        }
    }
    if boat.on_ground(&*host) == Some(true) {
        mx *= 0.5;
        my *= 0.5;
        mz *= 0.5;
    }
    let moved = boat.move_by(host, [mx, my, mz], MoveCause::SelfMovement).unwrap_or([0.0; 3]);
    // The collision response: a blocked axis stops.
    let damp = |want: f64, got: f64| if (want - got).abs() > 1e-7 { 0.0 } else { want };
    let (nx, ny, nz) = (damp(mx, moved[0]), damp(my, moved[1]), damp(mz, moved[2]));
    // Java keeps the motion after the move as it was (the drag line is commented out).
    let _ = boat.set_delta_movement(host, [nx, ny, nz]);
    // The yaw follows the movement, at most 20 degrees a tick.
    let (dx, dz) = (-moved[0], -moved[2]);
    let mut yaw = f64::from(rot[0]);
    let target = if dx * dx + dz * dz > 0.001 { dz.atan2(dx).to_degrees() } else { yaw };
    let mut d7 = (target - yaw).rem_euclid(360.0);
    if d7 >= 180.0 {
        d7 -= 360.0;
    }
    yaw += d7.clamp(-20.0, 20.0);
    let _ = boat.set_rotation(host, yaw as f32, 0.0);
}

/// The rider's keys, sampled on the client (`movement_input_update`): `moveForward`, `moveStrafing`.
pub(crate) fn sample_input(input: &MovementInput) {
    let mut g = LOCAL_INPUT.lock().unwrap_or_else(|e| e.into_inner());
    g.0 = (input.move_vector[1], input.move_vector[0]);
}

/// Each client tick: the keys go to the server when they change (it reads them for the boat it rides).
pub(crate) fn send_input(host: &mut dyn ClientHost) {
    let mut g = LOCAL_INPUT.lock().unwrap_or_else(|e| e.into_inner());
    if g.1 == Some(g.0) {
        return;
    }
    let (forward, strafe) = g.0;
    let byte = |v: f32| (v.clamp(-1.0, 1.0) * 100.0).round() as i8 as u8;
    if host.send_payload_to_server(&PayloadId(RIDER_CHANNEL.to_owned()), PayloadBytes(vec![byte(forward), byte(strafe)])).is_ok() {
        g.1 = Some(g.0);
    }
}

// ---- RendererInflatableBoat

struct BoatRenderer {
    model: ModelPart,
}

impl EntityRenderer for BoatRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let c = match (&entity.attachments, BOAT_KEY.get()) {
            (Some(snapshot), Some(k)) => snapshot.get(k).map_err(|e| format!("{e:?}"))?.cloned().unwrap_or_default(),
            _ => Compound::new(),
        };
        let inflation = get_float(&c, "Inflation").clamp(0.25, 1.0);
        let motor = get_bool(&c, "Motorized") && get_bool(&c, "Inflated");
        // doRender: up to the 1.7 position (yOffset 0.3 above the box's bottom), turned 180 - yaw, the hit wobble,
        // flipped (-1, -1, 1), the model at 1/16 scaled by the inflation.
        draw.translate([0.0, 0.3, 0.0]);
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - entity.yaw, [0.0; 3]);
        let f2 = get_int(&c, "TimeSinceHit") as f32 - entity.partial;
        let f3 = (get_float(&c, "DamageTaken") - entity.partial).max(0.0);
        if f2 > 0.0 {
            let dir = get_int(&c, "ForwardDirection") as f32;
            draw.rotate_about([1.0, 0.0, 0.0], f2.sin() * f2 * f3 / 10.0 * dir, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([inflation; 3]);
        let sprite = "adventurebackpack:entity/inflatable_boat";
        for name in ["boatSides5", "boatSides3", "boatSides2", "boatSides1", "boatSides4"] {
            if let Some(p) = self.model.get_child(name) {
                draw.model_part(p, sprite, 0xFFFFFF);
            }
        }
        if motor {
            for name in ["Axis", "EngineBody"] {
                if let Some(p) = self.model.get_child(name) {
                    draw.model_part(p, sprite, 0xFFFFFF);
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn register_renderers(event: &mut RegisterEntityRenderersEvent<'_>) {
    let model = model::bake(models::BOAT, 64, 64);
    event.renderers.register(ENTITY_INFLATABLE_BOAT.to_owned(), Arc::new(BoatRenderer { model }));
}

fn item_by_id(host: &dyn Host, id: &str) -> Option<ItemKey> {
    host.item_key(&Identifier::parse(id).ok()?)
}
