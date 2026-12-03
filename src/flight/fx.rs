//! `EntitySoundPacket` + `EntityParticlePacket` + `ClientActions` + the moving sounds (`CopterPackSound`,
//! `JetpackSoundOn`, `BoilingBoilerSound`, `LeakingBoilerSound`, `NyanMovingSound`) + `Visuals` (copter smoke,
//! jetpack steam (`SteamFX`), nyan notes, slime) + `PlayerActionPacket.JETPACK_IN_USE`.
//!
//! The server tells the players near an entity what it does ([`send`]): a sound to start, or an effect state the
//! client keeps (the copter's status, the jetpack's use). Java sent a particle packet every tick; here the state goes
//! out when it changes and again every [`REFRESH`] ticks, and the client draws the per-tick particles itself while
//! the state is fresh. A started sound follows its entity as Java's `MovingSound.update` did, its pitch from the
//! entity's motion, and stops when the state says so (or the entity goes).
//!
//! The client tells the server whether it holds jump while its jetpack is on ([`JUMP_CHANNEL`]), only on change.

use mod_api::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

pub(crate) const CHANNEL: &str = "adventurebackpack:entity_fx";
pub(crate) const JUMP_CHANNEL: &str = "adventurebackpack:jetpack_in_use";

/// `EntitySoundPacket` codes (Java's numbers) and this port's effect states.
pub(crate) const NYAN_SOUND: u8 = 0;
pub(crate) const COPTER: u8 = 1;
pub(crate) const JETPACK: u8 = 2;
pub(crate) const BOILING_BUBBLES: u8 = 3;
pub(crate) const LEAKING_STEAM: u8 = 4;
/// `EntityParticlePacket.NYAN_PARTICLE` / `SLIME_PARTICLE` (one burst each).
pub(crate) const NYAN_PARTICLE: u8 = 10;
pub(crate) const SLIME_PARTICLE: u8 = 12;

/// Bit of a COPTER / JETPACK value: start the sound (the copter turned on, the jetpack's fizz).
pub(crate) const START: u8 = 0x80;

/// Ticks between resends of a running effect's state; the client drops one not refreshed for twice that.
pub(crate) const REFRESH: u32 = 20;

/// `ConfigHandler.allowSoundCopter` / `allowSoundJetpack` (client options in Java, on by default).
const ALLOW_SOUND_COPTER: bool = true;
const ALLOW_SOUND_JETPACK: bool = true;

struct FxIn;
struct JumpIn;

pub(crate) fn register(r: &mut dyn Registrar) {
    let mut payloads = r.payload_handlers();
    let mut reg = payloads.registrar("1");
    reg.play_to_client(PayloadId(CHANNEL.to_owned()), Some(Arc::new(FxIn)));
    reg.play_to_server(PayloadId(JUMP_CHANNEL.to_owned()), Arc::new(JumpIn));
}

/// The vanilla particle keys the effects use.
pub(crate) struct Particles {
    pub smoke: ParticleKey,
    pub white_smoke: ParticleKey,
    pub note: ParticleKey,
    pub slime: ParticleKey,
}
pub(crate) static PARTICLES: OnceLock<Particles> = OnceLock::new();

pub(crate) fn register_particles(r: &mut dyn Registrar) {
    let _ = PARTICLES.set(Particles {
        smoke: r.particle_key("minecraft:smoke"),
        white_smoke: r.particle_key("minecraft:white_smoke"),
        note: r.particle_key("minecraft:note"),
        slime: r.particle_key("minecraft:item_slime"),
    });
}

// ---- Server side

fn bytes(kind: u8, value: u8, entity: u32) -> PayloadBytes {
    let mut b = vec![kind, value];
    b.extend_from_slice(&entity.to_le_bytes());
    PayloadBytes(b)
}

/// `ModNetwork.sendToNearby` (the trackers and the player) or, with `self_only`, `net.sendTo(player)`.
pub(crate) fn send(host: &mut dyn ServerHost, player: u128, kind: u8, value: u8, self_only: bool) {
    let Some(p) = host.player(player) else { return };
    let entity = p.entity().id();
    let id = PayloadId(CHANNEL.to_owned());
    let mut to = vec![p];
    if !self_only {
        let _ = p.entity().visit_trackers(&*host, &mut |t| {
            if t.uuid() != player {
                to.push(t);
            }
            std::ops::ControlFlow::Continue(())
        });
    }
    for t in to {
        let _ = t.send_payload(host, &id, bytes(kind, value, entity));
    }
}

/// Whether each player holds jump with a jetpack on (`PlayerActionPacket.JETPACK_IN_USE` / `NOT_IN_USE`).
static JUMPING: Mutex<Option<HashMap<u128, bool>>> = Mutex::new(None);

pub(crate) fn jumping(player: u128) -> bool {
    JUMPING.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&player).copied()).unwrap_or(false)
}

pub(crate) fn forget_jumping(player: u128) {
    if let Some(m) = JUMPING.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        m.remove(&player);
    }
}

impl IPayloadHandler for JumpIn {
    fn handle(&self, payload: PayloadBytes, cx: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        let [b] = payload.0[..] else { return Ok(()) };
        if let Ok(p) = cx.player() {
            JUMPING.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(p.uuid(), b != 0);
        }
        Ok(())
    }
}

// ---- Client side

impl IPayloadHandler for FxIn {
    fn handle(&self, payload: PayloadBytes, _cx: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        let b = payload.0;
        if b.len() == 6 {
            let entity = u32::from_le_bytes([b[2], b[3], b[4], b[5]]);
            client(|c| {
                if c.inbox.len() < 512 {
                    c.inbox.push((b[0], b[1], entity));
                }
            });
        }
        Ok(())
    }
}

#[derive(Default)]
struct Ent {
    /// Copter status (0 off) and the client tick it was last told.
    copter: (u8, u64),
    /// Jetpack in use and when last told.
    jet: (bool, u64),
    copter_sound: Option<SoundRef>,
    jet_sound: Option<SoundRef>,
    boil_sound: Option<SoundRef>,
    leak_sound: Option<SoundRef>,
    nyan_sound: Option<SoundRef>,
    boiling: bool,
    leaking: bool,
    nyan_until: u64,
}

#[derive(Default)]
struct Client {
    tick: u64,
    inbox: Vec<(u8, u8, u32)>,
    ents: HashMap<u32, Ent>,
    /// The jump flag last sent to the server.
    jump_sent: bool,
    rng: u64,
}

static CLIENT: Mutex<Option<Client>> = Mutex::new(None);

fn client<R>(f: impl FnOnce(&mut Client) -> R) -> R {
    let mut g = CLIENT.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| Client { rng: 0x9E37_79B9_7F4A_7C15, ..Client::default() }))
}

/// The local player's jump state for its jetpack, sent when it changes (Java sent it every tick).
pub(crate) fn send_jump(host: &mut dyn ClientHost, jumping: bool) {
    let changed = client(|c| std::mem::replace(&mut c.jump_sent, jumping) != jumping);
    if changed {
        let _ = host.send_payload_to_server(&PayloadId(JUMP_CHANNEL.to_owned()), PayloadBytes(vec![u8::from(jumping)]));
    }
}

fn next(rng: &mut u64) -> f64 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    (*rng >> 11) as f64 / (1u64 << 53) as f64
}

fn gaussian(rng: &mut u64) -> f64 {
    let u1 = next(rng).max(1e-12);
    let u2 = next(rng);
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

/// `Vec3.rotateAroundY(-yawOffset in radians)` then added to the player's position. Java's player `posY` is at the
/// eyes (`yOffset` 1.62); 26.3's is at the feet.
fn offset(pos: [f64; 3], body_yaw: f32, v: [f64; 3]) -> [f64; 3] {
    let angle = f64::from(-body_yaw) * std::f64::consts::PI / 180.0;
    let (sin, cos) = angle.sin_cos();
    let x = v[0] * cos + v[2] * sin;
    let z = v[2] * cos - v[0] * sin;
    [pos[0] + x, pos[1] + 1.62 + v[1], pos[2] + z]
}

fn play(host: &dyn ClientHost, id: &str, at: [f64; 3], volume: f32, pitch: f32, looping: bool) -> Option<SoundRef> {
    let mut s = SoundPlay::at(id, SoundSource::Players, at).with_volume(volume).with_pitch(pitch);
    if looping {
        s = s.looping(0);
    }
    host.play_local_sound(&s, 0)
}

fn stop(host: &dyn ClientHost, s: &mut Option<SoundRef>) {
    if let Some(s) = s.take() {
        s.stop(host);
    }
}

fn alive(host: &dyn ClientHost, s: &Option<SoundRef>) -> bool {
    s.is_some_and(|s| s.state(host).is_some_and(|st| st != SoundState::Stopped))
}

/// Each client tick: the messages, the sounds' positions and pitches, the particles of running effects.
pub(crate) fn client_tick(host: &mut dyn ClientHost) {
    let mut c = CLIENT.lock().unwrap_or_else(|e| e.into_inner());
    let c = c.get_or_insert_with(|| Client { rng: 0x9E37_79B9_7F4A_7C15, ..Client::default() });
    c.tick += 1;
    let now = c.tick;
    let inbox = std::mem::take(&mut c.inbox);
    for (kind, value, id) in inbox {
        let h: &dyn ClientHost = &*host;
        let Some(entity) = h.entity(id) else { continue };
        let at = entity.position(h).unwrap_or([0.0; 3]);
        let e = c.ents.entry(id).or_default();
        match kind {
            COPTER => {
                e.copter = (value & !START, now);
                if value & START != 0 && value & !START != 0 && ALLOW_SOUND_COPTER && !alive(h, &e.copter_sound) {
                    // CopterPackSound: volume 0.6, pitch 1, repeating.
                    e.copter_sound = play(h, "adventurebackpack:helicopter3", at, 0.6, 1.0, true);
                }
            }
            JETPACK => {
                e.jet = (value & 1 != 0, now);
                if value & START != 0 && ALLOW_SOUND_JETPACK && !alive(h, &e.jet_sound) {
                    // JetpackSoundOn: volume 0.9, pitch 1, repeating while in use.
                    e.jet_sound = play(h, "adventurebackpack:s_jetpackon", at, 0.9, 1.0, true);
                }
            }
            BOILING_BUBBLES => {
                e.boiling = value != 0;
                if e.boiling && ALLOW_SOUND_JETPACK && !alive(h, &e.boil_sound) {
                    // BoilingBoilerSound: volume 0.25, pitch 0.4.
                    e.boil_sound = play(h, "adventurebackpack:s_boiling", at, 0.25, 0.4, true);
                }
            }
            LEAKING_STEAM => {
                e.leaking = value != 0;
                if e.leaking && ALLOW_SOUND_JETPACK && !alive(h, &e.leak_sound) {
                    // LeakingBoilerSound: volume 0.2, pitch 1.2.
                    e.leak_sound = play(h, "adventurebackpack:s_background2", at, 0.2, 1.2, true);
                }
            }
            NYAN_SOUND => {
                // NyanMovingSound: volume 0.8, played once (canRepeat false), following the player.
                if !alive(h, &e.nyan_sound) {
                    e.nyan_sound = play(h, "adventurebackpack:nyan", at, 0.8, 1.0, false);
                }
                e.nyan_until = now + 20 * 150;
            }
            NYAN_PARTICLE => nyan_particles(host, at, &mut c.rng),
            SLIME_PARTICLE => slime_particles(host, at, &mut c.rng),
            _ => {}
        }
    }
    let stale = u64::from(REFRESH) * 2;
    let ids: Vec<u32> = c.ents.keys().copied().collect();
    for id in ids {
        let entity = host.entity(id);
        let pos = entity.and_then(|e| e.position(&*host));
        let Some(e) = c.ents.get_mut(&id) else { continue };
        let Some((entity, pos)) = entity.zip(pos) else {
            // The entity is gone (`thePlayer.isDead` / out of the world): every sound ends.
            for s in [&mut e.copter_sound, &mut e.jet_sound, &mut e.boil_sound, &mut e.leak_sound, &mut e.nyan_sound] {
                stop(&*host, s);
            }
            c.ents.remove(&id);
            continue;
        };
        let h: &dyn ClientHost = &*host;
        let copter_on = e.copter.0 != 0 && now - e.copter.1 <= stale;
        let jet_on = e.jet.0 && now - e.jet.1 <= stale;
        // CopterPackSound.update: done when off; pitch from the motion.
        if alive(h, &e.copter_sound) {
            if copter_on {
                let vy = entity.delta_movement(h).map_or(0.0, |v| v[1]);
                let ground = entity.on_ground(h).unwrap_or(false);
                let sneak = entity.is_shift_key_down(h).unwrap_or(false);
                let pitch = if e.copter.0 == 2 {
                    if vy > 0.0 { 1.2 } else if vy < -0.1 { 0.8 } else { 1.0 }
                } else if ground {
                    0.8
                } else if vy > 0.0 {
                    1.2
                } else if sneak {
                    0.8
                } else {
                    1.0
                };
                if let Some(s) = e.copter_sound {
                    s.set_pitch(h, pitch);
                    s.move_to(h, pos);
                }
            } else {
                stop(h, &mut e.copter_sound);
            }
        }
        for (on, sound) in [(jet_on, &mut e.jet_sound), (e.boiling, &mut e.boil_sound), (e.leaking, &mut e.leak_sound)] {
            if alive(h, sound) {
                if on {
                    if let Some(s) = *sound {
                        s.move_to(h, pos);
                    }
                } else {
                    stop(h, sound);
                }
            }
        }
        if alive(h, &e.nyan_sound) {
            if now <= e.nyan_until {
                if let Some(s) = e.nyan_sound {
                    s.move_to(h, pos);
                }
            } else {
                stop(h, &mut e.nyan_sound);
            }
        }
        let yaw = entity.body_yaw(h).unwrap_or(0.0);
        let Some(keys) = PARTICLES.get() else { continue };
        if copter_on {
            // Visuals.CopterParticles: one smoke puff behind the left shoulder, falling.
            let at = offset(pos, yaw, [-0.25, -0.19, -0.40]);
            host.add_particle(&ParticleOptions::simple(keys.smoke), at, [0.0, -0.4, 0.0]);
        }
        if jet_on {
            // Visuals.JetpackParticles: four steam puffs (SteamFX) from each nozzle.
            let left = offset(pos, yaw, [-0.5, -0.5, -0.5]);
            let right = offset(pos, yaw, [0.5, -0.5, -0.5]);
            for _ in 0..4 {
                for at in [left, right] {
                    let v = [0.04 * gaussian(&mut c.rng), -0.8, 0.04 * gaussian(&mut c.rng)];
                    host.add_particle(&ParticleOptions::simple(keys.white_smoke), at, v);
                }
            }
        }
        if !copter_on && !jet_on && !e.boiling && !e.leaking && e.copter_sound.is_none() && e.jet_sound.is_none()
            && e.nyan_sound.is_none() && now > e.nyan_until
        {
            c.ents.remove(&id);
        }
    }
}

/// `Visuals.NyanParticles`: notes around the player at its feet + 0.8.
fn nyan_particles(host: &mut dyn ClientHost, at: [f64; 3], rng: &mut u64) {
    let Some(keys) = PARTICLES.get() else { return };
    let i = 2.0;
    for _ in 0..6 {
        let f = next(rng) * std::f64::consts::PI * 2.0;
        let f1 = next(rng) * 0.5 + 0.5;
        let (x, z) = (f.sin() * i * 0.5 * f1, f.cos() * i * 0.5 * f1);
        let colour = 2f64.powf(((next(rng) * 169.0).floor() - 12.0) / 12.0) / 24.0;
        host.add_particle(&ParticleOptions::simple(keys.note), [at[0] + x, at[1] + 0.8, at[2] + z], [colour, -1.0, 0.0]);
    }
}

/// `Visuals.SlimeParticles`: slime bits around the feet.
fn slime_particles(host: &mut dyn ClientHost, at: [f64; 3], rng: &mut u64) {
    let Some(keys) = PARTICLES.get() else { return };
    let i = 3.0;
    for _ in 0..6 {
        let f = next(rng) * std::f64::consts::PI * 2.0;
        let f1 = next(rng) * 0.5 + 0.5;
        let (x, z) = (f.sin() * i * 0.5 * f1, f.cos() * i * 0.5 * f1);
        host.add_particle(&ParticleOptions::simple(keys.slime), [at[0] + x, at[1], at[2] + z], [0.0, 0.0625, 0.0]);
    }
}
