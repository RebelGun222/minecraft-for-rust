//! Bounded Creative inventory: world input is blocked on modal transitions
//! and while the palette is visible. No imported artwork or fixture tables.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_is_centered_fits_three_window_sizes_and_rejects_gaps() {
        for (w, h) in [(240., 360.), (1000., 680.), (1920., 1080.)] {
            let ui = Layout::new(vec2(w, h));
            assert_eq!(ui.panel.center(), vec2(w / 2., h / 2.));
            let first = ui.slot(0);
            let last = ui.slot(35);
            assert!(ui.panel.contains(first.point()));
            assert!(ui.panel.contains(vec2(last.right(), last.bottom())));
            assert_eq!(ui.at(first.center()), Some(0));
            assert_eq!(ui.at(last.center()), Some(35));
            assert_eq!(
                ui.at(vec2(first.right() + 2. * ui.scale, first.center().y)),
                None
            );
            assert_eq!(ui.at(vec2(first.right(), first.center().y)), None);
        }
    }

    #[test]
    fn modal_consumes_open_choose_close_and_preserves_four_original_slots() {
        let mut palette = Palette::new();
        let ui = Layout::new(vec2(1000., 680.));
        let action = |palette: &mut Palette, input, active| palette.frame(&ui, input, active);
        assert_eq!(action(&mut palette, Input::default(), 0), Event::World);
        assert_eq!(
            action(
                &mut palette,
                Input {
                    toggle: true,
                    clicked: Some(ui.slot(0).center()),
                    ..Input::default()
                },
                0
            ),
            Event::Opened
        );
        assert!(palette.slots[4].is_none());
        assert_eq!(
            action(
                &mut palette,
                Input {
                    clicked: Some(ui.slot(35).center()),
                    ..Input::default()
                },
                0
            ),
            Event::Consumed
        );
        assert!(matches!(
            action(
                &mut palette,
                Input {
                    clicked: Some(ui.slot(0).center()),
                    ..Input::default()
                },
                0
            ),
            Event::Chosen(4)
        ));
        assert_eq!(
            palette.slots[4]
                .and_then(Selection::shared)
                .unwrap()
                .atomic_key(),
            "atomic:black_concrete"
        );
        assert!(matches!(
            palette.slots[0],
            Some(Selection::Legacy(Material::Grass))
        ));
        assert!(matches!(
            palette.slots[1],
            Some(Selection::Legacy(Material::Dirt))
        ));
        assert!(matches!(
            palette.slots[2],
            Some(Selection::Legacy(Material::Stone))
        ));
        assert!(matches!(
            palette.slots[3],
            Some(Selection::Legacy(Material::Wood))
        ));
        assert_eq!(
            action(
                &mut palette,
                Input {
                    move_focus: 1,
                    accept: true,
                    ..Input::default()
                },
                6
            ),
            Event::Chosen(6)
        );
        assert_eq!(
            palette.slots[6]
                .and_then(Selection::shared)
                .unwrap()
                .atomic_key(),
            "atomic:black_terracotta"
        );
        assert_eq!(
            action(
                &mut palette,
                Input {
                    escape: true,
                    clicked: Some(ui.slot(0).center()),
                    ..Input::default()
                },
                6
            ),
            Event::Closed
        );
        assert!(!palette.is_open());
        assert_eq!(action(&mut palette, Input::default(), 6), Event::World);
    }
}

use crate::{
    Material,
    render_assets::{GpuArt, Source},
    shared_cubes::{CubeEntry, CubeRegistry, Face},
};
use macroquad::prelude::*;

const COLS: usize = 6;
const CELLS: usize = 36;
const LOCKED: usize = Material::ALL.len();
const SIZE: Vec2 = vec2(384., 432.);

#[derive(Clone, Copy)]
pub(crate) enum Selection {
    Legacy(Material),
    Shared(&'static CubeEntry),
}
impl Selection {
    pub(crate) fn shared(self) -> Option<&'static CubeEntry> {
        match self {
            Self::Shared(cube) => Some(cube),
            Self::Legacy(_) => None,
        }
    }
    pub(crate) fn label(self, russian: bool) -> String {
        match self {
            Self::Legacy(kind) => kind.label().to_string(),
            Self::Shared(cube) => {
                let path = cube
                    .atomic_key()
                    .strip_prefix("atomic:")
                    .expect("qualified cube key");
                if !russian {
                    return path.replace('_', " ");
                }
                if path == "terracotta" {
                    return "Керамика".into();
                }
                let family = cube.family_name();
                let color = path
                    .strip_suffix(family)
                    .and_then(|s| s.strip_suffix('_'))
                    .expect("qualified cube family");
                let (male, female) = match color {
                    "black" => ("Чёрный", "Чёрная"),
                    "blue" => ("Синий", "Синяя"),
                    "brown" => ("Коричневый", "Коричневая"),
                    "cyan" => ("Бирюзовый", "Бирюзовая"),
                    "gray" => ("Серый", "Серая"),
                    "green" => ("Зелёный", "Зелёная"),
                    "light_blue" => ("Голубой", "Голубая"),
                    "light_gray" => ("Светло-серый", "Светло-серая"),
                    "lime" => ("Лаймовый", "Лаймовая"),
                    "magenta" => ("Пурпурный", "Пурпурная"),
                    "orange" => ("Оранжевый", "Оранжевая"),
                    "pink" => ("Розовый", "Розовая"),
                    "purple" => ("Фиолетовый", "Фиолетовая"),
                    "red" => ("Красный", "Красная"),
                    "white" => ("Белый", "Белая"),
                    "yellow" => ("Жёлтый", "Жёлтая"),
                    _ => return path.replace('_', " "),
                };
                if family == "concrete" {
                    format!("{male} бетон")
                } else {
                    format!("{female} керамика")
                }
            }
        }
    }
}

pub(crate) struct Layout {
    panel: Rect,
    scale: f32,
}
impl Layout {
    pub(crate) fn new(window: Vec2) -> Self {
        let scale = (window.x / 416.).min(window.y / 464.).clamp(0., 2.);
        let dims = SIZE * scale;
        let o = (window - dims) * 0.5;
        Self {
            panel: Rect::new(o.x, o.y, dims.x, dims.y),
            scale,
        }
    }
    fn slot(&self, n: usize) -> Rect {
        let s = self.scale;
        Rect::new(
            self.panel.x + (36. + (n % COLS) as f32 * 52.) * s,
            self.panel.y + (64. + (n / COLS) as f32 * 52.) * s,
            46. * s,
            46. * s,
        )
    }
    fn at(&self, at: Vec2) -> Option<usize> {
        (0..CELLS).find(|&i| {
            let r = self.slot(i);
            at.x >= r.x && at.y >= r.y && at.x < r.right() && at.y < r.bottom()
        })
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Input {
    pub toggle: bool,
    pub escape: bool,
    pub clicked: Option<Vec2>,
    pub move_focus: i32,
    pub accept: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Event {
    World,
    Opened,
    Closed,
    Consumed,
    Chosen(usize),
}

pub(crate) struct Palette {
    pub(crate) slots: [Option<Selection>; 9],
    rows: Vec<&'static CubeEntry>,
    open: bool,
    focus: usize,
}
impl Palette {
    pub(crate) fn new() -> Self {
        let rows: Vec<_> = CubeRegistry::embedded().entries().collect();
        assert!(!rows.is_empty() && rows.len() <= CELLS);
        Self {
            slots: std::array::from_fn(|i| Material::ALL.get(i).copied().map(Selection::Legacy)),
            rows,
            open: false,
            focus: 0,
        }
    }
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }
    pub(crate) fn frame(&mut self, layout: &Layout, input: Input, selected: usize) -> Event {
        if !self.open {
            if !input.toggle {
                return Event::World;
            }
            self.open = true;
            return Event::Opened;
        }
        if input.escape || input.toggle {
            self.open = false;
            return Event::Closed;
        }
        self.focus = (self.focus as i32)
            .saturating_add(input.move_focus)
            .clamp(0, self.rows.len() as i32 - 1) as usize;
        let row = if let Some(at) = input.clicked {
            layout.at(at)
        } else {
            input.accept.then_some(self.focus)
        };
        let Some((i, cube)) = row.and_then(|i| self.rows.get(i).map(|&cube| (i, cube))) else {
            return Event::Consumed;
        };
        self.focus = i;
        let slot = if (LOCKED..self.slots.len()).contains(&selected) {
            selected
        } else {
            (LOCKED..self.slots.len())
                .find(|&i| self.slots[i].is_none())
                .unwrap_or(LOCKED)
        };
        self.slots[slot] = Some(Selection::Shared(cube));
        Event::Chosen(slot)
    }
    pub(crate) fn draw(
        &self,
        layout: &Layout,
        hover: Vec2,
        textures: &GpuArt,
        russian: bool,
        font: Option<&Font>,
    ) {
        if !self.open || layout.scale <= 0. {
            return;
        }
        let r = layout.panel;
        let s = layout.scale;
        let draw_label = |text: &str, x: f32, y: f32, size: f32, color: Color| {
            draw_text_ex(
                text,
                x,
                y,
                TextParams {
                    font,
                    font_size: size.round().max(1.) as u16,
                    color,
                    ..Default::default()
                },
            );
        };
        let focused = layout
            .at(hover)
            .filter(|&i| i < self.rows.len())
            .unwrap_or(self.focus);
        let lavender = Color::from_rgba(194, 173, 246, 255);
        draw_rectangle(
            0.,
            0.,
            screen_width(),
            screen_height(),
            Color::from_rgba(12, 10, 17, 142),
        );
        draw_rectangle(
            r.x,
            r.y + 4. * s,
            r.w,
            r.h,
            Color::from_rgba(12, 10, 17, 178),
        );
        draw_rectangle(r.x, r.y, r.w, r.h, Color::from_rgba(50, 46, 61, 255));
        draw_rectangle_lines(
            r.x,
            r.y,
            r.w,
            r.h,
            2. * s,
            Color::from_rgba(116, 105, 144, 255),
        );
        draw_label(
            if russian {
                "Инвентарь творчества"
            } else {
                "Creative inventory"
            },
            r.x + 36. * s,
            r.y + 30. * s,
            23. * s,
            WHITE,
        );
        draw_label(
            if russian {
                "Бетон и керамика · 33 блока"
            } else {
                "Concrete and terracotta · 33 blocks"
            },
            r.x + 36. * s,
            r.y + 49. * s,
            15. * s,
            LIGHTGRAY,
        );
        for i in 0..CELLS {
            let q = layout.slot(i);
            let color = if i == focused {
                Color::from_rgba(89, 73, 113, 255)
            } else {
                Color::from_rgba(33, 30, 42, 255)
            };
            draw_rectangle(q.x, q.y, q.w, q.h, color);
            draw_rectangle_lines(
                q.x,
                q.y,
                q.w,
                q.h,
                s,
                if i == focused { lavender } else { GRAY },
            );
            if let Some(&cube) = self.rows.get(i) {
                draw_texture(cube, textures, q.center(), 27. * s);
            }
        }
        if let Some(&cube) = self.rows.get(focused) {
            let label = Selection::Shared(cube).label(russian);
            let provenance = match textures
                .shared_face(cube.texture(Face::PositiveY))
                .map(|(_, _, source)| source)
            {
                Some(Source::Own) if russian => "Своя текстура",
                Some(Source::Own) => "Own texture",
                Some(Source::LocalPack) if russian => "Локальный набор",
                Some(Source::LocalPack) => "Local pack",
                _ if russian => "Временная текстура",
                _ => "Placeholder texture",
            };
            draw_label(
                &format!("{label} · {provenance}"),
                r.x + 36. * s,
                r.y + 390. * s,
                15. * s,
                WHITE,
            );
        }
        draw_label(
            if russian {
                "Щелчок: в панель   E / Esc: закрыть"
            } else {
                "Click: add to hotbar   E / Esc: close"
            },
            r.x + 36. * s,
            r.y + 413. * s,
            15. * s,
            LIGHTGRAY,
        );
    }
}

pub(crate) fn draw_texture(cube: &CubeEntry, textures: &GpuArt, center: Vec2, side: f32) {
    if let Some((_, tex, _)) = textures.shared_face(cube.texture(Face::PositiveY)) {
        draw_texture_ex(
            tex,
            center.x - side * 0.5,
            center.y - side * 0.5,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::splat(side)),
                ..Default::default()
            },
        );
    }
}
