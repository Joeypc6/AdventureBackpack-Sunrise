//! The worn wearable on a player's back: RenderHandler.playerSpecialsRendering → RendererWearableEquipped.render →
//! `IBackWearableItem.getWearableModel(stack).render(...)` (ModelBackpackArmor, ModelCopterPack, ModelCoalJetpack),
//! drawn by an entity layer on both player models, in the posed body's frame so it follows sneaking and the body's
//! turn as Java copies `bipedBody.rotateAngle*` into the model.
//!
//! Cost: a frame reads the synced worn-stack compound (`adventurebackpack:wearable`) borrowed from the render
//! state and compares the handful of tags the drawing depends on with the cached ones (no allocation); when one
//! changed, the compound is copied once and decoded (tool stacks, fluids) on the next client tick, where a host
//! can resolve ids. The layer draws only from the cache.

use super::models::{self, BackpackParts, COPTER_AXIS_PIVOT};
use super::*;
use crate::core::{self as c, BASIC_TANK_CAPACITY, TOOL_LOWER, TOOL_UPPER};
use crate::wearing::{WearableKind, kind_of_id};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// `ConfigHandler.enableBackRendering` and `enableToolsRender` (Java defaults: on).
const ENABLE_BACK_RENDERING: bool = true;
const ENABLE_TOOLS_RENDER: bool = true;

/// Client ticks counted by `client_tick`, to drop cache entries of players no longer drawn.
static TICK: AtomicU64 = AtomicU64::new(0);

/// The tags of the worn compound the drawing depends on, as last seen.
#[derive(Default)]
struct Sig {
    id: Option<Tag>,
    skin: Option<Tag>,
    left: Option<Tag>,
    right: Option<Tag>,
    fuel: Option<Tag>,
    water: Option<Tag>,
    status: Option<Tag>,
    burning: bool,
    tool_upper: Option<Tag>,
    tool_lower: Option<Tag>,
}

/// Borrowed views of the same tags in the current compound.
struct SigView<'a> {
    id: Option<&'a Tag>,
    skin: Option<&'a Tag>,
    left: Option<&'a Tag>,
    right: Option<&'a Tag>,
    fuel: Option<&'a Tag>,
    water: Option<&'a Tag>,
    status: Option<&'a Tag>,
    burning: bool,
    tool_upper: Option<&'a Tag>,
    tool_lower: Option<&'a Tag>,
}

/// The `wearable_data` compound of a saved stack compound, borrowed.
fn data_of(nbt: &Compound) -> Option<&Compound> {
    cget_compound(cget_compound(nbt, "components")?, c::COMP_WEARABLE)
}

/// The inventory entries in the tool slots (`Constants.TOOL_UPPER` / `TOOL_LOWER`), borrowed.
fn tool_entries(data: &Compound) -> (Option<&Tag>, Option<&Tag>) {
    let (mut up, mut low) = (None, None);
    if let Some(Tag::List(list)) = cget(data, c::TAG_INVENTORY) {
        for t in list {
            if let Tag::Compound(e) = t {
                let slot = tag_int(cget(e, c::TAG_SLOT));
                if slot == TOOL_UPPER as i32 {
                    up = Some(t);
                } else if slot == TOOL_LOWER as i32 {
                    low = Some(t);
                }
            }
        }
    }
    (up, low)
}

fn view(nbt: &Compound) -> SigView<'_> {
    let data = data_of(nbt);
    let get = |k: &str| data.and_then(|d| cget(d, k));
    let (tool_upper, tool_lower) = data.map(tool_entries).unwrap_or((None, None));
    SigView {
        id: cget(nbt, "id"),
        skin: get(c::TAG_TYPE),
        left: get(c::TAG_LEFT_TANK),
        right: get(c::TAG_RIGHT_TANK),
        fuel: get(c::copter::TAG_FUEL_TANK),
        water: get(c::jetpack::TAG_WATER_TANK),
        status: get(c::copter::TAG_STATUS),
        burning: tag_int(get("burnTicks")) > 0,
        tool_upper,
        tool_lower,
    }
}

impl Sig {
    fn matches(&self, v: &SigView<'_>) -> bool {
        self.burning == v.burning
            && self.id.as_ref() == v.id
            && self.skin.as_ref() == v.skin
            && self.left.as_ref() == v.left
            && self.right.as_ref() == v.right
            && self.fuel.as_ref() == v.fuel
            && self.water.as_ref() == v.water
            && self.status.as_ref() == v.status
            && self.tool_upper.as_ref() == v.tool_upper
            && self.tool_lower.as_ref() == v.tool_lower
    }
    fn of(v: &SigView<'_>) -> Self {
        Self {
            id: v.id.cloned(),
            skin: v.skin.cloned(),
            left: v.left.cloned(),
            right: v.right.cloned(),
            fuel: v.fuel.cloned(),
            water: v.water.cloned(),
            status: v.status.cloned(),
            burning: v.burning,
            tool_upper: v.tool_upper.cloned(),
            tool_lower: v.tool_lower.cloned(),
        }
    }
}

/// What a player wears, decoded for drawing.
enum Shown {
    Backpack { skin: Skin, left: Option<ShownTank>, right: Option<ShownTank>, tools: [Option<ItemStack>; 2] },
    Copter { on: bool, hover: bool, fuel: Option<ShownTank> },
    Jetpack { burning: bool, water: Option<ShownTank> },
}

#[derive(Default)]
struct Entry {
    sig: Sig,
    shown: Option<Shown>,
    /// The compound to decode on the next client tick.
    pending: Option<Compound>,
    seen: u64,
    last_y: f64,
    /// The copter's axis angle, in degrees, and the animation time it was last turned at.
    axis_deg: f32,
    axis_time: f64,
}

fn cache() -> &'static Mutex<HashMap<u32, Entry>> {
    static C: OnceLock<Mutex<HashMap<u32, Entry>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Decodes a worn compound into what to draw (needs a host to resolve the stacks and fluids).
fn decode(host: &dyn Host, nbt: &Compound) -> Option<Shown> {
    let id = match cget(nbt, "id") {
        Some(Tag::String(s)) => s.to_string_lossy(),
        _ => return None,
    };
    let empty = Compound::new();
    let data = data_of(nbt).unwrap_or(&empty);
    match kind_of_id(&id)? {
        WearableKind::Backpack => {
            let meta = tag_int(cget(data, c::TAG_TYPE)) as u8;
            let tools = if ENABLE_TOOLS_RENDER {
                let (up, low) = tool_entries(data);
                let stack = |t: Option<&Tag>| match t {
                    Some(Tag::Compound(e)) => {
                        let mut e = e.clone();
                        e.remove(&c::key(c::TAG_SLOT));
                        ItemStack::from_nbt(host, &e)
                    }
                    _ => None,
                };
                [stack(up), stack(low)]
            } else {
                [None, None]
            };
            Some(Shown::Backpack {
                skin: skin_of_meta(meta),
                left: shown_tank(host, data, c::TAG_LEFT_TANK, BASIC_TANK_CAPACITY),
                right: shown_tank(host, data, c::TAG_RIGHT_TANK, BASIC_TANK_CAPACITY),
                tools,
            })
        }
        WearableKind::Copter => {
            let status = tag_int(cget(data, c::copter::TAG_STATUS));
            Some(Shown::Copter {
                on: status != 0,
                hover: status == 2,
                fuel: shown_tank(host, data, c::copter::TAG_FUEL_TANK, c::copter::FUEL_CAPACITY),
            })
        }
        WearableKind::Jetpack => Some(Shown::Jetpack {
            burning: tag_int(cget(data, "burnTicks")) > 0,
            water: shown_tank(host, data, c::jetpack::TAG_WATER_TANK, c::jetpack::WATER_CAPACITY),
        }),
    }
}

/// From `client_tick_post`: decodes what changed since the last tick and forgets players not drawn for 30 s.
pub(crate) fn client_tick(host: &dyn Host) {
    let now = TICK.fetch_add(1, Ordering::Relaxed) + 1;
    let mut cache = cache().lock().unwrap_or_else(|e| e.into_inner());
    if cache.is_empty() {
        return;
    }
    cache.retain(|_, e| now.saturating_sub(e.seen) < 600);
    for e in cache.values_mut() {
        if let Some(nbt) = e.pending.take() {
            e.shown = decode(host, &nbt);
        }
    }
}

/// The layer on both player models.
pub(crate) struct WornLayer;

/// Moves `draw` from the layer's frame (feet, +y up, +z forward, blocks) into the player model's frame (texels'
/// y down, front towards -z) as `LivingEntityRenderer` does (`scale(-1, -1, 1)` after its turn, the player's
/// 0.9375, `translate(0, -1.501, 0)`), then into the posed body part's frame.
fn enter_body(draw: &mut dyn BlockEntityDrawContext, model: &dyn FrameModel) -> bool {
    let Some(body) = model.part("body") else { return false };
    if !body.visible {
        return false;
    }
    // The body's chain of parts, root first.
    let mut chain = [0usize; 16];
    let mut n = 0;
    let mut at = Some(body.index);
    while let Some(i) = at {
        if n == chain.len() {
            return false;
        }
        chain[n] = i;
        n += 1;
        at = model.part_at(i).and_then(|p| p.parent);
    }
    draw.scale([1.0, -1.0, -1.0]);
    draw.scale([0.9375, 0.9375, 0.9375]);
    draw.translate([0.0, -1.501, 0.0]);
    for &i in chain[..n].iter().rev() {
        if let Some(p) = model.part_at(i) {
            apply_pose(draw, p.local_pose);
        }
    }
    true
}

/// A top-level part as Java's `ModelRenderer.render(scale)` draws it: moved by its `offset` (blocks), at `scale`
/// texels per sixteenth.
fn draw_part(draw: &mut dyn BlockEntityDrawContext, part: &ModelPart, offset: [f32; 3], scale: f32, sprite: &str) {
    draw.push();
    draw.translate(offset);
    if scale != 1.0 {
        draw.scale([scale, scale, scale]);
    }
    draw.model_part(part, sprite, 0xFF_FFFF);
    draw.pop();
}

/// ModelBackpackArmor.renderBackpack: the body parts at 0.9 scale, offset (0, 0.2, 0.4); the tools (RendererStack)
/// in mainBody; the two tanks' fluids.
fn draw_backpack(
    draw: &mut dyn BlockEntityDrawContext,
    parts: &BackpackParts,
    skin: Skin,
    left: Option<&ShownTank>,
    right: Option<&ShownTank>,
    tools: &[Option<ItemStack>; 2],
) {
    const OFF: [f32; 3] = [0.0, 0.2, 0.4];
    const S: f32 = 0.9;
    let sprite = skin_sprite(skin);
    let ty = skin_type(skin).id;
    // Quartz, slime and snow are blended in Java (GL_BLEND); `model_part` draws cutout (GAPS.md).
    draw_part(draw, &parts.main_body, OFF, S, sprite);
    draw_part(draw, &parts.tank_left, OFF, S, sprite);
    draw_part(draw, &parts.tank_right, OFF, S, sprite);
    draw_part(draw, &parts.bed, OFF, S, sprite);
    if ty == "pig" || ty == "horse" {
        draw_part(draw, &parts.pig_nose, OFF, S, sprite);
    }
    if ty == "villager" || ty == "iron_golem" {
        draw_part(draw, &parts.villager_nose, OFF, S, sprite);
    }
    if ty == "ocelot" {
        draw_part(draw, &parts.ocelot_nose, OFF, S, sprite);
    }
    // RendererStack (children of mainBody): lowerTool at rotation point (-.5, .1, .3) and offset (-.28, .8, -.1),
    // 0.8 big, turned -90 about y; upperTool at offset (0, .04, .25), 0.9 big; then turned about z by
    // `getToolRotationAngle` (-225 lower, 45 upper) and drawn as a dropped item.
    let unit = S / 16.0;
    for (i, stack) in tools.iter().enumerate() {
        let Some(stack) = stack else { continue };
        let lower = i == 1;
        draw.push();
        draw.translate(OFF);
        if lower {
            draw.translate([-0.28, 0.8, -0.1]);
            draw.translate([-0.5 * unit, 0.1 * unit, 0.3 * unit]);
            draw.scale([0.8, 0.8, 0.8]);
            draw.rotate_about([0.0, 1.0, 0.0], -90.0, [0.0; 3]);
            draw.rotate_about([0.0, 0.0, 1.0], -225.0, [0.0; 3]);
        } else {
            draw.translate([0.0, 0.04, 0.25]);
            draw.scale([0.9, 0.9, 0.9]);
            draw.rotate_about([0.0, 0.0, 1.0], 45.0, [0.0; 3]);
        }
        draw.item(stack, ItemDisplayContext::Ground, None, i as i32);
        draw.pop();
    }
    // renderFluidInTank, after glTranslatef(0, 0.2, 0.3): left at (0.33, 0.17, 0.29), right at (-0.49, ...),
    // each 0.17 x 0.5 x 0.17, filled from the bottom.
    if let Some(t) = left {
        fluid_cuboid(draw, &t.stack, t.fill, [0.33, 0.50], 0.67, 0.17, [0.29, 0.46]);
    }
    if let Some(t) = right {
        fluid_cuboid(draw, &t.stack, t.fill, [-0.49, -0.32], 0.67, 0.17, [0.29, 0.46]);
    }
}

impl EntityRenderLayer for WornLayer {
    fn submit(
        &self,
        entity: &EntityRenderState,
        model: Option<&dyn FrameModel>,
        draw: &mut dyn BlockEntityDrawContext,
        _stock: &mut dyn StockLayerDraw,
    ) -> Result<(), String> {
        if !ENABLE_BACK_RENDERING {
            return Ok(());
        }
        let (Some(att), Some(model)) = (entity.attachments.as_ref(), model) else { return Ok(()) };
        let Some(key) = c::wearable_key() else { return Ok(()) };
        let Ok(Some(nbt)) = att.get(&key) else { return Ok(()) };
        if nbt.is_empty() {
            return Ok(());
        }
        let mut cache = cache().lock().unwrap_or_else(|e| e.into_inner());
        let e = cache.entry(entity.id).or_default();
        e.seen = TICK.load(Ordering::Relaxed);
        let v = view(nbt);
        if !e.sig.matches(&v) {
            e.sig = Sig::of(&v);
            e.pending = Some(nbt.clone());
        }
        let dy = entity.position[1] - e.last_y;
        e.last_y = entity.position[1];
        let Some(shown) = e.shown.as_ref() else { return Ok(()) };

        draw.push();
        if !enter_body(draw, model) {
            draw.pop();
            return Ok(());
        }
        match shown {
            Shown::Backpack { skin, left, right, tools } => {
                draw_backpack(draw, models::worn_backpack(), *skin, left.as_ref(), right.as_ref(), tools);
            }
            Shown::Copter { on, hover, fuel } => {
                // ModelCopterPack.renderCopterPack: Base offset (0, 0, 0.1); Axis shown and turning while on, 16
                // degrees a frame on the ground or sneaking, 36 rising, 28 otherwise (here per 1/60 s).
                let parts = models::copter();
                draw_part(draw, &parts.base, [0.0, 0.0, 0.1], 1.0, COPTER_TEXTURE);
                if *on {
                    let crouching = entity.living.as_ref().is_some_and(|l| l.pose == Pose::Crouching);
                    let per_frame = if crouching {
                        16.0
                    } else if dy > 1e-3 {
                        36.0
                    } else if dy < -1e-3 || *hover {
                        28.0
                    } else {
                        16.0
                    };
                    let now = draw.animation_time();
                    let elapsed = (now - e.axis_time).clamp(0.0, 20.0) as f32;
                    e.axis_time = now;
                    // A tick is 3 frames at 60 fps.
                    e.axis_deg = (e.axis_deg + per_frame * 3.0 * elapsed) % 360.0;
                    draw.push();
                    draw.translate([COPTER_AXIS_PIVOT[0] / 16.0, COPTER_AXIS_PIVOT[1] / 16.0, COPTER_AXIS_PIVOT[2] / 16.0]);
                    draw.rotate_about([0.0, 1.0, 0.0], e.axis_deg, [0.0; 3]);
                    draw.model_part(&parts.axis, COPTER_TEXTURE, 0xFF_FFFF);
                    draw.pop();
                }
                if let Some(t) = fuel {
                    // renderFluidInTank(fuel, (0, .25, 0)..(.25, 0, .25), offset (0, 1/16, 0), TankTop at (1, 0, 3)).
                    fluid_cuboid(draw, &t.stack, t.fill, [0.1, 0.35], 0.3125, 0.0625, [0.3, 0.55]);
                }
            }
            Shown::Jetpack { burning, water } => {
                // ModelCoalJetpack.renderCoalJetpack: every body part offset (0, 0, 0.08).
                let parts = models::jetpack();
                const OFF: [f32; 3] = [0.0, 0.0, 0.08];
                for p in &parts.always {
                    draw_part(draw, p, OFF, 1.0, JETPACK_TEXTURE);
                }
                let fire = if *burning { &parts.fire_box_lit } else { &parts.fire_box };
                draw_part(draw, fire, OFF, 1.0, JETPACK_TEXTURE);
                if let Some(t) = water {
                    // renderFluidInTank(water, (0, .5, 0)..(.155, 0, .135), offset (.18, 1/16, -.045), tankTop at (-4, 0, 3)).
                    fluid_cuboid(draw, &t.stack, t.fill, [-0.22, -0.065], 0.5625, 0.0625, [0.255, 0.39]);
                }
            }
        }
        draw.pop();
        Ok(())
    }
}

/// `register_entity_layers`: the worn layer on both player models (asked on every resource load).
pub(crate) fn register_layers(event: &mut RegisterEntityLayersEvent<'_>) {
    let layer: Arc<dyn EntityRenderLayer> = Arc::new(WornLayer);
    for target in [LayerTarget::Player(PlayerModel::Wide), LayerTarget::Player(PlayerModel::Slim)] {
        if let Err(e) = event.layers.add(target, layer.clone()) {
            eprintln!("[adventurebackpack] worn layer refused: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signature_sees_changes() {
        let mut data = Compound::new();
        c::set(&mut data, c::TAG_TYPE, Tag::Byte(3));
        let mut comps = Compound::new();
        c::set(&mut comps, c::COMP_WEARABLE, Tag::Compound(data.clone()));
        let mut nbt = Compound::new();
        c::set(&mut nbt, "id", Tag::String(JavaString::from(c::BACKPACK)));
        c::set(&mut nbt, "components", Tag::Compound(comps));
        let sig = Sig::of(&view(&nbt));
        assert!(sig.matches(&view(&nbt)));
        assert!(tag_is_str(view(&nbt).id, c::BACKPACK));
        let mut other = nbt.clone();
        let mut data2 = data;
        c::set(&mut data2, c::TAG_TYPE, Tag::Byte(4));
        let mut comps2 = Compound::new();
        c::set(&mut comps2, c::COMP_WEARABLE, Tag::Compound(data2));
        c::set(&mut other, "components", Tag::Compound(comps2));
        assert!(!sig.matches(&view(&other)));
    }
}
