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

mod avatar;
pub(crate) use avatar::Avatar;
pub(super) use avatar::Body;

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

// Warm key, soft sky fill and cool rim. Normals rotate with the object.
pub(super) fn illumination(n: Vec3) -> Color {
    let n = n.normalize_or_zero();
    let key = n.dot(vec3(-0.47, 0.74, 0.48)).max(0.);
    let fill = n.dot(vec3(0.75, 0.32, -0.58)).max(0.);
    Color::new(
        (0.61 + key * 0.45 + fill * 0.15).min(1.),
        (0.64 + key * 0.39 + fill * 0.20).min(1.),
        (0.69 + key * 0.31 + fill * 0.28).min(1.),
        1.,
    )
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
    for (normal, down, right) in FACES {
        let (texture, color) = surface(normal);
        let light = illumination(pose.transform_vector3(normal));
        let offset = center + (normal - down - right) * size * 0.5;
        draw_affine_parallelogram(
            pose.transform_point3(offset),
            pose.transform_vector3(down * size),
            pose.transform_vector3(right * size),
            texture,
            Color::new(
                color.r * light.r,
                color.g * light.g,
                color.b * light.b,
                color.a,
            ),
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
        Vec3::Y * (dir.length() + 0.22) * 0.5,
        vec3(0.208, dir.length() + 0.22, 0.188),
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
        crate::BlockAt::Native(..)=>return None, // terrain-only IDs never invent an obtainable item
        crate::BlockAt::Legacy(material) => Held::Legacy(material),
        crate::BlockAt::Shared(cube) => Held::Shared(cube),
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Grip {
    Sword,
    Tool,
    Carry,
}

fn grip(item: Item) -> Grip {
    let key = &catalog().item(item).java_key;
    if key.ends_with("_sword") {
        Grip::Sword
    } else if item == Item::Stick
        || ["_pickaxe", "_axe", "_shovel", "_hoe"]
            .iter()
            .any(|s| key.ends_with(s))
    {
        Grip::Tool
    } else {
        Grip::Carry
    }
}

// A repeating mining request starts a new swing at the halfway mark.
// Finish the visible arc there as well so the wrist never teleports back.
fn phase(swing: f32, mining: bool) -> f32 {
    let phase = if mining { (swing * 2.).min(1.) } else { swing };
    phase * phase * (3. - 2. * phase)
}

pub(super) fn arc(swing: f32, mining: bool) -> f32 {
    (phase(swing, mining) * std::f32::consts::PI).sin().max(0.)
}

pub(super) fn stroke(held: Option<Held>, swing: f32, mining: bool) -> Mat4 {
    let t = phase(swing, mining);
    if t <= 0. || t >= 1. {
        return Mat4::IDENTITY;
    }
    let arc = arc(swing, mining);
    match held.map(|model| match model {
        Held::Stack(item) => grip(item),
        _ => Grip::Carry,
    }) {
        Some(Grip::Sword) => {
            Mat4::from_translation(vec3(-0.32 * arc, 0.16 * arc, -0.10 * arc))
                * Mat4::from_rotation_z(1.05 * arc)
                * Mat4::from_rotation_y(0.16 * arc)
                * Mat4::from_rotation_x(0.12 * arc)
        }
        Some(Grip::Tool) => {
            // Lift before driving the head forward, then recover below
            // the outward path. Keep the head clear of the cuff.
            let lift = (t * std::f32::consts::TAU).sin();
            Mat4::from_translation(vec3(-0.30 * arc, 0.125 * arc + 0.08 * lift, -0.16 * arc))
                * Mat4::from_rotation_y(0.45 * arc)
                * Mat4::from_rotation_x(-0.50 * arc + 0.18 * lift)
                * Mat4::from_rotation_z(0.20 * arc)
        }
        None => {
            // Straight punch. Move the knuckles toward the crosshair without
            // turning the entire sleeve over the fist at maximum extension.
            let windup = (t * std::f32::consts::TAU).sin();
            Mat4::from_translation(vec3(-0.38 * arc, 0.29 * arc + 0.045 * windup, -0.32 * arc))
                * Mat4::from_rotation_y(-0.12 * arc)
                * Mat4::from_rotation_x(-0.30 * arc)
                * Mat4::from_rotation_z(-0.22 * arc)
        }
        _ => super::rustcraft::whack(t),
    }
}

fn carried(palm: Mat4, item: Item) -> Mat4 {
    let kind = grip(item);
    if kind == Grip::Carry {
        return palm
            * Mat4::from_translation(vec3(-0.105, 0.305, -0.13))
            * Mat4::from_rotation_y(0.45)
            * Mat4::from_rotation_x(-0.16)
            * Mat4::from_scale(Vec3::splat(0.31));
    }
    // The starter tools and all five sets have the grip at bottom left.
    // Pivot at the wrapped handle instead of balancing a blade on the palm.
    let span = if kind == Grip::Sword { 0.50 } else { 0.46 };
    palm * Mat4::from_translation(vec3(-0.062, 0.17, -0.11))
        * Mat4::from_rotation_y(-0.38)
        * Mat4::from_rotation_x(-0.34)
        * Mat4::from_rotation_z(1.10)
        * Mat4::from_scale(Vec3::splat(span))
        * Mat4::from_translation(vec3(0.285, 0.285, 0.))
}

fn drop_transform(cell: crate::Cell, time: f32, scale: f32) -> Mat4 {
    let [x, y, z] = cell.map(|n| n as f32);
    let phase = x * 1.72 + y * 0.84 + z * 2.17;
    let center = vec3(
        x + 0.5,
        y + 0.46 + 0.045 * (time * 2.5 + phase).sin(),
        z + 0.5,
    );
    Mat4::from_translation(center)
        * Mat4::from_rotation_y(time * 1.27 + phase)
        * Mat4::from_scale(Vec3::splat(scale))
}

// Nearby loot uses the same solid relief as the hand. Distant cutouts are
// drawn last, back to front. No simulation position is changed.
pub(crate) fn draw_drops(
    drops: impl Iterator<Item=(crate::Cell,Item)>,
    art: &GpuArt,
    camera: &Camera3D,
    sprites: &mut Vec<(f32, Vec3, Item)>,
) {
    sprites.clear();
    let time = (get_time() % (std::f64::consts::TAU * 100.)) as f32;
    let forward = (camera.target - camera.position).normalize();
    let right = forward.cross(camera.up).normalize();
    let down = forward.cross(right);
    for (cell,item) in drops {
        let pos = Vec3::from_array(cell.map(|v| v as f32 + 0.5));
        let depth = (pos - camera.position).dot(forward);
        if depth < -0.25 {
            continue;
        }
        if let Some(model) = stack_model(item) {
            let pose = drop_transform(cell, time, 0.23);
            display_item(pose, model, art);
        } else {
            let pose = drop_transform(cell, time, 0.31);
            if (pos - camera.position).length_squared() > 64.
                || !art.draw_relief(item, pose, 0.115)
            {
                sprites.push((depth, pose.w_axis.truncate(), item));
            }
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
            if let Some(model) = stack_model(item) {
                display_item(pose, model, art);
            } else {
                art.draw_relief(item, pose, 0.10);
            }
        }
    }
}

// Orthographic inspection in the unused left column of the inventory.
// Reserve the near depth interval, leaving the world depth buffer intact.
struct Inspection(Mat4);
impl Camera for Inspection {
    fn matrix(&self) -> Mat4 {
        self.0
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

pub(crate) fn inspect(art: &GpuArt, item: Item, center: Vec2, side: f32) {
    let block = stack_model(item);
    if block.is_none() && art.item_sprite(item).is_none() {
        return;
    }
    let screen = vec2(screen_width(), screen_height()).max(Vec2::ONE);
    let window = center / screen * 2. - Vec2::ONE;
    let camera = Mat4::from_translation(vec3(window.x, -window.y, -0.99))
        * Mat4::from_scale(vec3(2. * side / screen.x, 2. * side / screen.y, -0.009));
    let angle = (get_time() * 1.35).sin() as f32;
    let model = if block.is_some() {
        Mat4::from_rotation_x(0.42)
            * Mat4::from_rotation_y(2.68 + angle * 0.43)
            * Mat4::from_scale(Vec3::splat(0.62))
    } else {
        Mat4::from_rotation_x(-0.14) * Mat4::from_rotation_y(0.84 * angle)
    };
    set_camera(&Inspection(camera));
    display_item(model, block.unwrap_or(Held::Stack(item)), art);
    set_default_camera();
}

impl Pose {
    pub(super) fn held_transform(self) -> Mat4 {
        self.grip
            * Mat4::from_translation(vec3(-0.127, 0.29, -0.144))
            * Mat4::from_rotation_y(0.56)
            * Mat4::from_rotation_x(-0.26)
            * Mat4::from_scale(Vec3::splat(0.248))
    }

    fn draw_hand(self, art: &GpuArt, avatar: &Avatar) {
        if !self.visible {
            return;
        }
        set_camera(&Foreground(screen_width() / screen_height().max(1.)));
        if self.track == super::Track::Donor {
            if self.held.is_none() {avatar.donor_bare(self.grip);}
        } else {avatar.forearm(self.grip);}
        if let Some(item) = self.held {
            let model = match item {
                Held::Stack(stack) if stack_model(stack).is_none() => carried(self.grip, stack),
                _ => self.held_transform(),
            };
            display_item(model, item, art);
        }
    }
}

#[cfg(test)]
mod model_tests {
    use super::*;

    #[test]
    fn pivot_and_motion_distinguish_a_sword_a_tool_and_a_wearable() {
        let sword = Item::Named("minecraft:diamond_sword");
        let helmet = Item::Named("minecraft:iron_helmet");
        assert_eq!(grip(sword), Grip::Sword);
        assert_eq!(grip(Item::WoodenPickaxe), Grip::Tool);
        assert_eq!(grip(helmet), Grip::Carry);
        let anchor = vec3(-0.285, -0.285, 0.);
        for item in [sword, Item::WoodenPickaxe, Item::StonePickaxe] {
            let model = carried(Mat4::IDENTITY, item);
            assert!(
                model
                    .transform_point3(anchor)
                    .abs_diff_eq(vec3(-0.062, 0.17, -0.11), 1e-5)
            );
            let held = Some(Held::Stack(item));
            assert_eq!(stroke(held, 0., false), Mat4::IDENTITY);
            assert_eq!(stroke(held, 1., false), Mat4::IDENTITY);
            assert_eq!(stroke(held, 0.5, true), Mat4::IDENTITY);
            assert_ne!(stroke(held, 0.25, true), Mat4::IDENTITY);
        }
        let slash = stroke(Some(Held::Stack(sword)), 0.5, false);
        let chop = stroke(Some(Held::Stack(Item::WoodenPickaxe)), 0.5, false);
        assert_ne!(slash, chop);
    }

    #[test]
    fn tool_heads_and_blades_stay_in_view_throughout_the_stroke() {
        for aspect in [4. / 3., 16. / 9., 21. / 9.] {
            let projection = Foreground(aspect).matrix();
            for item in [
                Item::Named("minecraft:diamond_sword"),
                Item::Named("minecraft:copper_pickaxe"),
            ] {
                for step in 0..=40 {
                    let pose = super::super::rustcraft::arm_offset(0.)
                        * stroke(Some(Held::Stack(item)), step as f32 / 40., false);
                    let model = projection * carried(pose, item);
                    let head = model.project_point3(vec3(0.27, 0.27, 0.));
                    let grip = model.project_point3(vec3(-0.285, -0.285, 0.));
                    assert!(
                        head.abs().max_element() < 1.,
                        "{aspect} {item:?} {step} {head:?}"
                    );
                    assert!(
                        grip.truncate().distance(head.truncate()) > 0.14,
                        "{aspect} {item:?} {step}"
                    );
                }
            }
        }
    }

    #[test]
    fn animated_loot_keeps_its_model_inside_the_pickup_cell() {
        let cell = [-12, 7, -9];
        let base = Vec3::from_array(cell.map(|x| x as f32));
        for phase in 0..24 {
            let pose = drop_transform(cell, phase as f32, 0.31);
            for x in [-0.5, 0.5] {
                for y in [-0.5, 0.5] {
                    for z in [-0.5, 0.5] {
                        let p = pose.transform_point3(vec3(x, y, z)) - base;
                        assert!(p.min_element() > 0. && p.max_element() < 1.);
                    }
                }
            }
        }
    }
}
