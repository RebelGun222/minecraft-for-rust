use crate::{Material as BlockKind, Tile, World, hit, read_texture};
use macroquad::prelude::*;
use std::path::PathBuf;

pub fn config() -> Conf {
    Conf {
        window_title: "Atomic Client · prototype".into(),
        window_width: 1000,
        window_height: 680,
        ..Default::default()
    }
}

fn mesh(world: &World, textures: &[Texture2D]) -> Vec<Mesh> {
    let mut result = Vec::new();
    let new_mesh = |tex: &Texture2D| Mesh {
        vertices: Vec::new(),
        indices: Vec::new(),
        texture: Some(tex.clone()),
    };
    let mut buckets: Vec<_> = textures.iter().map(&new_mesh).collect();
    let faces = [
        (
            [1, 0, 0],
            [[1., 1., 0.], [1., 1., 1.], [1., 0., 1.], [1., 0., 0.]],
            0.79,
        ),
        (
            [-1, 0, 0],
            [[0., 1., 1.], [0., 1., 0.], [0., 0., 0.], [0., 0., 1.]],
            0.79,
        ),
        (
            [0, 1, 0],
            [[0., 1., 0.], [1., 1., 0.], [1., 1., 1.], [0., 1., 1.]],
            1.00,
        ),
        (
            [0, -1, 0],
            [[1., 0., 0.], [0., 0., 0.], [0., 0., 1.], [1., 0., 1.]],
            0.60,
        ),
        (
            [0, 0, 1],
            [[1., 1., 1.], [0., 1., 1.], [0., 0., 1.], [1., 0., 1.]],
            0.89,
        ),
        (
            [0, 0, -1],
            [[0., 1., 0.], [1., 1., 0.], [1., 0., 0.], [0., 0., 0.]],
            0.89,
        ),
    ];
    for [x, y, z] in world.cells() {
        let kind = world.material([x, y, z]).expect("mesh cell is occupied");
        for (dir, corners, light) in faces {
            if world.solid([x + dir[0], y + dir[1], z + dir[2]]) {
                continue;
            }
            let index = kind.tile(dir[1]) as usize;
            let m = &mut buckets[index];
            if m.vertices.len() >= 800 {
                result.push(std::mem::replace(m, new_mesh(&textures[index])));
            }
            let base = m.vertices.len() as u16;
            for (p, uv) in corners
                .into_iter()
                .zip([(0., 0.), (1., 0.), (1., 1.), (0., 1.)])
            {
                let position = vec3(x as f32 + p[0], y as f32 + p[1], z as f32 + p[2]);
                m.vertices.push(Vertex::new2(
                    position,
                    vec2(uv.0, uv.1),
                    Color::new(light, light, light, 1.),
                ));
            }
            m.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    result.extend(buckets.into_iter().filter(|m| !m.vertices.is_empty()));
    result
}

pub async fn error_screen(message: &str) {
    loop {
        clear_background(Color::from_rgba(24, 27, 38, 255));
        draw_text(
            "Atomic Client could not open the world",
            20.,
            46.,
            28.,
            WHITE,
        );
        draw_text(message, 20., 85., 18., LIGHTGRAY);
        draw_text("Esc: exit", 20., 120., 18., LIGHTGRAY);
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        next_frame().await;
    }
}

fn upload(pixels: &image::RgbaImage) -> Texture2D {
    let tex = Texture2D::from_rgba8(
        pixels.width() as u16,
        pixels.height() as u16,
        pixels.as_raw(),
    );
    tex.set_filter(FilterMode::Nearest);
    tex
}

pub async fn play(path: PathBuf, texture: Option<PathBuf>) {
    let mut world = match World::open(&path) {
        Ok(world) => world,
        Err(e) => {
            error_screen(&e.to_string()).await;
            return;
        }
    };
    let mut textures: Vec<_> = Tile::ALL
        .iter()
        .map(|tile| {
            let pixels = image::load_from_memory_with_format(tile.png(), image::ImageFormat::Png)
                .expect("verified embedded Atomic texture")
                .into_rgba8();
            upload(&pixels)
        })
        .collect();
    let mut status = String::new();
    if let Some(texture) = texture {
        match read_texture(&texture) {
            Ok(pixels) => textures[Tile::GrassTop as usize] = upload(&pixels),
            Err(_) => status = "ground.png could not be loaded; using bundled texture".into(),
        }
    }
    let mut selected = BlockKind::Grass;
    let mut player = crate::movement::Player::spawn(&world);
    let mut yaw = 0.0_f32;
    let mut pitch = -0.55_f32;
    let mut captured = false;
    let mut geometry = mesh(&world, &textures);
    loop {
        let mut just_grabbed = false;
        if is_key_pressed(KeyCode::Escape) && captured {
            captured = false;
            set_cursor_grab(false);
            show_mouse(true);
        } else if is_key_pressed(KeyCode::Enter) && !captured {
            captured = true;
            just_grabbed = true;
            set_cursor_grab(true);
            show_mouse(false);
        }
        if captured && !just_grabbed {
            let delta = mouse_delta_position();
            yaw = (yaw - delta.x * screen_width() * 0.0016).rem_euclid(std::f32::consts::TAU);
            pitch = (pitch + delta.y * screen_height() * 0.0016).clamp(-1.54, 1.54);
        }
        let slots = hotbar_slots(vec2(screen_width(), screen_height()));
        let (mx, my) = mouse_position();
        let pointer = vec2(mx, my);
        let left_pressed = is_mouse_button_pressed(MouseButton::Left);
        if !just_grabbed {
            selected = choose_material(
                selected,
                captured,
                is_key_pressed,
                mouse_wheel().1,
                left_pressed.then_some(pointer),
                &slots,
            );
        }
        let planar = vec3(yaw.sin(), 0., -yaw.cos());
        let forward = planar * pitch.cos() + Vec3::Y * pitch.sin();
        if captured {
            let axis = |a, b| is_key_down(a) as i32 as f32 - is_key_down(b) as i32 as f32;
            let right = planar.cross(Vec3::Y);
            let dir = planar * axis(KeyCode::W, KeyCode::S)
                + right * axis(KeyCode::D, KeyCode::A)
                + Vec3::Y * axis(KeyCode::Space, KeyCode::LeftShift);
            if is_key_pressed(KeyCode::F) {
                player.toggle(&world);
            }
            player.tick(
                &world,
                dir,
                is_key_pressed(KeyCode::Space),
                get_frame_time(),
            );
        }
        let pos = player.eye();
        if is_key_pressed(KeyCode::F5) {
            status = match world.save(&path) {
                Ok(()) => "World saved".into(),
                Err(e) => format!("Save failed: {e}"),
            };
        }

        let target = hit(&world, pos.to_array(), forward.to_array(), 6.);
        if captured
            && !just_grabbed
            && let Some((cell, previous)) = target
        {
            let edited = if left_pressed {
                world.set(cell, false)
            } else if is_mouse_button_pressed(MouseButton::Right)
                && let Some(p) = previous
                && player.can_place(p)
            {
                world.place(p, selected)
            } else {
                false
            };
            if edited {
                geometry = mesh(&world, &textures);
                status = "Edited; F5 to save".into();
            }
        }

        clear_background(Color::from_rgba(110, 150, 178, 255));
        set_camera(&Camera3D {
            position: pos,
            up: Vec3::Y,
            target: pos + forward,
            ..Default::default()
        });
        for m in &geometry {
            draw_mesh(m);
        }
        if let Some(([x, y, z], _)) = target
            && world.solid([x, y, z])
        {
            draw_cube_wires(
                vec3(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5),
                Vec3::splat(1.005),
                BLACK,
            );
        }
        set_default_camera();
        let (x, y) = (screen_width() / 2., screen_height() / 2.);
        draw_line(x - 6., y, x + 6., y, 2., WHITE);
        draw_line(x, y - 6., x, y + 6., 2., WHITE);
        draw_rectangle(
            10.,
            10.,
            screen_width().min(650.) - 20.,
            60.,
            Color::from_rgba(13, 20, 28, 210),
        );
        let controls = if captured && player.flying {
            "Fly: WASD Space/Shift | F walk | LMB/RMB | 1-4/wheel | F5 save"
        } else if captured {
            "Walk: WASD Space jump | F fly | LMB/RMB | 1-4/wheel | F5 save"
        } else {
            "Click a block slot | Enter: play | Close window to exit"
        };
        draw_text(controls, 20., 34., 20., WHITE);
        draw_text(&status, 20., 58., 18., WHITE);
        for (i, (kind, slot)) in BlockKind::ALL.into_iter().zip(slots).enumerate() {
            if slot.w == 0. {
                continue;
            }
            draw_rectangle(
                slot.x,
                slot.y,
                slot.w,
                slot.h,
                Color::from_rgba(13, 20, 28, 228),
            );
            if selected == kind || (!captured && contains_slot(slot, pointer)) {
                let outline = if selected == kind { WHITE } else { LIGHTGRAY };
                draw_rectangle_lines(slot.x, slot.y, slot.w, slot.h, 2., outline);
            }
            let size = (slot.w - 8.).clamp(0., 32.);
            draw_texture_ex(
                &textures[kind.tile(0) as usize],
                slot.x + 4.,
                slot.y + 7.,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::splat(size)),
                    ..Default::default()
                },
            );
            if slot.w >= 72. {
                draw_text(
                    &format!("{}", i + 1),
                    slot.x + 44.,
                    slot.y + 21.,
                    19.,
                    WHITE,
                );
                draw_text(kind.label(), slot.x + 7., slot.y + 52., 17., WHITE);
            } else if slot.w >= 20. {
                draw_text(&format!("{}", i + 1), slot.x + 5., slot.y + 52., 17., WHITE);
            }
        }
        next_frame().await;
    }
}

fn select_material(current: BlockKind, pressed: impl Fn(KeyCode) -> bool) -> BlockKind {
    [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4]
        .into_iter()
        .zip(BlockKind::ALL)
        .rev()
        .find_map(|(key, kind)| pressed(key).then_some(kind))
        .unwrap_or(current)
}

#[test]
fn hotbar_edit_save_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("default.json");
    let mut world = World::starter();
    let player = crate::movement::Player::spawn(&world);
    let forward = vec3(0., -0.55_f32.sin(), -0.55_f32.cos()).to_array();
    for (key, kind) in [
        (KeyCode::Key1, BlockKind::Grass),
        (KeyCode::Key2, BlockKind::Dirt),
        (KeyCode::Key3, BlockKind::Stone),
        (KeyCode::Key4, BlockKind::Wood),
    ] {
        let selected = select_material(BlockKind::Stone, |k| k == key);
        assert_eq!(selected, kind);
        let (_, Some(cell)) = hit(&world, player.eye().to_array(), forward, 6.).unwrap() else {
            panic!()
        };
        assert!(player.can_place(cell) && world.place(cell, selected));
        assert_eq!(
            hit(&world, player.eye().to_array(), forward, 6.).unwrap().0,
            cell
        );
        world.save(&path).unwrap();
        world = World::open(&path).unwrap();
        assert_eq!(world.material(cell), Some(kind));
        assert!(world.set(cell, false));
        world.save(&path).unwrap();
        world = World::open(&path).unwrap();
        assert!(!world.solid(cell));
    }
}

fn hotbar_slots(screen: Vec2) -> [Rect; BlockKind::ALL.len()] {
    let count = BlockKind::ALL.len() as f32;
    let pitch = ((screen.x - 16.) / count).clamp(0., 92.);
    let start = (screen.x - count * pitch) / 2.;
    std::array::from_fn(|i| {
        Rect::new(
            start + i as f32 * pitch,
            screen.y - 70.,
            (pitch - 4.).max(0.),
            56.,
        )
    })
}

fn contains_slot(slot: Rect, point: Vec2) -> bool {
    point.x >= slot.x && point.x < slot.x + slot.w && point.y >= slot.y && point.y < slot.y + slot.h
}

fn choose_material(
    current: BlockKind,
    captured: bool,
    pressed: impl Fn(KeyCode) -> bool,
    wheel_y: f32,
    mouse_click: Option<Vec2>,
    slots: &[Rect; BlockKind::ALL.len()],
) -> BlockKind {
    if !captured {
        return mouse_click
            .and_then(|pos| slots.iter().position(|&slot| contains_slot(slot, pos)))
            .map_or(current, |i| BlockKind::ALL[i]);
    }
    let kinds = BlockKind::ALL;
    let i = kinds.iter().position(|&kind| kind == current).unwrap();
    // Normalize different operating-system scroll deltas to one slot per frame.
    let wheel_selection = if !wheel_y.is_finite() || wheel_y == 0. {
        current
    } else if wheel_y > 0. {
        kinds[(i + kinds.len() - 1) % kinds.len()]
    } else {
        kinds[(i + 1) % kinds.len()]
    };
    select_material(wheel_selection, pressed)
}

#[cfg(test)]
mod hotbar_tests {
    use super::*;
    const SCREEN: Vec2 = vec2(1000., 680.);

    #[test]
    fn captured_wheel_wraps_horizontally_through_four_slots() {
        let select = |current, delta| {
            choose_material(current, true, |_| false, delta, None, &hotbar_slots(SCREEN))
        };
        assert_eq!(select(BlockKind::Grass, 1.), BlockKind::Wood);
        assert_eq!(select(BlockKind::Wood, -1.), BlockKind::Grass);
        assert_eq!(select(BlockKind::Dirt, -1.), BlockKind::Stone);
        assert_eq!(select(BlockKind::Dirt, 0.), BlockKind::Dirt);
        assert_eq!(select(BlockKind::Dirt, f32::NAN), BlockKind::Dirt);
    }

    #[test]
    fn cursor_click_selects_only_within_a_visible_slot() {
        let select = |x, y| {
            choose_material(
                BlockKind::Grass,
                false,
                |_| false,
                0.,
                Some(vec2(x, y)),
                &hotbar_slots(SCREEN),
            )
        };
        assert_eq!(select(451., 640.), BlockKind::Dirt);
        assert_eq!(select(587., 640.), BlockKind::Stone);
        assert_eq!(select(589., 640.), BlockKind::Grass);
        assert_eq!(select(679., 662.), BlockKind::Wood);
        assert_eq!(select(679., 666.), BlockKind::Grass);
        assert_eq!(select(679., 609.), BlockKind::Grass);
    }

    #[test]
    fn keys_override_wheel_and_cursor_mode_does_not_interpret_game_inputs() {
        assert_eq!(
            choose_material(
                BlockKind::Grass,
                true,
                |k| k == KeyCode::Key3,
                1.,
                Some(vec2(680., 640.)),
                &hotbar_slots(SCREEN)
            ),
            BlockKind::Stone
        );
        assert_eq!(
            choose_material(
                BlockKind::Grass,
                true,
                |_| false,
                0.,
                Some(vec2(680., 640.)),
                &hotbar_slots(SCREEN)
            ),
            BlockKind::Grass
        );
        assert_eq!(
            choose_material(
                BlockKind::Grass,
                false,
                |k| k == KeyCode::Key3,
                1.,
                None,
                &hotbar_slots(SCREEN)
            ),
            BlockKind::Grass
        );
    }

    #[test]
    fn narrow_window_has_four_clickable_slots() {
        let screen = vec2(240., 360.);
        assert_eq!(
            choose_material(
                BlockKind::Grass,
                false,
                |_| false,
                0.,
                Some(vec2(212., 315.)),
                &hotbar_slots(screen)
            ),
            BlockKind::Wood
        );
    }
}
