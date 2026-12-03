//! Java's `ModelRenderer` trees (Techne/Tabula models) as Sunrise model parts: each Java part keeps its texture
//! offset, boxes, rotation point, angles and mirror flag, and its children, so `CubeListBuilder` lays the UVs out as
//! 1.7.10's `ModelBox` did. The baked tree draws through `model_part` (entity and block entity renderers, worn
//! armour) or flattens into quads for a special item renderer (`flatten`).

use mod_api::*;

/// One Java `ModelRenderer`: `new ModelRenderer(model, u, v)`, `addBox(origin, size)`, `setRotationPoint`,
/// `rotateAngle{X,Y,Z}`, `mirror`, and the part it was `addChild`ed to (None: drawn from the model's root).
#[derive(Clone, Copy)]
pub(crate) struct JPart {
    pub name: &'static str,
    pub parent: Option<&'static str>,
    pub tex: (i32, i32),
    pub origin: [f32; 3],
    pub size: [f32; 3],
    pub pivot: [f32; 3],
    pub rot: [f32; 3],
    pub mirror: bool,
}

pub(crate) const fn part(name: &'static str, tex: (i32, i32), origin: [f32; 3], size: [f32; 3], pivot: [f32; 3]) -> JPart {
    JPart { name, parent: None, tex, origin, size, pivot, rot: [0.0; 3], mirror: false }
}

impl JPart {
    pub(crate) const fn rot(mut self, x: f32, y: f32, z: f32) -> Self {
        self.rot = [x, y, z];
        self
    }
    pub(crate) const fn child_of(mut self, parent: &'static str) -> Self {
        self.parent = Some(parent);
        self
    }
    pub(crate) const fn mirrored(mut self) -> Self {
        self.mirror = true;
        self
    }
}

/// The Java model as a mesh: parents must come before their children in `parts`.
pub(crate) fn mesh(parts: &[JPart]) -> MeshDefinition {
    let mut mesh = MeshDefinition::new();
    let mut ids: Vec<(&str, PartId)> = Vec::with_capacity(parts.len());
    for p in parts {
        let parent = p.parent.and_then(|n| ids.iter().find(|(m, _)| *m == n).map(|(_, id)| *id)).unwrap_or(mesh.root());
        let cubes = CubeListBuilder::create().tex_offs(p.tex.0, p.tex.1).add_box_mirrored(p.origin, p.size, p.mirror);
        let pose = PartPose::offset_and_rotation(p.pivot[0], p.pivot[1], p.pivot[2], p.rot[0], p.rot[1], p.rot[2]);
        let id = mesh.add_or_replace_child(parent, p.name, cubes, pose);
        ids.push((p.name, id));
    }
    mesh
}

/// The baked tree of a Java model with its texture size.
pub(crate) fn bake(parts: &[JPart], tex_w: u32, tex_h: u32) -> ModelPart {
    LayerDefinition::create(mesh(parts), tex_w, tex_h).bake_root()
}

// ---- Affine 3x4 (row-major), for flattening a tree into item quads.

pub(crate) type Affine = [f32; 12];
pub(crate) const IDENTITY: Affine = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

pub(crate) fn mul(a: &Affine, b: &Affine) -> Affine {
    let mut r = [0.0; 12];
    for row in 0..3 {
        for col in 0..4 {
            let mut v = 0.0;
            for k in 0..3 {
                v += a[row * 4 + k] * b[k * 4 + col];
            }
            if col == 3 {
                v += a[row * 4 + 3];
            }
            r[row * 4 + col] = v;
        }
    }
    r
}

pub(crate) fn translate(x: f32, y: f32, z: f32) -> Affine {
    [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, y, 0.0, 0.0, 1.0, z]
}

pub(crate) fn scale(x: f32, y: f32, z: f32) -> Affine {
    [x, 0.0, 0.0, 0.0, 0.0, y, 0.0, 0.0, 0.0, 0.0, z, 0.0]
}

/// `glRotatef(degrees, axis)`: counterclockwise seen from the axis' positive end.
pub(crate) fn rotate_deg(degrees: f32, axis: [f32; 3]) -> Affine {
    rotate_rad(degrees.to_radians(), axis)
}

pub(crate) fn rotate_rad(angle: f32, axis: [f32; 3]) -> Affine {
    let len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    if len == 0.0 || angle == 0.0 {
        return IDENTITY;
    }
    let [x, y, z] = [axis[0] / len, axis[1] / len, axis[2] / len];
    let (s, c) = angle.sin_cos();
    let t = 1.0 - c;
    [
        t * x * x + c,
        t * x * y - s * z,
        t * x * z + s * y,
        0.0,
        t * x * y + s * z,
        t * y * y + c,
        t * y * z - s * x,
        0.0,
        t * x * z - s * y,
        t * y * z + s * x,
        t * z * z + c,
        0.0,
    ]
}

pub(crate) fn apply(m: &Affine, p: [f32; 3]) -> [f32; 3] {
    [
        m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3],
        m[4] * p[0] + m[5] * p[1] + m[6] * p[2] + m[7],
        m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11],
    ]
}

/// `ModelPart.translateAndRotate` in blocks: move to the part's place (texels / 16), turn about z, y then x, scale.
pub(crate) fn part_transform(p: &ModelPart) -> Affine {
    let mut m = translate(p.x / 16.0, p.y / 16.0, p.z / 16.0);
    if p.z_rot != 0.0 {
        m = mul(&m, &rotate_rad(p.z_rot, [0.0, 0.0, 1.0]));
    }
    if p.y_rot != 0.0 {
        m = mul(&m, &rotate_rad(p.y_rot, [0.0, 1.0, 0.0]));
    }
    if p.x_rot != 0.0 {
        m = mul(&m, &rotate_rad(p.x_rot, [1.0, 0.0, 0.0]));
    }
    if p.x_scale != 1.0 || p.y_scale != 1.0 || p.z_scale != 1.0 {
        m = mul(&m, &scale(p.x_scale, p.y_scale, p.z_scale));
    }
    m
}

/// The quads of `part` and its children under `m` (blocks), textured from `sprite` (sprite UVs in 0..16), as
/// `ModelPart.render` draws them. `skip` names parts left out (with their children).
pub(crate) fn flatten(part: &ModelPart, m: &Affine, sprite: &str, skip: &[&str], out: &mut Vec<SpecialModelQuad>) {
    if !part.visible {
        return;
    }
    let m = mul(m, &part_transform(part));
    if !part.skip_draw {
        for poly in &part.polygons {
            let mut positions = [[0.0; 3]; 4];
            let mut uv = [[0.0; 2]; 4];
            for (i, v) in poly.vertices.iter().enumerate() {
                positions[i] = apply(&m, [v.pos[0] / 16.0, v.pos[1] / 16.0, v.pos[2] / 16.0]);
                uv[i] = [v.u * 16.0, v.v * 16.0];
            }
            out.push(SpecialModelQuad::new(positions, uv, sprite));
        }
    }
    for (name, child) in part.children() {
        if !skip.contains(&name) {
            flatten(child, &m, sprite, skip, out);
        }
    }
}

/// A root part's children by name, flattened one by one (Java renders named parts from the root, not the root).
pub(crate) fn flatten_named(root: &ModelPart, names: &[&str], m: &Affine, sprite: &str, skip: &[&str], out: &mut Vec<SpecialModelQuad>) {
    for name in names {
        if let Some(p) = root.get_child(name) {
            flatten(p, m, sprite, skip, out);
        }
    }
}

/// A row-major 3x4 pose for `SpecialModelCollector::with_pose`.
pub(crate) fn pose(m: &Affine) -> [f32; 12] {
    *m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_turns_x_to_y_about_z() {
        let p = apply(&rotate_deg(90.0, [0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]);
        assert!((p[0]).abs() < 1e-6 && (p[1] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn mul_applies_right_first() {
        let m = mul(&translate(1.0, 0.0, 0.0), &scale(2.0, 2.0, 2.0));
        assert_eq!(apply(&m, [1.0, 1.0, 1.0]), [3.0, 2.0, 2.0]);
    }
}
