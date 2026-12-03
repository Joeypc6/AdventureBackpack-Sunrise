//! The model geometry, as Java's `ModelRenderer` trees build it (client/models): ModelBackpackArmor (worn),
//! ModelBackpackBlock (placed, and the item), ModelCopterPack, ModelCoalJetpack. Each is a [`LayerDefinition`]
//! (registered as an entity model layer in `register_layer_definitions`) and baked once into the parts the
//! renderers draw. 1.7.10's `ModelRenderer(model, u, v)` + `setRotationPoint` + `addBox` map to a part with
//! `tex_offs(u, v)`, its pose at the rotation point and its box; children keep their place in the tree.

use mod_api::*;
use std::sync::OnceLock;

pub(crate) const LAYER_BACKPACK: &str = "adventurebackpack:backpack#main";
pub(crate) const LAYER_BACKPACK_BLOCK: &str = "adventurebackpack:backpack_block#main";
pub(crate) const LAYER_COPTER: &str = "adventurebackpack:copter_pack#main";
pub(crate) const LAYER_JETPACK: &str = "adventurebackpack:coal_jetpack#main";

/// One `ModelRenderer` with one box: a child of `parent` named `name`.
#[allow(clippy::too_many_arguments)]
fn part(
    mesh: &mut MeshDefinition,
    parent: PartId,
    name: &str,
    tex: [i32; 2],
    pivot: [f32; 3],
    origin: [f32; 3],
    size: [f32; 3],
    rot: [f32; 3],
    grow: f32,
) -> PartId {
    let cubes = CubeListBuilder::create().tex_offs(tex[0], tex[1]).add_box_with(origin, size, CubeDeformation::new(grow));
    mesh.add_or_replace_child(
        parent,
        name,
        cubes,
        PartPose::offset_and_rotation(pivot[0], pivot[1], pivot[2], rot[0], rot[1], rot[2]),
    )
}

/// A part with one box and no rotation.
fn simple(mesh: &mut MeshDefinition, parent: PartId, name: &str, tex: [i32; 2], pivot: [f32; 3], origin: [f32; 3], size: [f32; 3]) -> PartId {
    part(mesh, parent, name, tex, pivot, origin, size, [0.0; 3], 0.0)
}

/// ModelBackpackArmor / ModelBackpackBlock (the same backpack; the worn one's tanks sit a texel higher:
/// `tankLeftTop.setRotationPoint(5, -1, -2.5)` against the block's `(5, 0, -2.5)`). The lamp and kitchen parts of
/// ModelBackpackBlock are never drawn in Java and are left out.
pub(crate) fn backpack_layer(tank_y: f32) -> LayerDefinition {
    let mut m = MeshDefinition::new();
    let root = m.root();
    // Main backpack
    let main = simple(&mut m, root, "main_body", [0, 9], [0.0, 0.0, 0.0], [-5.0, 0.0, -3.0], [10.0, 9.0, 5.0]);
    simple(&mut m, main, "left_strap", [21, 24], [3.0, 0.0, -3.0], [0.0, 0.0, -1.0], [1.0, 8.0, 1.0]);
    simple(&mut m, main, "right_strap", [26, 24], [-4.0, 0.0, -3.0], [0.0, 0.0, -1.0], [1.0, 8.0, 1.0]);
    simple(&mut m, main, "top", [0, 0], [0.0, 0.0, -3.0], [-5.0, -3.0, 0.0], [10.0, 3.0, 5.0]);
    simple(&mut m, main, "bottom", [0, 34], [-5.0, 9.0, -3.0], [0.0, 0.0, 0.0], [10.0, 1.0, 4.0]);
    simple(&mut m, main, "pocket_face", [0, 24], [0.0, 6.9, 2.0], [-4.0, -6.0, 0.0], [8.0, 6.0, 2.0]);
    // Left tank
    let lt = simple(&mut m, root, "tank_left_top", [0, 40], [5.0, tank_y, -2.5], [0.0; 3], [4.0, 1.0, 4.0]);
    let lb = simple(&mut m, lt, "tank_left_bottom", [0, 46], [0.0, 9.0, 0.0], [0.0; 3], [4.0, 1.0, 4.0]);
    simple(&mut m, lb, "tank_left_wall1", [0, 52], [3.0, -8.0, 0.0], [0.0; 3], [1.0, 8.0, 1.0]);
    simple(&mut m, lb, "tank_left_wall2", [5, 52], [0.0, -8.0, 0.0], [0.0; 3], [1.0, 8.0, 1.0]);
    simple(&mut m, lb, "tank_left_wall3", [10, 52], [0.0, -8.0, 3.0], [0.0; 3], [1.0, 8.0, 1.0]);
    simple(&mut m, lb, "tank_left_wall4", [15, 52], [3.0, -8.0, 3.0], [0.0; 3], [1.0, 8.0, 1.0]);
    // Right tank
    let rt = simple(&mut m, root, "tank_right_top", [17, 40], [-9.0, tank_y, -2.5], [0.0; 3], [4.0, 1.0, 4.0]);
    let rb = simple(&mut m, rt, "tank_right_bottom", [17, 46], [0.0, 9.0, 0.0], [0.0; 3], [4.0, 1.0, 4.0]);
    simple(&mut m, rb, "tank_right_wall1", [22, 52], [3.0, -8.0, 3.0], [0.0; 3], [1.0, 8.0, 1.0]);
    simple(&mut m, rb, "tank_right_wall2", [27, 52], [3.0, -8.0, 0.0], [0.0; 3], [1.0, 8.0, 1.0]);
    simple(&mut m, rb, "tank_right_wall3", [32, 52], [0.0, -8.0, 3.0], [0.0; 3], [1.0, 8.0, 1.0]);
    simple(&mut m, rb, "tank_right_wall4", [37, 52], [0.0, -8.0, 0.0], [0.0; 3], [1.0, 8.0, 1.0]);
    // Bed (the rolled sleeping bag)
    let bed = simple(&mut m, root, "bed", [31, 0], [-7.0, 7.0, 2.0], [0.0; 3], [14.0, 2.0, 2.0]);
    simple(&mut m, bed, "bed_strap_right_top", [40, 5], [2.0, -1.0, 0.0], [0.0; 3], [1.0, 1.0, 3.0]);
    simple(&mut m, bed, "bed_strap_right_mid", [38, 10], [2.0, 0.0, 2.0], [0.0; 3], [2.0, 3.0, 1.0]);
    simple(&mut m, bed, "bed_strap_right_bottom", [42, 15], [2.0, 2.0, -1.0], [0.0; 3], [2.0, 1.0, 3.0]);
    simple(&mut m, bed, "bed_strap_left_top", [31, 5], [11.0, -1.0, 0.0], [0.0; 3], [1.0, 1.0, 3.0]);
    simple(&mut m, bed, "bed_strap_left_mid", [31, 10], [10.0, 0.0, 2.0], [0.0; 3], [2.0, 3.0, 1.0]);
    simple(&mut m, bed, "bed_strap_left_bottom", [31, 15], [10.0, 2.0, -1.0], [0.0; 3], [2.0, 1.0, 3.0]);
    // Noses
    simple(&mut m, root, "villager_nose", [64, 0], [-1.0, 4.0, 4.0], [0.0; 3], [2.0, 4.0, 2.0]);
    simple(&mut m, root, "ocelot_nose", [74, 0], [-1.0, 4.0, 4.0], [0.0; 3], [3.0, 2.0, 1.0]);
    simple(&mut m, root, "pig_nose", [74, 0], [-2.0, 4.0, 4.0], [0.0; 3], [4.0, 3.0, 1.0]);
    LayerDefinition::create(m, 128, 64)
}

/// ModelCopterPack (64x64). `Axis` (with its four blades) is not a child of the body in Java; it is its own part
/// here too, at the origin, and is placed and turned by the renderer.
pub(crate) fn copter_layer() -> LayerDefinition {
    use std::f32::consts::{FRAC_PI_4, PI};
    let mut m = MeshDefinition::new();
    let root = m.root();
    let base = simple(&mut m, root, "base", [0, 0], [0.0; 3], [-4.0, 0.0, 2.0], [8.0, 12.0, 1.0]);
    // Tank
    let top = simple(&mut m, base, "tank_top", [0, 33], [1.0, 0.0, 3.0], [0.0; 3], [5.0, 1.0, 5.0]);
    simple(&mut m, top, "tank_wall_left_front", [0, 40], [0.0; 3], [4.0, 1.0, 0.0], [1.0, 4.0, 1.0]);
    simple(&mut m, top, "tank_wall_left_back", [0, 32], [0.0; 3], [4.0, 1.0, 4.0], [1.0, 4.0, 1.0]);
    simple(&mut m, top, "tank_wall_right_front", [16, 40], [0.0; 3], [0.0, 1.0, 0.0], [1.0, 4.0, 1.0]);
    simple(&mut m, top, "tank_wall_right_back", [16, 32], [0.0; 3], [0.0, 1.0, 4.0], [1.0, 4.0, 1.0]);
    let bottom = simple(&mut m, top, "tank_bottom", [0, 41], [0.0; 3], [0.0, 5.0, 0.0], [5.0, 1.0, 5.0]);
    simple(&mut m, bottom, "fuel_line1", [15, 48], [0.0, 5.0, 0.0], [2.0, 1.0, 2.0], [1.0, 4.0, 1.0]);
    simple(&mut m, bottom, "fuel_line2", [0, 48], [0.0, 8.0, 0.0], [1.0, 1.0, 2.0], [1.0, 1.0, 1.0]);
    // Engine
    let engine = simple(&mut m, base, "engine_body", [0, 23], [0.0; 3], [-2.0, 8.0, 3.0], [4.0, 4.0, 4.0]);
    part(&mut m, engine, "engine_piston_left", [0, 18], [0.0, 8.0, 5.0], [1.7, 1.0, -1.0], [4.0, 2.0, 2.0], [0.0, -FRAC_PI_4, 0.0], 0.0);
    part(&mut m, engine, "engine_piston_right", [13, 18], [0.0, 8.0, 5.0], [1.7, 1.0, -1.0], [4.0, 2.0, 2.0], [0.0, -3.0 * FRAC_PI_4, 0.0], 0.0);
    // Escape
    simple(&mut m, base, "escape1", [9, 35], [-4.0, 9.0, 4.0], [0.0; 3], [2.0, 1.0, 1.0]);
    simple(&mut m, base, "escape2", [38, 40], [-4.0, 0.0, 4.0], [0.0; 3], [1.0, 9.0, 1.0]);
    simple(&mut m, base, "escape3", [6, 24], [-4.0, 0.0, 5.0], [0.0; 3], [1.0, 1.0, 2.0]);
    simple(&mut m, base, "escape_filter", [35, 28], [-4.4, 2.0, 3.5], [0.0; 3], [2.0, 5.0, 2.0]);
    // Axis and blades (Axis' rotation point (0, 8, 5.75) is applied by the renderer)
    let axis = simple(&mut m, root, "axis", [25, 22], [0.0; 3], [-0.5, -25.0, -0.5], [1.0, 25.0, 1.0]);
    simple(&mut m, axis, "blade1", [29, 0], [0.0, -25.0, 0.0], [0.0, -0.5, -1.0], [15.0, 1.0, 2.0]);
    simple(&mut m, axis, "blade2", [30, 4], [0.0, -25.0, 0.0], [-1.0, -0.5, 0.0], [2.0, 1.0, 15.0]);
    part(&mut m, axis, "blade3", [29, 0], [0.0, -25.0, 0.0], [0.0, -0.5, -1.0], [15.0, 1.0, 2.0], [0.0, 0.0, PI], 0.0);
    part(&mut m, axis, "blade4", [30, 4], [0.0, -25.0, 0.0], [-1.0, -0.5, 0.0], [2.0, 1.0, 15.0], [-PI, 0.0, 0.0], 0.0);
    LayerDefinition::create(m, 64, 64)
}

/// The copter axis' rotation point (`Axis.setRotationPoint(0, 8, 5.75)`), in texels.
pub(crate) const COPTER_AXIS_PIVOT: [f32; 3] = [0.0, 8.0, 5.75];

/// ModelCoalJetpack (64x32). Java's `fireBox.setTextureOffset((burnTicks > 0) ? 9 : 26, 25)` (meant to light the
/// fire box) is a part of its own in both looks here: `fire_box` (26, 25) and `fire_box_lit` (9, 25).
pub(crate) fn jetpack_layer() -> LayerDefinition {
    let mut m = MeshDefinition::new();
    let root = m.root();
    part(&mut m, root, "tube_straight_right", [0, 14], [-3.0, 1.0, 8.3], [-5.8, 0.0, 0.0], [6.0, 1.0, 1.0], [0.0; 3], 0.0);
    part(&mut m, root, "tube_end_left", [0, 17], [7.6, 1.7, 8.3], [0.0; 3], [1.0, 4.0, 1.0], [0.0, 0.0, -0.261_799_4], -0.1);
    part(&mut m, root, "tube_end_right", [0, 17], [-7.7, 1.6, 8.3], [-1.0, 0.0, 0.0], [1.0, 4.0, 1.0], [0.0, 0.0, 0.261_799_4], -0.1);
    let base = simple(&mut m, root, "base", [0, 0], [0.0; 3], [-4.0, 0.0, 2.0], [8.0, 12.0, 1.0]);
    let tank_bottom = simple(&mut m, base, "tank_bottom", [10, 20], [-1.0, 8.0, 3.0], [-3.0, 1.0, 0.0], [3.0, 1.0, 3.0]);
    let wt1 = simple(&mut m, tank_bottom, "water_tube1", [10, 17], [0.0, 1.0, 0.0], [-2.0, 1.0, 1.0], [1.0, 1.0, 1.0]);
    simple(&mut m, wt1, "water_tube2", [10, 17], [0.0, 1.0, 0.0], [-2.0, 1.0, 1.0], [2.0, 1.0, 1.0]);
    let pressure = simple(&mut m, base, "pressure_tank", [19, 0], [2.0, 0.0, 3.0], [-3.0, 0.0, 0.0], [5.0, 7.0, 3.0]);
    part(&mut m, pressure, "tube_bend_left", [0, 14], [-2.0, 1.0, 2.0], [0.0; 3], [5.0, 1.0, 1.0], [0.0, -0.808_087_4, 0.0], 0.0);
    part(&mut m, pressure, "tube_bend_right", [0, 14], [-2.0, 1.0, 2.0], [-5.0, 0.0, 0.0], [5.0, 1.0, 1.0], [0.0, 0.797_615_5, 0.0], 0.0);
    simple(&mut m, base, "tank_top", [10, 20], [-4.0, 0.0, 3.0], [0.0; 3], [3.0, 1.0, 3.0]);
    simple(&mut m, root, "tank_wall_left", [3, 23], [-1.0, 1.0, 1.0], [0.0, 6.0, 2.0], [1.0, 1.0, 3.0]);
    simple(&mut m, root, "tank_wall_right", [5, 17], [-1.0, 1.0, 3.0], [-3.0, 0.0, 2.0], [1.0, 8.0, 1.0]);
    simple(&mut m, root, "tube_straight_left", [0, 14], [2.7, 1.0, 8.3], [0.0; 3], [6.0, 1.0, 1.0]);
    // fireBox is base's child at (2, 8, 3); base sits at the origin, so the root holds it at the same place.
    simple(&mut m, root, "fire_box", [26, 25], [2.0, 8.0, 3.0], [-3.0, 0.0, 0.0], [5.0, 4.0, 3.0]);
    simple(&mut m, root, "fire_box_lit", [9, 25], [2.0, 8.0, 3.0], [-3.0, 0.0, 0.0], [5.0, 4.0, 3.0]);
    LayerDefinition::create(m, 64, 32)
}

/// The backpack's top-level parts, in Java's draw order.
pub(crate) struct BackpackParts {
    pub main_body: ModelPart,
    pub tank_left: ModelPart,
    pub tank_right: ModelPart,
    pub bed: ModelPart,
    pub villager_nose: ModelPart,
    pub ocelot_nose: ModelPart,
    pub pig_nose: ModelPart,
}

pub(crate) struct CopterParts {
    pub base: ModelPart,
    pub axis: ModelPart,
}

pub(crate) struct JetpackParts {
    /// Drawn every frame, in Java's order.
    pub always: Vec<ModelPart>,
    pub fire_box: ModelPart,
    pub fire_box_lit: ModelPart,
}

fn child(root: &ModelPart, name: &str) -> ModelPart {
    root.get_child(name).cloned().unwrap_or_else(|| ModelPart::new(Vec::new(), Vec::new(), PartPose::ZERO))
}

fn backpack_parts(def: &LayerDefinition) -> BackpackParts {
    let root = def.bake_root();
    BackpackParts {
        main_body: child(&root, "main_body"),
        tank_left: child(&root, "tank_left_top"),
        tank_right: child(&root, "tank_right_top"),
        bed: child(&root, "bed"),
        villager_nose: child(&root, "villager_nose"),
        ocelot_nose: child(&root, "ocelot_nose"),
        pig_nose: child(&root, "pig_nose"),
    }
}

/// The worn backpack, baked once (the parts are the mod's own geometry, the same on every resource load).
pub(crate) fn worn_backpack() -> &'static BackpackParts {
    static P: OnceLock<BackpackParts> = OnceLock::new();
    P.get_or_init(|| backpack_parts(&backpack_layer(-1.0)))
}

/// The placed backpack.
pub(crate) fn block_backpack() -> &'static BackpackParts {
    static P: OnceLock<BackpackParts> = OnceLock::new();
    P.get_or_init(|| backpack_parts(&backpack_layer(0.0)))
}

pub(crate) fn copter() -> &'static CopterParts {
    static P: OnceLock<CopterParts> = OnceLock::new();
    P.get_or_init(|| {
        let root = copter_layer().bake_root();
        CopterParts { base: child(&root, "base"), axis: child(&root, "axis") }
    })
}

pub(crate) fn jetpack() -> &'static JetpackParts {
    static P: OnceLock<JetpackParts> = OnceLock::new();
    P.get_or_init(|| {
        let root = jetpack_layer().bake_root();
        // ModelCoalJetpack.renderCoalJetpack's order.
        let always = ["tube_straight_right", "tube_end_left", "tube_end_right", "base", "tank_wall_left", "tank_wall_right", "tube_straight_left"]
            .iter()
            .map(|n| child(&root, n))
            .collect();
        JetpackParts { always, fire_box: child(&root, "fire_box"), fire_box_lit: child(&root, "fire_box_lit") }
    })
}

/// `register_layer_definitions`: the four models as entity model layers (resource packs and other mods can bake
/// them with `bake_layer`).
pub(crate) fn register_layers(event: &mut RegisterLayerDefinitionsEvent<'_>) {
    event.register(LAYER_BACKPACK, || backpack_layer(-1.0));
    event.register(LAYER_BACKPACK_BLOCK, || backpack_layer(0.0));
    event.register(LAYER_COPTER, copter_layer);
    event.register(LAYER_JETPACK, jetpack_layer);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn models_bake() {
        let b = worn_backpack();
        assert!(!b.main_body.polygons.is_empty());
        assert_eq!(b.main_body.children().count(), 5);
        assert!(!copter().axis.polygons.is_empty());
        assert_eq!(jetpack().always.len(), 7);
        assert!(!jetpack().fire_box_lit.polygons.is_empty());
    }
}
