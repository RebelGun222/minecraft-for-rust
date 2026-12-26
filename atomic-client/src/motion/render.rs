//! Atomic field glove and item display. All shapes are regular 3D primitives.
//! The hand uses a separate field of view and a small foreground depth range.
use super::{Held, Pose};
use crate::{
    Axis, Material,
    catalog::{Item, catalog},
    render_assets::{GpuArt, face_tint, item_block},
    shared_cubes::Face,
};
use macroquad::prelude::*;

struct Foreground(f32);
impl Camera for Foreground {
    fn matrix(&self) -> Mat4 {
        let aspect = self.0.max(0.1);
        let fovy = 2. * ((35_f32.to_radians()).tan() * (1.18 / aspect).max(1.)).atan();
        // Keep self-occlusion of the glove and item, without clearing the
        // scene's depth or intersecting a wall directly in front of the eyes.
        Mat4::from_translation(vec3(0., 0., -0.99))
            * Mat4::from_scale(vec3(1., 1., 0.01))
            * Mat4::perspective_rh_gl(fovy, aspect, 0.05, 4.0)
    }
    fn depth_enabled(&self) -> bool {
        true
    }
    fn render_pass(&self) -> Option<RenderPass> {
        None
    }
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        None
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

fn tint(c: Color, factor: f32) -> Color {
    Color::new(c.r * factor, c.g * factor, c.b * factor, c.a)
}

// Arrays of (normal, down, right) with face-local UVs keep the material upright.
const FACES: [(Vec3, Vec3, Vec3); 6] = [
    (Vec3::Z, Vec3::NEG_Y, Vec3::X),
    (Vec3::NEG_Z, Vec3::NEG_Y, Vec3::NEG_X),
    (Vec3::X, Vec3::NEG_Y, Vec3::NEG_Z),
    (Vec3::NEG_X, Vec3::NEG_Y, Vec3::Z),
    (Vec3::Y, Vec3::Z, Vec3::X),
    (Vec3::NEG_Y, Vec3::NEG_Z, Vec3::X),
];

fn cuboid<'a>(
    pose: Mat4,
    center: Vec3,
    size: Vec3,
    mut surface: impl FnMut(Vec3) -> (Option<&'a Texture2D>, Color),
) {
    let light = vec3(-0.48, 0.77, 0.42).normalize();
    for (normal, down, right) in FACES {
        let (texture, color) = surface(normal);
        let n = pose.transform_vector3(normal).normalize_or_zero();
        let offset = center + (normal - down - right) * size * 0.5;
        draw_affine_parallelogram(
            pose.transform_point3(offset),
            pose.transform_vector3(down * size),
            pose.transform_vector3(right * size),
            texture,
            tint(color, 0.68 + 0.32 * n.dot(light).max(0.)),
        );
    }
}

fn part(pose: Mat4, center: Vec3, size: Vec3, color: Color) {
    cuboid(pose, center, size, |_| (None, color));
}

fn glove(pose: Mat4) {
    let wrist = vec3(0.01, 0.088, 0.042);
    let elbow = vec3(0.227, -0.23, 0.39);
    let dir = elbow - wrist;
    let sleeve = pose
        * Mat4::from_translation(wrist)
        * Mat4::from_quat(Quat::from_rotation_arc(Vec3::Y, dir.normalize()));
    let graphite = rgb(43, 55, 65);
    let jacket = rgb(29, 123, 132);
    let orange = rgb(255, 165, 50);
    let accent = rgb(98, 243, 219);
    part(
        sleeve,
        Vec3::Y * dir.length() * 0.5,
        vec3(0.208, dir.length(), 0.188),
        jacket,
    );
    part(
        sleeve,
        Vec3::Y * 0.14,
        vec3(0.216, 0.029, 0.20),
        rgb(21, 81, 98),
    );
    part(sleeve, Vec3::Y * 0.053, vec3(0.226, 0.076, 0.211), graphite);
    part(sleeve, Vec3::Y * 0.067, vec3(0.231, 0.027, 0.215), orange);
    let palm = pose
        * Mat4::from_translation(vec3(-0.026, 0.145, -0.034))
        * Mat4::from_rotation_y(0.35)
        * Mat4::from_rotation_z(0.3);
    part(palm, Vec3::ZERO, vec3(0.183, 0.164, 0.184), graphite);
    part(
        palm,
        vec3(0., 0.011, 0.094),
        vec3(0.14, 0.094, 0.017),
        rgb(72, 92, 102),
    );
    part(
        palm,
        vec3(0., 0.027, 0.105),
        vec3(0.084, 0.014, 0.009),
        accent,
    );
    for i in 0..4 {
        part(
            palm,
            vec3(-0.068 + i as f32 * 0.046, 0.066, -0.068),
            vec3(0.042, 0.064, 0.115),
            rgb(67, 84, 93),
        );
    }
    part(
        palm,
        vec3(-0.096, 0.008, -0.056),
        vec3(0.063, 0.093, 0.134),
        rgb(56, 72, 81),
    );
}

fn block(pose: Mat4, art: &GpuArt, material: Material, slab: bool) {
    let height = if slab { 0.5 } else { 1.0 };
    cuboid(pose, Vec3::ZERO, vec3(1., height, 1.), |normal| {
        let (_, texture, source) = art.face(material, normal.as_ivec3().to_array(), Axis::Y);
        let [r, g, b] = face_tint(material, source);
        (Some(texture), Color::new(r, g, b, 1.))
    });
}

fn stack_model(item: Item) -> Option<Held> {
    if item == Item::CobblestoneSlab {
        return Some(Held::Stack(item));
    }
    Some(match item_block(item)? {
        crate::BlockAt::Legacy(material) => Held::Legacy(material),
        crate::BlockAt::Shared(cube) => Held::Shared(cube),
    })
}

// World-space items use the same cutouts as the slot and hand. The default
// shader also writes depth through transparent pixels, so draw solids first
// and order the camera-facing cutouts back to front, without editing drops.
pub(crate) fn draw_drops(
    drops: &[crate::survival::Drop],
    art: &GpuArt,
    camera: &Camera3D,
    sprites: &mut Vec<(f32, Vec3, Item)>,
) {
    sprites.clear();
    let forward = (camera.target - camera.position).normalize();
    let right = forward.cross(camera.up).normalize();
    let down = forward.cross(right);
    for d in drops {
        let pos = Vec3::from_array(d.cell.map(|v| v as f32 + 0.5));
        let depth = (pos - camera.position).dot(forward);
        if depth < -0.25 {
            continue;
        }
        if let Some(model) = stack_model(d.item) {
            let pose = Mat4::from_translation(pos) * Mat4::from_scale(Vec3::splat(0.23));
            display_item(pose, model, art);
        } else {
            sprites.push((depth, pos, d.item));
        }
    }
    sprites.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    for &(_, pos, item) in sprites.iter() {
        if let Some(tex) = art.item_sprite(item) {
            draw_affine_parallelogram(
                pos - (right + down) * 0.15,
                down * 0.30,
                right * 0.30,
                Some(tex),
                WHITE,
            );
        } else {
            // An unillustrated registry item must not impersonate oak.
            draw_cube(pos, Vec3::splat(0.18), None, LIGHTGRAY);
        }
    }
}

fn display_item(pose: Mat4, item: Held, art: &GpuArt) {
    match item {
        Held::Legacy(mat) => block(pose, art, mat, false),
        Held::Shared(cube) => {
            if let Some((_, tex, _)) = art.shared_face(cube.texture(Face::PositiveY)) {
                cuboid(pose, Vec3::ZERO, Vec3::ONE, |_| (Some(tex), WHITE));
            }
        }
        Held::Stack(Item::CobblestoneSlab) => block(pose, art, Material::Cobblestone, true),
        Held::Stack(item) => {
            let def = catalog().item(item);
            if let Some(model) = stack_model(item) {
                display_item(pose, model, art);
            } else if let Some(tex) = art.item_sprite(item) {
                // Existing item cutouts follow the wrist in 3D. Their alpha is
                // rendered after the glove, rather than carving out its depth.
                let span = if def.durability > 0 { 1.95 } else { 1.28 };
                let m = pose * Mat4::from_rotation_y(-0.35) * Mat4::from_scale(Vec3::splat(span));
                draw_affine_parallelogram(
                    m.transform_point3(vec3(-0.5, 0.5, 0.)),
                    m.transform_vector3(-Vec3::Y),
                    m.transform_vector3(Vec3::X),
                    Some(tex),
                    WHITE,
                );
            }
        }
    }
}

impl Pose {
    pub(super) fn held_transform(self) -> Mat4 {
        self.grip
            * Mat4::from_translation(vec3(-0.127, 0.29, -0.144))
            * Mat4::from_rotation_y(0.56)
            * Mat4::from_rotation_x(-0.26)
            * Mat4::from_scale(Vec3::splat(0.248))
    }

    pub(crate) fn draw_hand(self, art: &GpuArt) {
        if !self.visible {
            return;
        }
        set_camera(&Foreground(screen_width() / screen_height().max(1.)));
        glove(self.grip);
        if let Some(item) = self.held {
            display_item(self.held_transform(), item, art);
        }
    }
}
