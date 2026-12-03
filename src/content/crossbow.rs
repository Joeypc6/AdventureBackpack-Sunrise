//! ItemCrossbow (the Clockwork Crossbow): right-click shoots an arrow at full power unless it is still reloading
//! (`Reloading`, 20 ticks), which also sets `Shot` to 4 (the strings drawn back for 4 ticks); both count down while
//! the crossbow is the held item (`onUpdate` with `current`). `shootArrow`: infinity or creative shoots without an
//! arrow (and the arrow can't be picked up); else one arrow is used, and none means no shot. Power adds 0.5 + 0.5 per
//! level to the arrow's damage, flame sets it alight for 100 ticks. The sound is `adventurebackpack:crossbowshot`.
//!
//! RendererItemClockworkCrossbow draws ModelClockworkCrossbow (a special item renderer here), with the six magazine
//! arrows, and the loaded arrow along the body and the strings straight while `Shot` is 0.

use super::model::{self, Affine};
use super::models;
use crate::core::*;
use mod_api::*;

const TAG_SHOT: &str = "Shot";
const TAG_RELOADING: &str = "Reloading";
const RELOAD_TIME: i32 = 20;

/// `minecraft:custom_data`: Java's stack NBT (`stackTagCompound`).
pub(crate) struct CustomData;
impl Component for CustomData {
    type Value = Compound;
    fn id(&self) -> &str {
        "minecraft:custom_data"
    }
    fn decode(&self, value: &Tag) -> Option<Compound> {
        match value {
            Tag::Compound(c) => Some(c.clone()),
            _ => None,
        }
    }
    fn encode(&self, value: Compound) -> Tag {
        Tag::Compound(value)
    }
}

fn rand_f32() -> f32 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEED: AtomicU64 = AtomicU64::new(0x2545_F491_4F6C_DD1D);
    let mut x = SEED.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    SEED.store(x, Ordering::Relaxed);
    (x >> 40) as f32 / (1u64 << 24) as f32
}

fn data_of(stack: &ItemStack) -> Compound {
    stack.get(&CustomData).unwrap_or_default()
}

fn enchant_level(host: &dyn Host, stack: &ItemStack, id: &str) -> i32 {
    let Some(nbt) = stack.to_nbt(host) else { return 0 };
    let ench = get_compound(&get_compound(&nbt, "components"), "minecraft:enchantments");
    get_int(&ench, id)
}

/// `ItemCrossbow.onItemRightClick`.
pub(crate) fn use_item(host: &mut dyn ServerHost, event: &UseItemEvent<'_>) -> Option<InteractionResult> {
    let stack = event.stack.clone();
    let data = data_of(&stack);
    if get_int(&data, TAG_RELOADING) > 0 {
        return Some(InteractionResult::Consume);
    }
    let player = host.player(event.player)?;
    shoot_arrow(host, player, &stack);
    let mut data = data;
    set(&mut data, TAG_SHOT, Tag::Byte(4));
    set(&mut data, TAG_RELOADING, Tag::Int(RELOAD_TIME));
    let mut out = stack;
    let _ = out.set(&CustomData, data);
    let living = LivingRef::new(player.entity());
    let _ = living.set_hand_item(host, event.hand, Some(out));
    Some(InteractionResult::Consume)
}

/// The first arrow in the player's inventory (`InventoryPlayer.consumeInventoryItem(Items.arrow)`: the main slots in
/// order), as a place.
fn arrow_place(host: &mut dyn ServerHost, player: u128) -> Option<ItemPlace> {
    let arrow = host.item_key(&Identifier::parse("minecraft:arrow").ok()?)?;
    (0..36).map(|slot| ItemPlace::PlayerSlot { player, slot }).find(|p| p.with_stack(host, |v| v.item() == arrow).unwrap_or(false))
}

/// `ItemCrossbow.shootArrow(stack, world, player, 1000)`: full power (f = 1), velocity `3 * 1.5`.
fn shoot_arrow(host: &mut dyn ServerHost, player: PlayerRef, stack: &ItemStack) {
    let uuid = player.uuid();
    let creative = player.is_creative(&*host).unwrap_or(false);
    let infinity = enchant_level(&*host, stack, "minecraft:infinity") > 0;
    let free = creative || infinity;
    let place = if free { None } else { arrow_place(host, uuid) };
    if !free && place.is_none() {
        return;
    }
    let entity = player.entity();
    let (Some(eye), Some([yaw, pitch]), Some(dim)) = (entity.eye_position(&*host), entity.rotation(&*host), player.dimension(&*host)) else {
        return;
    };
    // EntityArrow(world, shooter, 3.0): from the eyes less 0.1, 0.16 to the side, heading with 1.0 inaccuracy.
    let (y, p) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    let start = [eye[0] - y.cos() * 0.16, eye[1] - 0.1, eye[2] - y.sin() * 0.16];
    let dir = [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()];
    let speed = 3.0 * 1.5;
    let noise = || f64::from(rand_f32() - rand_f32()) * 0.007_499_999_832_361_937;
    let motion: Vec<Tag> = dir.iter().map(|d| Tag::Double(((d + noise()) * speed).to_bits())).collect();
    let mut nbt = Compound::new();
    set(&mut nbt, "Motion", Tag::List(motion));
    set(&mut nbt, "Owner", Tag::IntArray(vec![(uuid >> 96) as i32, (uuid >> 64) as i32, (uuid >> 32) as i32, uuid as i32]));
    let power = enchant_level(&*host, stack, "minecraft:power");
    let damage = if power > 0 { 2.0 + f64::from(power) * 0.5 + 0.5 } else { 2.0 };
    set(&mut nbt, "damage", Tag::Double(damage.to_bits()));
    // canBePickedUp = 2 (creative only) when shot for free.
    set(&mut nbt, "pickup", Tag::Byte(if free { 2 } else { 1 }));
    if enchant_level(&*host, stack, "minecraft:flame") > 0 {
        set(&mut nbt, "Fire", Tag::Short(100));
    }
    let Some(level) = host.level(&dim.to_string()) else { return };
    // world.playSoundAtEntity(player, "adventurebackpack:crossbowshot", 0.5, 1 / (rand * 0.4 + 1.2) + 0.5).
    let pitch = 1.0 / (rand_f32() * 0.4 + 1.2) + 0.5;
    if let Some(at) = entity.position(&*host) {
        let _ = level.play_sound(host, "adventurebackpack:crossbowshot", at, SoundSource::Master, 0.5, pitch, None);
    }
    if let Some(place) = place
        && let Some(res) = place.resource(host)
    {
        let _ = host.transaction(|host, tx| match place.extract(host, tx, &res, 1) {
            Ok(1) => Ok(()),
            _ => Err(()),
        });
    }
    let _ = level.summon(host, "minecraft:arrow", start, nbt);
}

/// `ItemCrossbow.onUpdate`: while held (`current`), `Shot` and `Reloading` count down.
pub(crate) fn inventory_tick(host: &mut dyn ServerHost, event: &InventoryTickEvent<'_>) {
    if !event.selected {
        return;
    }
    let place = event.place;
    let Some(data) = place.with_stack(host, |v| v.get(&CustomData)).flatten() else { return };
    let shot = get_byte(&data, TAG_SHOT);
    let reloading = get_int(&data, TAG_RELOADING);
    if shot <= 0 && reloading <= 0 {
        return;
    }
    let mut data = data;
    if shot > 0 {
        set(&mut data, TAG_SHOT, Tag::Byte(shot - 1));
    }
    if reloading > 0 {
        set(&mut data, TAG_RELOADING, Tag::Int(reloading - 1));
    }
    // Both at 0: the keys go (the same to Java's checks), so a held crossbow reads nothing per tick afterwards.
    if get_byte(&data, TAG_SHOT) <= 0 && get_int(&data, TAG_RELOADING) <= 0 {
        data.remove(&key(TAG_SHOT));
        data.remove(&key(TAG_RELOADING));
    }
    let _ = host.transaction(|host, tx| {
        place
            .edit(host, tx, |e| {
                if data.is_empty() {
                    e.remove(&CustomData);
                } else {
                    let _ = e.set(&CustomData, data);
                }
            })
            .map_err(|_| ())
    });
}

// ---- RendererItemClockworkCrossbow

/// Java's GL space in item space: Java's inventory pose (`glRotatef(180, z)`, `glRotatef(180, y)`: a half turn about x),
/// `glScalef(0.7)` and the model's `0.05` scale, centred on the item's middle.
fn gl_space() -> Affine {
    let mut m = model::translate(0.5, 0.5, 0.5);
    m = model::mul(&m, &model::rotate_deg(180.0, [1.0, 0.0, 0.0]));
    model::mul(&m, &model::scale(0.7, 0.7, 0.7))
}

/// Model texels in item space: Java's `f5` of 0.05 inside the GL space.
fn base_pose() -> Affine {
    model::mul(&gl_space(), &model::scale(0.05, 0.05, 0.05))
}

pub(crate) struct CrossbowRenderer {
    /// With the strings drawn back (`Shot` > 0): their constructor angles.
    shot: SpecialModelGeometry,
    /// At rest (`renderNormal`): the strings straight.
    normal: SpecialModelGeometry,
}

fn geometry(bake: &dyn SpecialModelBakeContext, shot: bool) -> Result<SpecialModelGeometry, String> {
    let sprite = "adventurebackpack:item/clockwork_crossbow_model";
    let mut root = model::bake(models::CROSSBOW, 64, 64);
    if !shot {
        // renderNormal: stringLeft (π/2, 0, 0), stringRight (-π/2, 0, 0).
        let half = std::f32::consts::FRAC_PI_2;
        for (path, x) in [(["leftArc1", "leftArc2", "leftArc3", "stringLeft"], half), (["rightArc1", "rightArc2", "rightArc3", "stringRight"], -half)] {
            let mut p = Some(&mut root);
            for name in path {
                p = p.and_then(|q| q.get_child_mut(name));
            }
            if let Some(s) = p {
                s.set_rotation(x, 0.0, 0.0);
            }
        }
    }
    let m = base_pose();
    let mut quads = Vec::new();
    model::flatten_named(&root, models::CROSSBOW_ORDER, &m, sprite, &[], &mut quads);
    // handle.render(1 / 18f): the same part at 16/18 of the model's scale.
    let handle = model::bake(models::CROSSBOW_HANDLE, 64, 64);
    let hm = model::mul(&m, &model::scale(16.0 / 18.0, 16.0 / 18.0, 16.0 / 18.0));
    model::flatten_named(&handle, &["handle"], &hm, sprite, &[], &mut quads);
    bake.bake_geometry(&quads)
}

impl SpecialModelRenderer for CrossbowRenderer {
    /// Whether the strings are drawn back (`Shot` > 0), and the arrow item for the drawn arrows.
    type Argument = (bool, Option<ItemKey>);

    fn extract_argument(&self, host: &dyn ClientHost, stack: &SpecialModelStack<'_>, _context: &SpecialModelContext) -> (bool, Option<ItemKey>) {
        let shot = stack.get(&CustomData).is_some_and(|c| get_byte(&c, TAG_SHOT) > 0);
        static ARROW: std::sync::OnceLock<Option<ItemKey>> = std::sync::OnceLock::new();
        (shot, *ARROW.get_or_init(|| item_key_of(host, "minecraft:arrow").ok()))
    }

    fn submit(&self, arg: &(bool, Option<ItemKey>), _context: &SpecialModelContext, collector: &mut SpecialModelCollector<'_>) -> Result<(), String> {
        let shot = &arg.0;
        let geo = if *shot { &self.shot } else { &self.normal };
        collector.submit_model(geo, SpecialModelTints::Untinted, SpecialModelSubmitOptions::default())?;
        let Some(arrow) = arg.1.and_then(|k| ItemStack::new(k, 1)) else { return Ok(()) };
        let g = gl_space();
        // RendererStack's item, as `Thing.render` draws it: scale 0.9, a 45 degree turn about z, then the item as a
        // dropped item draws (the ground display here).
        let thing = |a: Affine| model::mul(&model::mul(&a, &model::scale(0.9, 0.9, 0.9)), &model::rotate_deg(45.0, [0.0, 0.0, 1.0]));
        // The magazine's six arrows: each anchor's rotation point (0.05 a texel), offset (-.25 | -.75, .1, -.2),
        // turned -90 about x.
        for anchor in models::CROSSBOW_ARROWS {
            for dx in [-0.25f32, -0.75] {
                let mut a = model::mul(&g, &model::translate(dx, 0.1, -0.2));
                a = model::mul(&a, &model::translate(anchor[0] * 0.05, anchor[1] * 0.05, anchor[2] * 0.05));
                a = model::mul(&a, &model::rotate_deg(-90.0, [1.0, 0.0, 0.0]));
                collector.with_pose(model::pose(&thing(a)), |c| c.submit_stack(&arrow, ItemDisplayContext::Ground))?;
            }
        }
        if !*shot {
            // renderNormal: the loaded arrow along the body, glScalef(1, 1, 2), offset (0, 0, -.2), angles (-90, 0, 90).
            let mut a = model::mul(&g, &model::scale(1.0, 1.0, 2.0));
            a = model::mul(&a, &model::translate(0.0, 0.0, -0.2));
            a = model::mul(&a, &model::rotate_deg(90.0, [0.0, 0.0, 1.0]));
            a = model::mul(&a, &model::rotate_deg(-90.0, [1.0, 0.0, 0.0]));
            collector.with_pose(model::pose(&thing(a)), |c| c.submit_stack(&arrow, ItemDisplayContext::Ground))?;
        }
        Ok(())
    }
}

fn item_key_of(host: &dyn ClientHost, id: &str) -> Result<ItemKey, String> {
    Identifier::parse(id).ok().and_then(|i| host.item_key(&i)).ok_or_else(|| format!("no item {id}"))
}

pub(crate) fn special_factory() -> SpecialModelFactory {
    SpecialModelFactory::new(
        |_fields| Ok(()),
        |(), bake| Ok(CrossbowRenderer { shot: geometry(bake, true)?, normal: geometry(bake, false)? }),
    )
}
