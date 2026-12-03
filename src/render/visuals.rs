//! `client/Visuals.java`: the particles shown at a player wearing a pack (Java: the server sends an
//! EntityParticlePacket and the client spawns them). Here the server sends them with `send_particles`, which
//! reaches everyone near, as the packet did. Callers (A: rainbow/slime abilities, D: copter/jetpack) pass the
//! player's position, its body yaw (`renderYawOffset`) and its bounding box's min y.

#![allow(dead_code)] // called by workers A and D

use mod_api::*;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

struct Keys {
    note: ParticleKey,
    item_slime: ParticleKey,
    smoke: ParticleKey,
    cloud: ParticleKey,
}
static KEYS: OnceLock<Keys> = OnceLock::new();

/// From `Hooks::register`.
pub(crate) fn register(r: &mut dyn Registrar) {
    let _ = KEYS.set(Keys {
        note: r.particle_key("minecraft:note"),
        item_slime: r.particle_key("minecraft:item_slime"),
        smoke: r.particle_key("minecraft:smoke"),
        cloud: r.particle_key("minecraft:cloud"),
    });
}

/// `world.rand.nextFloat()` (a small xorshift; looks only).
fn rand_f() -> f32 {
    static S: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    let mut x = S.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    S.store(x, Ordering::Relaxed);
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// `nextGaussian`, Box-Muller.
fn rand_gauss() -> f64 {
    let u = f64::from(rand_f()).max(1e-9);
    let v = f64::from(rand_f());
    (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
}

/// `Vec3.rotateAroundY(-yaw * pi / 180)`.
fn rotate_y(v: [f64; 3], body_yaw: f32) -> [f64; 3] {
    let a = f64::from(-body_yaw).to_radians();
    let (s, c) = a.sin_cos();
    [v[0] * c + v[2] * s, v[1], v[2] * c - v[0] * s]
}

/// One particle with a velocity (`sendParticles` with count 0 moves it by `spread * speed`).
fn one(host: &mut dyn ServerHost, level: LevelRef, key: ParticleKey, at: [f64; 3], velocity: [f64; 3]) {
    let _ = level.send_particles(host, &ParticleOptions::simple(key), None, at, velocity, 1.0, 0);
}

/// `Visuals.NyanParticles`: six notes round the player, 0.8 above its feet.
pub(crate) fn nyan(host: &mut dyn ServerHost, level: LevelRef, pos: [f64; 3], min_y: f64) {
    let Some(k) = KEYS.get() else { return };
    let i = 2.0f32;
    for _ in 0..6 {
        let f = rand_f() * std::f32::consts::TAU;
        let f1 = rand_f() * 0.5 + 0.5;
        let (dx, dz) = (f.sin() * i * 0.5 * f1, f.cos() * i * 0.5 * f1);
        // The note's colour is its x "speed" (0..1 over 24 steps).
        let color = f64::from((rand_f() * 24.0).floor()) / 24.0;
        one(host, level, k.note, [pos[0] + f64::from(dx), min_y + 0.8, pos[2] + f64::from(dz)], [color, 0.0, 0.0]);
    }
}

/// `Visuals.SlimeParticles`: six slime crumbs round the player's feet.
pub(crate) fn slime(host: &mut dyn ServerHost, level: LevelRef, pos: [f64; 3], min_y: f64) {
    let Some(k) = KEYS.get() else { return };
    let i = 3.0f32;
    for _ in 0..6 {
        let f = rand_f() * std::f32::consts::TAU;
        let f1 = rand_f() * 0.5 + 0.5;
        let (dx, dz) = (f.sin() * i * 0.5 * f1, f.cos() * i * 0.5 * f1);
        one(host, level, k.item_slime, [pos[0] + f64::from(dx), min_y, pos[2] + f64::from(dz)], [0.0, 0.0625, 0.0]);
    }
}

/// `Visuals.CopterParticles`: a puff of smoke from the exhaust, (-0.25, -0.19, -0.40) turned with the body.
pub(crate) fn copter(host: &mut dyn ServerHost, level: LevelRef, pos: [f64; 3], body_yaw: f32) {
    let Some(k) = KEYS.get() else { return };
    let v = rotate_y([-0.25, -0.19, -0.40], body_yaw);
    one(host, level, k.smoke, [pos[0] + v[0], pos[1] + v[1], pos[2] + v[2]], [0.0, -0.4, 0.0]);
}

/// `Visuals.JetpackParticles`: four puffs of steam from each nozzle, (∓0.5, -0.5, -0.5) turned with the body.
/// Java spawns its own SteamFX (worker D's particle); `steam` is that particle's key if D registers one, else
/// vanilla's cloud stands in.
pub(crate) fn jetpack(host: &mut dyn ServerHost, level: LevelRef, pos: [f64; 3], body_yaw: f32, steam: Option<ParticleKey>) {
    let Some(k) = KEYS.get() else { return };
    let key = steam.unwrap_or(k.cloud);
    for side in [-0.5, 0.5] {
        let v = rotate_y([side, -0.5, -0.5], body_yaw);
        let at = [pos[0] + v[0], pos[1] + v[1], pos[2] + v[2]];
        for _ in 0..4 {
            one(host, level, key, at, [0.04 * rand_gauss(), -0.8, 0.04 * rand_gauss()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotation_and_random() {
        let v = rotate_y([1.0, 0.0, 0.0], 0.0);
        assert!((v[0] - 1.0).abs() < 1e-9);
        for _ in 0..100 {
            let r = rand_f();
            assert!((0.0..1.0).contains(&r));
        }
    }
}
