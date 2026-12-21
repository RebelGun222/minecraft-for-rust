//! Windowed, isolated container lesson using Atomic art and existing view options.
use crate::crate_practice::{Grab, Session};
use crate::movement::Player;
use crate::render_assets::{ArtInput, GpuArt};
use crate::rules::GridStack;
use crate::{Cell, ClientView, Material, ReturnChoice, World, app, client_nav, hit};
use macroquad::prelude::*;
use std::path::Path;

const CHEST: Cell = [0, 1, 3];
const COLS: usize = 9;
const PANEL: Vec2 = vec2(510., 320.);
const UNIT: f32 = 52.;
const CELL: f32 = 48.;

struct Layout {
    panel: Rect,
    scale: f32,
}
impl Layout {
    fn new(w: f32, h: f32, preference: u16) -> Self {
        let fit = ((w - 12.) / PANEL.x).min((h - 12.) / PANEL.y).max(0.01);
        let scale = fit.min(f32::from(preference.clamp(85, 115)) / 100.);
        let size = PANEL * scale;
        let panel = Rect::new((w - size.x) / 2., (h - size.y) / 2., size.x, size.y);
        Self { panel, scale }
    }
    fn point(&self, x: f32, y: f32) -> Vec2 {
        self.panel.point() + vec2(x, y) * self.scale
    }
    fn cell(&self, col: usize, row_y: f32) -> Rect {
        let at = self.point(23. + UNIT * col as f32, row_y);
        Rect::new(at.x, at.y, CELL * self.scale, CELL * self.scale)
    }
    fn slot(&self, i: usize) -> Rect {
        self.cell(i % COLS, 65. + UNIT * (i / COLS) as f32)
    }
    fn hotbar(&self, i: usize) -> Rect {
        self.cell(i, 246.)
    }
    fn case_at(&self, p: Vec2) -> Option<usize> {
        (0..27).find(|&index| self.slot(index).contains(p))
    }
    fn write(&self, font: &Font, text: &str, x: f32, y: f32, size: u16, color: Color) {
        let loc = self.point(x, y);
        write(font, text, loc.x, loc.y, size, self.scale, color);
    }
}

fn write(font: &Font, text: &str, x: f32, y: f32, size: u16, scale: f32, color: Color) {
    draw_text_ex(
        text,
        x,
        y,
        TextParams {
            font: Some(font),
            font_size: size,
            font_scale: scale,
            color,
            ..Default::default()
        },
    );
}

fn move_focus(index: usize, key: KeyCode) -> usize {
    let x = index % COLS;
    let y = index / COLS;
    match key {
        KeyCode::Tab => (index + 1) % 27,
        KeyCode::Left => y * COLS + (x + 8) % COLS,
        KeyCode::Right => y * COLS + (x + 1) % COLS,
        KeyCode::Up => ((y + 2) % 3) * COLS + x,
        KeyCode::Down => ((y + 1) % 3) * COLS + x,
        _ => index,
    }
}

fn room() -> World {
    let mut world = World::starter();
    assert!(world.place(CHEST, Material::Planks));
    world
}
fn direction(yaw: f32, pitch: f32) -> Vec3 {
    vec3(
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        -yaw.cos() * pitch.cos(),
    )
}
fn target(world: &World, eye: Vec3, yaw: f32, pitch: f32) -> Option<Cell> {
    hit(world, eye.to_array(), direction(yaw, pitch).to_array(), 4.5).map(|p| p.0)
}
fn copy(ru: bool, a: &str, b: &str) -> String {
    (if ru { a } else { b }).into()
}
fn item_info(key: &str, ru: bool) -> (&'static str, &'static str, Color) {
    let (a, b, glyph, rgba) = match key {
        "minecraft:iron_ingot" => ("Железный слиток", "Iron ingot", "Fe", [199, 205, 217, 255]),
        "minecraft:bread" => ("Хлеб", "Bread", "Br", [237, 177, 108, 255]),
        "minecraft:iron_helmet" => ("Железный шлем", "Iron helmet", "Hm", [167, 193, 224, 255]),
        "minecraft:emerald" => ("Изумруд", "Emerald", "Em", [122, 224, 155, 255]),
        _ => ("Неизвестно", "Unknown", "?", [230, 150, 150, 255]),
    };
    (
        if ru { a } else { b },
        glyph,
        Color::from_rgba(rgba[0], rgba[1], rgba[2], rgba[3]),
    )
}
fn marker(font: &Font, bar: Rect, stack: Option<&GridStack>, scale: f32, focus: bool, hover: bool) {
    draw_rectangle(
        bar.x,
        bar.y,
        bar.w,
        bar.h,
        Color::from_rgba(54, 51, 65, 252),
    );
    draw_rectangle_lines(
        bar.x,
        bar.y,
        bar.w,
        bar.h,
        if focus { 2. * scale } else { scale },
        if focus || hover {
            Color::from_rgba(196, 181, 253, 255)
        } else {
            Color::from_rgba(83, 79, 97, 255)
        },
    );
    if let Some(stack) = stack {
        let (_, symbol, color) = item_info(&stack.item, false);
        let c = bar.center();
        draw_poly(
            c.x,
            c.y - 2. * scale,
            6,
            14. * scale,
            30.,
            Color::from_rgba(29, 27, 38, 255),
        );
        write(
            font,
            symbol,
            c.x - 8. * scale,
            c.y + 3. * scale,
            13,
            scale,
            color,
        );
        if stack.count > 1 {
            write(
                font,
                &stack.count.to_string(),
                bar.x + 3. * scale,
                bar.bottom() - 3. * scale,
                11,
                scale,
                WHITE,
            );
        }
    }
}
fn chest_skin(highlight: bool, open: bool) {
    let c = vec3(
        CHEST[0] as f32 + 0.5,
        CHEST[1] as f32,
        CHEST[2] as f32 + 0.5,
    );
    let amber = Color::from_rgba(190, 129, 68, 255);
    let dark = Color::from_rgba(75, 43, 29, 255);
    let brass = Color::from_rgba(245, 201, 111, 255);
    draw_cube(c + vec3(0., 0.31, 0.), vec3(0.84, 0.62, 0.84), None, dark);
    draw_cube(c + vec3(0., 0.37, 0.), vec3(0.86, 0.40, 0.86), None, amber);
    if open {
        draw_cube(
            c + vec3(0., 0.87, -0.37),
            vec3(0.84, 0.49, 0.13),
            None,
            amber,
        );
    } else {
        draw_cube(c + vec3(0., 0.65, 0.), vec3(0.89, 0.18, 0.89), None, amber);
    }
    for x in [-0.29, 0.29] {
        draw_cube(
            c + vec3(x, 0.36, 0.44),
            vec3(0.075, 0.54, 0.035),
            None,
            dark,
        );
    }
    draw_cube(
        c + vec3(0., 0.54, 0.452),
        vec3(0.13, 0.14, 0.055),
        None,
        brass,
    );
    if highlight {
        draw_cube_wires(c + vec3(0., 0.385, 0.), vec3(0.92, 0.79, 0.92), WHITE);
    }
}
fn cursor(captured: bool) {
    set_cursor_grab(captured);
    show_mouse(!captured);
}

pub async fn play(path: &Path, view: ClientView, art: ArtInput, font: &Font) {
    let mut state = match Session::open(path) {
        Ok(state) => state,
        Err(e) => {
            app::error_screen(&format!("Container practice: {e}")).await;
            return;
        }
    };
    let world = room();
    let textures = GpuArt::new(&art, None);
    // The crate has its own mesh but the shared movement and aim can still
    // collide with/target the single practice cell.
    let floor = app::mesh(&World::starter(), &textures);
    let mut player = Player::spawn(&world);
    let (mut yaw, mut pitch) = (0_f32, -0.55_f32);
    let (mut captured, mut overlay, mut resume) = (false, false, false);
    let mut focus = 0;
    let mut note = String::new();
    let ru = view.russian;
    cursor(false);
    eprintln!("Atomic crate: room ready");
    next_frame().await;
    loop {
        let esc = is_key_pressed(KeyCode::Escape);
        let interact = is_key_pressed(KeyCode::E);
        let mut switched = false;
        if overlay {
            if esc || interact {
                overlay = false;
                captured = resume;
                cursor(captured);
                switched = true;
            }
        } else if esc {
            switched = true;
            if captured {
                captured = false;
                cursor(false);
            } else {
                match client_nav::ask_return(view).await {
                    ReturnChoice::Stay => {}
                    ReturnChoice::Leave => return,
                    ReturnChoice::Save => match state.save() {
                        Ok(()) => return,
                        Err(e) => {
                            eprintln!("Atomic crate: save error ({e})");
                            note = copy(
                                ru,
                                "Не сохранено; прежний файл не меняли",
                                "Not saved; previous file left unchanged",
                            );
                        }
                    },
                }
            }
        } else if is_key_pressed(KeyCode::Enter) && !captured {
            captured = true;
            cursor(true);
            switched = true;
        }
        if captured && !overlay && !switched {
            let d = mouse_delta_position();
            yaw = (yaw - d.x * screen_width() * 0.0016).rem_euclid(std::f32::consts::TAU);
            pitch = (pitch + d.y * screen_height() * 0.0016).clamp(-1.54, 1.54);
            let axis =
                |a, b| f32::from(u8::from(is_key_down(a))) - f32::from(u8::from(is_key_down(b)));
            let flat = vec3(yaw.sin(), 0., -yaw.cos());
            let move_dir = flat * axis(KeyCode::W, KeyCode::S)
                + flat.cross(Vec3::Y) * axis(KeyCode::D, KeyCode::A);
            player.tick(
                &world,
                move_dir,
                is_key_pressed(KeyCode::Space),
                get_frame_time(),
            );
        }
        let eye = player.eye();
        let on_chest = target(&world, eye, yaw, pitch) == Some(CHEST);
        if !overlay && !switched && interact {
            if on_chest {
                let was_generated = state.contents().is_some();
                match state.open_crate() {
                    Ok(()) => {
                        overlay = true;
                        resume = captured;
                        captured = false;
                        cursor(false);
                        focus = state
                            .contents()
                            .unwrap()
                            .iter()
                            .position(Option::is_some)
                            .unwrap_or(0);
                        switched = true;
                        note.clear();
                        eprintln!(
                            "Atomic crate: opened {}",
                            if was_generated { "existing" } else { "first" }
                        );
                    }
                    Err(e) => {
                        eprintln!("Atomic crate: open failure ({e})");
                        note = copy(ru, "Сундук не удалось открыть", "Could not open the chest");
                    }
                }
            } else {
                note = copy(
                    ru,
                    "Наведи прицел на сундук",
                    "Aim the crosshair at the chest",
                );
            }
        }

        let layout = Layout::new(screen_width(), screen_height(), view.menu_scale);
        let mouse = Vec2::from(mouse_position());
        let hover = overlay.then(|| layout.case_at(mouse)).flatten();
        if overlay && !switched {
            if let Some(key) = [
                KeyCode::Tab,
                KeyCode::Left,
                KeyCode::Right,
                KeyCode::Up,
                KeyCode::Down,
            ]
            .into_iter()
            .find(|&k| is_key_pressed(k))
            {
                focus = move_focus(focus, key);
            }
            let motion = if is_mouse_button_pressed(MouseButton::Left) {
                hover.map(|i| (i, Grab::Whole, "mouse"))
            } else if is_mouse_button_pressed(MouseButton::Right) {
                hover.map(|i| (i, Grab::One, "mouse"))
            } else if is_key_pressed(KeyCode::Enter) {
                Some((focus, Grab::Whole, "key"))
            } else if is_key_pressed(KeyCode::Space) {
                Some((focus, Grab::One, "key"))
            } else {
                None
            };
            if let Some((index, grab, input)) = motion {
                focus = index;
                note = match state.take(index, grab) {
                    Ok(Some(s)) => {
                        let (name, ..) = item_info(&s.item, ru);
                        eprintln!(
                            "Atomic crate: took {} from slot {} via {}",
                            s.count, index, input
                        );
                        format!("{name} ×{}", s.count)
                    }
                    Ok(None) => copy(ru, "Пустая ячейка", "Empty slot"),
                    Err(e) => {
                        eprintln!("Atomic crate: failed transfer ({e})");
                        copy(
                            ru,
                            "Не перенесено; проверь место",
                            "Not transferred; check available space",
                        )
                    }
                }
            }
        }
        if !switched && is_key_pressed(KeyCode::F5) {
            note = match state.save() {
                Ok(()) => {
                    eprintln!("Atomic crate: saved");
                    copy(ru, "Урок сохранён", "Practice room saved")
                }
                Err(e) => {
                    eprintln!("Atomic crate: save error ({e})");
                    copy(
                        ru,
                        "Не сохранено; прежний файл не меняли",
                        "Not saved; previous file left unchanged",
                    )
                }
            };
        }

        clear_background(Color::from_rgba(110, 150, 178, 255));
        set_camera(&view.camera(eye, direction(yaw, pitch)));
        for mesh in &floor {
            draw_mesh(mesh);
        }
        chest_skin(on_chest && !overlay, overlay);
        set_default_camera();
        if overlay {
            draw_rectangle(
                0.,
                0.,
                screen_width(),
                screen_height(),
                Color::from_rgba(13, 12, 19, 130),
            );
            let r = layout.panel;
            draw_rectangle(r.x, r.y, r.w, r.h, Color::from_rgba(30, 27, 38, 255));
            draw_rectangle_lines(
                r.x,
                r.y,
                r.w,
                r.h,
                2. * layout.scale,
                Color::from_rgba(95, 89, 112, 255),
            );
            layout.write(
                font,
                &copy(ru, "Учебный сундук", "Practice chest"),
                23.,
                28.,
                21,
                WHITE,
            );
            layout.write(
                font,
                &copy(
                    ru,
                    "Клик / Enter: стек · ПКМ / Пробел: 1 · Esc: закрыть",
                    "Click / Enter: stack · RMB / Space: 1 · Esc: close",
                ),
                23.,
                50.,
                14,
                LIGHTGRAY,
            );
            for (i, stack) in state.contents().unwrap().iter().enumerate() {
                marker(
                    font,
                    layout.slot(i),
                    stack.as_ref(),
                    layout.scale,
                    focus == i,
                    hover == Some(i),
                );
            }
            layout.write(
                font,
                &copy(ru, "Панель предметов", "Hotbar"),
                23.,
                233.,
                15,
                WHITE,
            );
            let hovered_name = state.contents().unwrap()[hover.unwrap_or(focus)]
                .as_ref()
                .map(|x| item_info(&x.item, ru).0);
            layout.write(
                font,
                hovered_name.unwrap_or(&note),
                182.,
                233.,
                15,
                Color::from_rgba(207, 196, 243, 255),
            );
            for (i, stack) in state.hotbar().iter().enumerate() {
                marker(
                    font,
                    layout.hotbar(i),
                    stack.as_ref(),
                    layout.scale,
                    false,
                    false,
                );
            }
            layout.write(font, &note, 23., 312., 13, LIGHTGRAY);
        } else {
            let center = vec2(screen_width() / 2., screen_height() / 2.);
            draw_line(center.x - 6., center.y, center.x + 6., center.y, 2., WHITE);
            draw_line(center.x, center.y - 6., center.x, center.y + 6., 2., WHITE);
            draw_rectangle(
                10.,
                10.,
                (screen_width() - 20.).min(500.),
                68.,
                Color::from_rgba(20, 19, 28, 230),
            );
            write(
                font,
                &copy(
                    ru,
                    "Учебный сундук · E открыть · F5 сохранить",
                    "Practice chest · E open · F5 save",
                ),
                22.,
                34.,
                17,
                1.,
                WHITE,
            );
            let scale = (screen_width() / (COLS as f32 * UNIT + 12.)).min(1.);
            let full = UNIT * COLS as f32 * scale;
            for (i, stack) in state.hotbar().iter().enumerate() {
                let slot = Rect::new(
                    (screen_width() - full) / 2. + UNIT * i as f32 * scale,
                    screen_height() - CELL * scale - 12.,
                    CELL * scale,
                    CELL * scale,
                );
                marker(font, slot, stack.as_ref(), scale, false, false);
            }
            let controls = if captured {
                copy(
                    ru,
                    "WASD движение · Esc освобождает курсор",
                    "WASD move · Esc releases the cursor",
                )
            } else {
                copy(
                    ru,
                    "Enter захватить курсор · Esc меню",
                    "Enter captures the cursor · Esc menu",
                )
            };
            write(
                font,
                if note.is_empty() { &controls } else { &note },
                22.,
                58.,
                15,
                1.,
                LIGHTGRAY,
            );
        }
        next_frame().await;
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_hit_areas_do_not_overlap_at_screen_sizes_and_scales() {
        for (w, h) in [(640., 400.), (1000., 680.), (1920., 1080.)] {
            for scale in [85, 100, 115] {
                let layout = Layout::new(w, h, scale);
                assert!(layout.panel.x >= 0. && layout.panel.y >= 0.);
                assert!(layout.panel.right() <= w && layout.panel.bottom() <= h);
                for i in 0..27 {
                    let cell = layout.slot(i);
                    assert_eq!(layout.case_at(cell.center()), Some(i));
                }
                for i in 0..9 {
                    assert_eq!(layout.case_at(layout.hotbar(i).center()), None);
                }
                assert_eq!(layout.case_at(layout.panel.point()), None);
                assert_eq!(
                    layout.case_at(vec2(layout.slot(0).right(), layout.slot(0).bottom())),
                    None
                );
            }
        }
    }

    #[test]
    fn normal_spawn_is_in_range_and_points_at_the_practice_chest() {
        let room = room();
        let player = Player::spawn(&room);
        assert_eq!(target(&room, player.eye(), 0., -0.55), Some(CHEST));
        assert_ne!(
            target(&room, player.eye(), std::f32::consts::PI, -0.55),
            Some(CHEST)
        );
    }

    #[test]
    fn keyboard_focus_can_reach_all_27_cells_and_wraps_consistently() {
        assert_eq!(move_focus(26, KeyCode::Tab), 0);
        assert_eq!(move_focus(0, KeyCode::Left), 8);
        assert_eq!(move_focus(8, KeyCode::Right), 0);
        assert_eq!(move_focus(18, KeyCode::Down), 0);
        assert_eq!(move_focus(0, KeyCode::Up), 18);
        assert_eq!(move_focus(19, KeyCode::Escape), 19);
    }
}
