//! ArmorAB: the Adventurer's Fedora (ItemAdventureHat, drawn with ModelAdventureHat on the head and as the 3D hat in
//! every item view, RendererItemAdventureHat), suit and pants (vanilla biped armour with their own textures), and the
//! Piston Boots (ItemPistonBoots):
//! - step assist (PlayerEventHandler.tickPlayer, stepHeight 1.001) and the 0.3 jump boost (onPlayerJump,
//!   pistonBootsJumpHeight / 10) are the boots' attribute modifiers (data);
//! - onArmorTick: speed I for a tick while sprinting (pistonBootsSprintBoost 1);
//! - onFall: no fall handling for falls under 8 blocks while worn.

use super::model::{self, Affine};
use super::models;
use crate::core::*;
use mod_api::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// ConfigHandler.pistonBootsSprintBoost (default 1: Speed I).
const SPRINT_BOOST: i32 = 1;
/// The feet slot's `inventory_tick` number.
const FEET_SLOT: i32 = 100;

/// Server entity ids wearing the boots, with the tick count they were last seen (`inventory_tick` of the feet slot):
/// `living_fall` hears only an entity id and a loop context.
static WEARERS: Mutex<Option<HashMap<u32, u64>>> = Mutex::new(None);
/// The hat's item key, kept at registration (`register_items`).
static ITEM: std::sync::OnceLock<ItemKey> = std::sync::OnceLock::new();
static TICKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn register(r: &mut dyn Registrar) {
    let _ = ITEM.set(r.item_key(ADVENTURE_HAT));
}

/// Called once per server tick (`server_tick`): the clock `WEARERS` is aged by.
pub(crate) fn server_tick() {
    TICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// ItemPistonBoots.onArmorTick, from the boots' `inventory_tick` in the feet slot.
pub(crate) fn boots_tick(host: &mut dyn ServerHost, event: &InventoryTickEvent<'_>) {
    let ItemPlace::PlayerSlot { player, slot } = *event.place else { return };
    if slot != FEET_SLOT {
        return;
    }
    let Some(p) = host.player(player) else { return };
    let entity = p.entity();
    let now = TICKS.load(std::sync::atomic::Ordering::Relaxed);
    WEARERS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(entity.id(), now);
    if SPRINT_BOOST != 0
        && entity.is_sprinting(&*host) == Some(true)
        && let Some(speed) = host.effect_key("minecraft:speed")
    {
        let _ = LivingRef::new(p.entity()).add_effect(host, &ActiveEffect::new(speed, 1, SPRINT_BOOST - 1, false, true, true));
    }
}

/// PlayerEventHandler.onFall: a player in Piston Boots takes no fall under 8 blocks.
pub(crate) fn living_fall(event: &mut LivingFallEvent<'_>) {
    if event.kind != "minecraft:player" || event.distance >= 8.0 {
        return;
    }
    let now = TICKS.load(std::sync::atomic::Ordering::Relaxed);
    let mut g = WEARERS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(map) = g.as_mut() else { return };
    if let Some(seen) = map.get(&event.entity).copied() {
        if now.saturating_sub(seen) <= 2 {
            event.cancelled = true;
        } else {
            map.remove(&event.entity);
        }
    }
}

// ---- ModelAdventureHat

/// The hat as a humanoid tree: the seven biped parts, empty, with the hat's boxes under `head`.
fn hat_tree() -> ModelPart {
    let mut mesh = MeshDefinition::new();
    let root = mesh.root();
    let head = mesh.add_or_replace_child(root, "head", CubeListBuilder::create(), PartPose::ZERO);
    for p in models::HAT {
        let cubes = CubeListBuilder::create().tex_offs(p.tex.0, p.tex.1).add_box_mirrored(p.origin, p.size, p.mirror);
        mesh.add_or_replace_child(head, p.name, cubes, PartPose::offset(p.pivot[0], p.pivot[1], p.pivot[2]));
    }
    for (name, pose) in [
        ("hat", PartPose::ZERO),
        ("body", PartPose::ZERO),
        ("right_arm", PartPose::offset(-5.0, 2.0, 0.0)),
        ("left_arm", PartPose::offset(5.0, 2.0, 0.0)),
        ("right_leg", PartPose::offset(-1.9, 12.0, 0.0)),
        ("left_leg", PartPose::offset(1.9, 12.0, 0.0)),
    ] {
        mesh.add_or_replace_child(root, name, CubeListBuilder::create(), pose);
    }
    LayerDefinition::create(mesh, 64, 32).bake_root()
}

struct HatLayers {
    model: ArmorModelRef,
}

impl ClientItemExtensions for HatLayers {
    fn armor_layer_model(
        &self,
        _host: &dyn ClientHost,
        _stack: &ItemStackView<'_>,
        _layer_type: EquipmentLayerType,
        _layer: &EquipmentLayer<'_>,
        _index: u32,
    ) -> ArmorModelRef {
        self.model
    }
}

/// `ItemAdventureHat.getArmorModel`: ModelAdventureHat for the worn hat.
pub(crate) fn register_client_item_extensions(event: &mut RegisterClientItemExtensionsEvent<'_>) {
    let Some(item) = ITEM.get().copied() else { return };
    match event.extensions.register_model("adventurebackpack:adventure_hat", &hat_tree()) {
        Ok(model) => {
            if let Err(e) = event.extensions.client_item_extensions(item, Arc::new(HatLayers { model })) {
                eprintln!("[adventurebackpack] hat model refused: {e}");
            }
        }
        Err(e) => eprintln!("[adventurebackpack] hat model refused: {e}"),
    }
}

/// RendererItemAdventureHat's inventory pose: half a turn about x (`glRotatef(180, z)` then `(180, y)`), scale 1.5
/// and the model's 0.05, the hat's middle (texel y -9.25) at the item's middle.
fn hat_pose() -> Affine {
    let mut m = model::translate(0.5, 0.5, 0.5);
    m = model::mul(&m, &model::rotate_deg(180.0, [1.0, 0.0, 0.0]));
    m = model::mul(&m, &model::scale(0.075, 0.075, 0.075));
    model::mul(&m, &model::translate(0.0, 9.25, 0.0))
}

pub(crate) struct HatRenderer {
    geometry: SpecialModelGeometry,
}

impl SpecialModelRenderer for HatRenderer {
    type Argument = ();
    fn extract_argument(&self, _host: &dyn ClientHost, _stack: &SpecialModelStack<'_>, _context: &SpecialModelContext) {}
    fn submit(&self, _: &(), _context: &SpecialModelContext, collector: &mut SpecialModelCollector<'_>) -> Result<(), String> {
        collector.submit_model(&self.geometry, SpecialModelTints::Untinted, SpecialModelSubmitOptions::default())
    }
}

pub(crate) fn hat_factory() -> SpecialModelFactory {
    SpecialModelFactory::new(
        |_fields| Ok(()),
        |(), bake| {
            let root = model::bake(models::HAT, 64, 32);
            let names: Vec<&str> = models::HAT.iter().map(|p| p.name).collect();
            let mut quads = Vec::new();
            model::flatten_named(&root, &names, &hat_pose(), "adventurebackpack:item/adventure_hat_model", &[], &mut quads);
            Ok(HatRenderer { geometry: bake.bake_geometry(&quads)? })
        },
    )
}
