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
    fn removed_header_buttons_are_inert_and_real_scroll_preserves_choices() {
        let ui=Layout::new(vec2(1000.,680.));
        let mut palette=Palette::new();
        assert_eq!(palette.frame(&ui,Input{toggle:true,..Default::default()},4),Event::Opened);
        let before=palette.slots;
        for x in [67.,37.]{
            let point=vec2(ui.panel.right()-x*ui.scale,ui.panel.y+47.*ui.scale);
            assert_eq!(palette.frame(&ui,Input{clicked:Some(point),..Default::default()},4),Event::Consumed);
            assert_eq!(palette.page,0);
            assert!(palette.slots.iter().zip(before).all(|(a,b)| match (a,b){
                (None,None)=>true,
                (Some(Selection::Legacy(a)),Some(Selection::Legacy(b)))=>*a==b,
                (Some(Selection::Shared(a)),Some(Selection::Shared(b)))=>a.atomic_key()==b.atomic_key(),
                _=>false
            }));
        }
        for page in 1..palette.pages.len(){
            palette.frame(&ui,Input{page_delta:1,..Default::default()},4);
            assert_eq!(palette.page,page);
        }
        assert_eq!(palette.pages.iter().map(Vec::len).sum::<usize>(),99);
    }

    #[test]
    fn expansion_page_keeps_legacy_order_and_selects_every_new_identity() {
        let ui = Layout::new(vec2(1000., 680.));
        let mut palette = Palette::new();
        assert_eq!(palette.pages[0].len(), 33);
        assert_eq!(palette.pages[1].len(), 32);
        assert_eq!(palette.pages[0][0].atomic_key(), "atomic:black_concrete");
        assert_eq!(
            palette.frame(
                &ui,
                Input {
                    toggle: true,
                    ..Default::default()
                },
                0
            ),
            Event::Opened
        );
        assert_eq!(
            palette.frame(
                &ui,
                Input {
                    page_delta: 1,
                    ..Default::default()
                },
                0
            ),
            Event::Consumed
        );
        assert_eq!(palette.page, 1);
        assert!(palette.slots[4].is_none());
        for i in 0..palette.pages[1].len() {
            let expected = palette.pages[1][i].atomic_key();
            assert_eq!(
                palette.frame(
                    &ui,
                    Input {
                        clicked: Some(ui.slot(i).center()),
                        ..Default::default()
                    },
                    4
                ),
                Event::Chosen(4)
            );
            assert_eq!(
                palette.slots[4].unwrap().shared().unwrap().atomic_key(),
                expected
            );
        }
        assert_eq!(
            palette.frame(
                &ui,
                Input {
                    clicked: Some(ui.slot(32).center()),
                    ..Default::default()
                },
                4
            ),
            Event::Consumed
        );
        assert_eq!(
            palette.frame(
                &ui,
                Input {
                    page_delta: -1,
                    ..Default::default()
                },
                4
            ),
            Event::Consumed
        );
        assert_eq!(palette.page, 0);
        assert_eq!(
            palette.frame(
                &ui,
                Input {
                    accept: true,
                    ..Default::default()
                },
                4
            ),
            Event::Chosen(4)
        );
        assert_eq!(
            palette.slots[4].unwrap().shared().unwrap().atomic_key(),
            "atomic:black_concrete"
        );
    }

    #[test]
    fn third_page_all_cells_at_every_supported_window_size() {
        for (w, h) in [(240., 360.), (1000., 680.), (1920., 1080.)] {
            let ui = Layout::new(vec2(w, h));
            let mut p = Palette::new();
            assert_eq!(
                p.pages.iter().map(Vec::len).collect::<Vec<_>>(),
                [33, 32, 34]
            );
            assert_eq!(
                p.frame(
                    &ui,
                    Input {
                        toggle: true,
                        ..Default::default()
                    },
                    0
                ),
                Event::Opened
            );
            for _ in 0..2 {
                assert_eq!(
                    p.frame(
                        &ui,
                        Input {
                            page_delta: 1,
                            ..Default::default()
                        },
                        0
                    ),
                    Event::Consumed
                );
            }
            assert_eq!(p.page, 2);
            assert!(p.slots[4].is_none());
            for i in 0..34 {
                let row = p.pages[2][i];
                assert_eq!(
                    p.frame(
                        &ui,
                        Input {
                            clicked: Some(ui.slot(i).center()),
                            ..Default::default()
                        },
                        4
                    ),
                    Event::Chosen(4)
                );
                assert_eq!(
                    p.slots[4].unwrap().shared().unwrap().atomic_key(),
                    row.atomic_key()
                );
                assert!(
                    Selection::Shared(row)
                        .label(true)
                        .chars()
                        .any(|c| ('А'..='я').contains(&c))
                );
            }
            let last = p.slots[4].unwrap().shared().unwrap().atomic_key();
            for i in 34..36 {
                assert_eq!(
                    p.frame(
                        &ui,
                        Input {
                            clicked: Some(ui.slot(i).center()),
                            ..Default::default()
                        },
                        4
                    ),
                    Event::Consumed
                );
                assert_eq!(p.slots[4].unwrap().shared().unwrap().atomic_key(), last);
            }
            assert_eq!(
                p.frame(
                    &ui,
                    Input {
                        page_delta: 1,
                        ..Default::default()
                    },
                    4
                ),
                Event::Consumed
            );
            assert_eq!(p.page, 2);
            assert_eq!(
                p.frame(
                    &ui,
                    Input {
                        page_delta: -1,
                        ..Default::default()
                    },
                    4
                ),
                Event::Consumed
            );
            assert_eq!(p.page, 1);
            assert_eq!(
                p.frame(
                    &ui,
                    Input {
                        page_delta: -1,
                        ..Default::default()
                    },
                    4
                ),
                Event::Consumed
            );
            assert_eq!(p.page, 0);
            assert_eq!(p.pages[0][0].atomic_key(), "atomic:black_concrete");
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
            Self::Legacy(kind) => kind.creative_label(russian).to_owned(),
            Self::Shared(cube) => {
                let path = cube
                    .atomic_key()
                    .strip_prefix("atomic:")
                    .expect("qualified cube key");
                if !russian {
                    return path.replace('_', " ");
                }
                if let Some((ru, _, _)) = cube.masonry_visual() {
                    return ru.to_owned();
                }
                if path == "terracotta" {
                    return "Керамика".into();
                }
                let family = cube.family_name();
                if cube.is_expansion() && family != "wool" {
                    return match path {
                        "oak_planks" => "Дубовые доски",
                        "spruce_planks" => "Еловые доски",
                        "birch_planks" => "Берёзовые доски",
                        "jungle_planks" => "Тропические доски",
                        "acacia_planks" => "Акациевые доски",
                        "cherry_planks" => "Вишнёвые доски",
                        "dark_oak_planks" => "Доски тёмного дуба",
                        "pale_oak_planks" => "Доски бледного дуба",
                        "mangrove_planks" => "Мангровые доски",
                        "poplar_planks" => "Тополевые доски",
                        "bamboo_planks" => "Бамбуковые доски",
                        "crimson_planks" => "Багровые доски",
                        "warped_planks" => "Искажённые доски",
                        "stone_bricks" => "Каменные кирпичи",
                        "mossy_stone_bricks" => "Замшелые кирпичи",
                        "cracked_stone_bricks" => "Потрескавшиеся кирпичи",
                        "chiseled_stone_bricks" => "Резные каменные кирпичи",
                        _ => path,
                    }
                    .to_owned();
                }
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
                } else if family == "wool" {
                    format!("{female} шерсть")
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
    pub(crate) fn contains(&self, point: Vec2) -> bool {
        self.panel.contains(point)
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
    pub page_delta: i32,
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
    pages: Vec<Vec<&'static CubeEntry>>,
    page: usize,
    open: bool,
    focus: usize,
}
impl Palette {
    pub(crate) fn new() -> Self {
        // Preserve the established group boundaries; split future groups into
        // bounded pages automatically instead of throwing away overflow rows.
        let mut pages = Vec::new();
        let mut groups = std::collections::BTreeMap::<u8, Vec<&'static CubeEntry>>::new();
        for row in CubeRegistry::embedded().entries() {
            groups.entry(row.creative_version()).or_default().push(row);
        }
        for rows in groups.values() {
            pages.extend(rows.chunks(CELLS).map(|page| page.to_vec()));
        }
        assert!(
            pages
                .iter()
                .all(|rows| !rows.is_empty() && rows.len() <= CELLS)
        );
        Self {
            slots: std::array::from_fn(|i| Material::ALL.get(i).copied().map(Selection::Legacy)),
            pages,
            page: 0,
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
        // Creative's real scroll/key navigation keeps every admitted cube
        // accessible; the old authored header < > page hit regions are gone.
        // Ignore simultaneous scroll while handling a real item click.
        let delta=if input.clicked.is_none(){input.page_delta}else{0};
        if delta != 0 {
            self.page = (self.page as i32)
                .saturating_add(delta)
                .clamp(0, self.pages.len() as i32 - 1) as usize;
            self.focus = 0;
            return Event::Consumed;
        }
        // Wheel and PageUp/PageDown; directional arrows still move within a page.
        let rows = &self.pages[self.page];
        self.focus = (self.focus as i32)
            .saturating_add(input.move_focus)
            .clamp(0, rows.len() as i32 - 1) as usize;
        let row = if let Some(at) = input.clicked {
            layout.at(at)
        } else {
            input.accept.then_some(self.focus)
        };
        let Some((i, cube)) = row.and_then(|i| rows.get(i).map(|&cube| (i, cube))) else {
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
        probe:bool,
    ) -> Option<serde_json::Value> {
        if !self.open || layout.scale <= 0. {
            return None;
        }
        let r = layout.panel;
        let s = layout.scale;
        let rows = &self.pages[self.page];
        let mut receipt=probe.then(||{let mut f=crate::container_probe264::Frame::new("creative","creative",russian);f.page(self.page,self.pages.len());f});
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
            .filter(|&i| i < rows.len())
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
        let category = match (russian, rows[0].creative_version()) {
            (true, 6) => "Бетон и керамика",
            (false, 6) => "Concrete / terracotta",
            (true, 7) => "Доски, кирпичи, шерсть",
            (false, 7) => "Planks / bricks / wool",
            (true, _) => "Камни и кладка",
            (false, _) => "Stone and masonry",
        };
        draw_label(
            &format!("{category} · {}/{}", self.page + 1, self.pages.len()),
            r.x + 36. * s,
            r.y + 49. * s,
            15. * s,
            LIGHTGRAY,
        );
        // Informational text, not a button or hit target.
        draw_label(if russian{"Колесо"}else{"Scroll"},r.right()-78.*s,r.y+49.*s,12.*s,LIGHTGRAY);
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
            if let Some(&cube) = rows.get(i) {
                draw_texture(cube, textures, q.center(), 27. * s);
                if let Some(f)=receipt.as_mut(){
                    f.slot(0,Some(i),"item","Creative block choice",q,cube.atomic_key(),i==focused);
                }
            }
        }
        if let Some(&cube) = rows.get(focused) {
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
            let label = if cube.creative_version() >= 8 {
                label
            } else {
                format!("{label} · {provenance}")
            };
            let text_size = if cube.creative_version() >= 8 {
                13.
            } else {
                15.
            };
            draw_label(
                &label,
                r.x + 36. * s,
                r.y + if cube.creative_version() >= 8 {
                    387. * s
                } else {
                    390. * s
                },
                text_size * s,
                WHITE,
            );
            if cube.creative_version() >= 8 {
                draw_label(
                    provenance,
                    r.x + 36. * s,
                    r.y + 401. * s,
                    11. * s,
                    LIGHTGRAY,
                );
            }
        }
        draw_label(
            if russian {
                "Щелчок: в панель   E / Esc: закрыть"
            } else {
                "Click: add to hotbar   E / Esc: close"
            },
            r.x + 36. * s,
            r.y + if rows[0].creative_version() >= 8 {
                420. * s
            } else {
                413. * s
            },
            15. * s,
            LIGHTGRAY,
        );
        receipt.map(|f|f.finish())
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
