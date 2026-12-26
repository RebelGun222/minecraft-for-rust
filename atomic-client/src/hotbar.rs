use crate::{
    Axis, Material,
    render_assets::{GpuArt, face_tint},
};
#[cfg(test)]
use crate::{Cell, World};
use macroquad::prelude::*;

const SLOT_COUNT: usize = 9;
const BAR_W: f32 = 182.;
const BAR_H: f32 = 22.;
const PITCH: f32 = 20.;
const KEYS: [KeyCode; SLOT_COUNT] = [
    KeyCode::Key1,
    KeyCode::Key2,
    KeyCode::Key3,
    KeyCode::Key4,
    KeyCode::Key5,
    KeyCode::Key6,
    KeyCode::Key7,
    KeyCode::Key8,
    KeyCode::Key9,
];

pub(crate) struct BarLayout {
    body: Rect,
    slots: [Rect; SLOT_COUNT],
    scale: f32,
}

impl BarLayout {
    pub fn new(screen: Vec2) -> Self {
        // Integer scaling keeps the hand-drawn bevel sharp. A narrow window can shrink
        // below one unit instead of clipping the first or the last slot.
        let auto = (screen.x / 320.).min(screen.y / 240.).floor().clamp(1., 8.);
        let scale = auto
            .min((screen.x - 4.) / BAR_W)
            .min(screen.y / (BAR_H + 1.))
            .max(0.);
        let w = BAR_W * scale;
        let h = BAR_H * scale;
        let x = ((screen.x - w) / 2.).floor();
        let y = (screen.y - h - scale).floor().max(0.);
        let pitch = PITCH * scale;
        Self {
            body: Rect::new(x, y, w, h),
            slots: std::array::from_fn(|i| {
                Rect::new(x + scale + i as f32 * pitch, y + scale, pitch, pitch)
            }),
            scale,
        }
    }

    pub fn ui_scale(&self)->f32{self.scale}
    fn slot_at(&self, pos: Vec2) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| pos.x >= s.x && pos.x < s.x + s.w && pos.y >= s.y && pos.y < s.y + s.h)
    }

    pub fn select(
        &self,
        current: usize,
        captured: bool,
        pressed: impl Fn(KeyCode) -> bool,
        wheel_y: f32,
        click: Option<Vec2>,
    ) -> usize {
        if !captured {
            return click.and_then(|pos| self.slot_at(pos)).unwrap_or(current);
        }
        let base = if !wheel_y.is_finite() || wheel_y == 0. {
            current
        } else if wheel_y > 0. {
            (current + SLOT_COUNT - 1) % SLOT_COUNT
        } else {
            (current + 1) % SLOT_COUNT
        };
        KEYS.into_iter()
            .enumerate()
            .rev()
            .find_map(|(i, k)| pressed(k).then_some(i))
            .unwrap_or(base)
    }

    pub(crate) fn draw_contents(
        &self,
        selected: usize,
        cursor: Option<Vec2>,
        tooltip: Option<&str>,
        tooltip_font: Option<&Font>,
        tooltip_alpha: f32,
        hud: Option<(&crate::hud_hybrid264::Hud,Option<u64>)>,
        mut draw_slot: impl FnMut(usize, Vec2, f32),
    ) {
        let s = self.scale;
        if s == 0. {
            return;
        }
        let b = self.body;
        if let Some((skin,xp))=hud{
            skin.bar(b,&self.slots,selected,cursor.and_then(|p|self.slot_at(p)),s,xp);
        }else{
        draw_rectangle(b.x, b.y + s, b.w, b.h, Color::from_rgba(0, 0, 0, 112));
        fill(b, Color::from_rgba(34, 36, 38, 243));
        let hovering = cursor.and_then(|pos| self.slot_at(pos));
        for (i, slot) in self.slots.iter().copied().enumerate() {
            let shade = if hovering == Some(i) {
                Color::from_rgba(111, 113, 118, 232)
            } else {
                Color::from_rgba(80, 83, 87, 231)
            };
            fill(slot, shade);
            draw_rectangle(
                slot.x,
                slot.y,
                slot.w,
                s,
                Color::from_rgba(132, 135, 140, 245),
            );
            draw_rectangle(
                slot.x,
                slot.y + s,
                s,
                slot.h - s,
                Color::from_rgba(116, 117, 122, 245),
            );
            draw_rectangle(
                slot.x + slot.w - s,
                slot.y + s,
                s,
                slot.h - s,
                Color::from_rgba(43, 46, 49, 250),
            );
            draw_rectangle(
                slot.x,
                slot.y + slot.h - s,
                slot.w,
                s,
                Color::from_rgba(43, 46, 49, 250),
            );
        }
        let slot = self.slots[selected];
        // With the frame on top of the recesses, the selected slot is visible even
        // when empty, and none of the six source images need a UI-specific variant.
        draw_rectangle_lines(
            slot.x - s,
            slot.y - s,
            slot.w + 2. * s,
            slot.h + 2. * s,
            2. * s,
            Color::from_rgba(29, 30, 32, 255),
        );
        draw_rectangle_lines(
            slot.x - s / 2.,
            slot.y - s / 2.,
            slot.w + s,
            slot.h + s,
            s,
            Color::from_rgba(241, 242, 240, 255),
        );
        }
        for (i, slot) in self.slots.iter().copied().enumerate() {
            draw_slot(i, slot.center(), 14. * s);
        }
        if let Some(label) = tooltip.filter(|_| tooltip_alpha > 0. && s >= 1.) {
            let size = (8. * s) as u16;
            let info = measure_text(label, tooltip_font, size, 1.);
            let x = (b.center().x - info.width / 2.).floor();
            let y = b.y - if hud.is_some(){17. * s}else{5. * s};
            for (shift, ink) in [(s, 0.), (0., 1.)] {
                draw_text_ex(
                    label,
                    x + shift,
                    y + shift,
                    TextParams {
                        font: tooltip_font,
                        font_size: size,
                        color: Color::new(ink, ink, ink, tooltip_alpha),
                        ..Default::default()
                    },
                );
            }
        }
    }
}

fn fill(rect: Rect, color: Color) {
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, color);
}

#[cfg(test)]
pub(crate) fn material_at(selected: usize) -> Option<Material> {
    Material::ALL.get(selected).copied()
}

#[cfg(test)]
pub(crate) fn place_selected(world: &mut World, cell: Cell, selected: usize) -> bool {
    material_at(selected).is_some_and(|kind| world.place(cell, kind))
}

pub(crate) fn icon_mesh() -> Mesh {
    Mesh {
        vertices: vec![Vertex::new2(Vec3::ZERO, Vec2::ZERO, WHITE); 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: None,
    }
}

pub(crate) fn draw_icon(
    mesh: &mut Mesh,
    textures: &GpuArt,
    kind: Material,
    center: Vec2,
    side: f32,
) {
    draw_block_icon(mesh, textures, crate::BlockAt::Legacy(kind), center, side);
}

pub(crate) fn draw_block_icon(
    mesh: &mut Mesh,
    textures: &GpuArt,
    block: crate::BlockAt,
    center: Vec2,
    side: f32,
) {
    let rim = [
        vec2(0., -0.5),
        vec2(0.5, -0.24),
        vec2(0.5, 0.24),
        vec2(0., 0.5),
        vec2(-0.5, 0.24),
        vec2(-0.5, -0.24),
        Vec2::ZERO,
    ];
    let uv = [vec2(0., 0.), vec2(1., 0.), vec2(1., 1.), vec2(0., 1.)];
    for (corners, normal, light) in [
        ([5, 6, 3, 4], [-1, 0, 0], 0.86),
        ([6, 1, 2, 3], [0, 0, -1], 0.77),
        ([0, 1, 6, 5], [0, 1, 0], 1.),
    ] {
        let (tex, [r, g, b]) = match block {
            crate::BlockAt::Legacy(kind) => {
                // Show the opening on the visible face of each station.
                let (_, tex, source) = textures.face(kind, normal, Axis::Y);
                (tex, face_tint(kind, source))
            }
            crate::BlockAt::Native(..)=>return, // no fabricated stack or icon
            crate::BlockAt::Shared(cube) => {
                use crate::shared_cubes::Face;
                let face = match normal {
                    [-1, 0, 0] => Face::NegativeX,
                    [0, 0, -1] => Face::NegativeZ,
                    _ => Face::PositiveY,
                };
                let Some((_, tex, _)) = textures.shared_face(cube.texture(face)) else { return };
                (tex, [1.; 3])
            }
        };
        mesh.texture = Some(tex.clone());
        let color = Color::new(r * light, g * light, b * light, 1.);
        for ((vertex, i), uv) in mesh.vertices.iter_mut().zip(corners).zip(uv) {
            *vertex = Vertex::new2((center + rim[i] * side).extend(0.), uv, color);
        }
        draw_mesh(mesh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NORMAL: Vec2 = vec2(1000., 680.);

    #[test]
    fn nine_square_slots_are_centered_and_near_the_bottom_at_each_scale() {
        for (size, scale) in [
            (vec2(240., 360.), 1.),
            (NORMAL, 2.),
            (vec2(1920., 1080.), 4.),
        ] {
            let layout = BarLayout::new(size);
            assert_eq!(layout.slots.len(), 9);
            assert_eq!(layout.scale, scale);
            assert!((layout.body.center().x - size.x / 2.).abs() <= 0.5);
            assert!(layout.body.y >= 0. && size.y - (layout.body.y + layout.body.h) <= scale + 1.);
            assert!(layout.body.x >= 0. && layout.body.x + layout.body.w <= size.x);
            for (i, slot) in layout.slots.iter().enumerate() {
                assert_eq!(slot.w, slot.h);
                if i > 0 {
                    assert_eq!(slot.x, layout.slots[i - 1].x + layout.slots[i - 1].w);
                }
                assert!(
                    slot.x >= layout.body.x && slot.x + slot.w <= layout.body.x + layout.body.w
                );
                assert_eq!(
                    layout.select(0, false, |_| false, 0., Some(slot.center())),
                    i
                );
            }
        }
        let tiny = BarLayout::new(vec2(165., 100.));
        assert!(tiny.body.x >= 0. && tiny.body.x + tiny.body.w <= 165.);
        assert!(tiny.scale < 1.);
    }

    #[test]
    fn wheel_wraps_over_empty_slots_and_hotkeys_1_to_9_take_priority() {
        let h = BarLayout::new(NORMAL);
        let all = [
            KeyCode::Key1,
            KeyCode::Key2,
            KeyCode::Key3,
            KeyCode::Key4,
            KeyCode::Key5,
            KeyCode::Key6,
            KeyCode::Key7,
            KeyCode::Key8,
            KeyCode::Key9,
        ];
        for (i, key) in all.into_iter().enumerate() {
            assert_eq!(h.select(0, true, |k| k == key, 120., None), i);
            assert_eq!(h.select(i, true, |_| false, -120., None), (i + 1) % 9);
            assert_eq!(h.select(i, true, |_| false, 120., None), (i + 8) % 9);
        }
        assert_eq!(h.select(6, true, |_| false, f32::NAN, None), 6);
    }

    #[test]
    fn cursor_mode_selects_by_click_only_and_respects_the_panel_edges() {
        let h = BarLayout::new(NORMAL);
        let p = h.slots[2].center();
        assert_eq!(h.select(0, false, |k| k == KeyCode::Key9, 1., Some(p)), 2);
        assert_eq!(h.select(0, true, |_| false, 0., Some(p)), 0);
        let separator = vec2(h.slots[2].x + h.slots[2].w, p.y);
        assert_eq!(h.select(0, false, |_| false, 0., Some(separator)), 3);
        let outside = vec2(h.body.x + h.scale / 2., p.y);
        assert_eq!(h.select(6, false, |_| false, 0., Some(outside)), 6);
    }

    #[test]
    fn empty_slots_cannot_place_and_existing_materials_still_place() {
        let mut world = World::starter();
        let loc = [0, 1, 0];
        for slot in 4..9 {
            assert_eq!(material_at(slot), None);
            assert!(!place_selected(&mut world, loc, slot));
            assert!(!world.solid(loc));
        }
        for (slot, kind) in Material::ALL.into_iter().enumerate() {
            assert!(place_selected(&mut world, loc, slot));
            assert_eq!(world.material(loc), Some(kind));
            assert!(world.set(loc, false));
        }
    }
}
