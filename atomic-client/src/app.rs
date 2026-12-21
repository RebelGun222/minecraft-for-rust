use crate::{
    World, hit,
    hotbar::{self, BarLayout},
    read_texture,
    render_assets::{ArtInput, GpuArt, face_tint},
};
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

fn vertical_span(world: &World, cell: crate::Cell) -> [f32; 2] {
    world.slab(cell).map_or([0., 1.], |kind| {
        let [lo, hi] = kind.shape().endpoints();
        [lo[1] as f32, hi[1] as f32]
    })
}

fn visible_face_spans(
    world: &World,
    cell: crate::Cell,
    normal: crate::Cell,
) -> [Option<[f32; 2]>; 2] {
    let own @ [low, high] = vertical_span(world, cell);
    let next = std::array::from_fn(|i| cell[i] + normal[i]);
    if !world.solid(next) || world.gate(next).is_some() {
        return [Some(own), None];
    }
    let [a, b] = vertical_span(world, next);
    match normal[1] {
        1 if high == 1. && a == 0. => [None, None],
        -1 if low == 0. && b == 1. => [None, None],
        0 => [
            (low < a.min(high)).then_some([low, a.min(high)]),
            (b.max(low) < high).then_some([b.max(low), high]),
        ],
        _ => [Some(own), None],
    }
}

pub(crate) fn draw_gates(world: &World, textures: &GpuArt) {
    let (_, tile, _) = textures.face(crate::Material::OakFenceGate, [0, 0, 1], crate::Axis::Y);
    for (cell, state) in world.gates() {
        for b in state.model() {
            let [lo, hi] = b
                .at(cell)
                .endpoints()
                .map(|p| Vec3::from_array(p.map(|x| x as f32)));
            draw_cube((lo + hi) * 0.5, hi - lo, Some(tile), WHITE);
        }
    }
}

pub(crate) fn draw_target_outline(world: &World, cell: crate::Cell) {
    if let Some(gate) = world.gate(cell) {
        for b in gate
            .shape()
            .boxes(crate::geometry::thin::Channel::Selection)
        {
            let [lo, hi] = b
                .at(cell)
                .endpoints()
                .map(|p| Vec3::from_array(p.map(|x| x as f32)));
            draw_cube_wires((lo + hi) * 0.5, (hi - lo) + Vec3::splat(0.005), BLACK);
        }
    } else if let Some(shape) = world.slab(cell) {
        let [lo, hi] = shape
            .shape()
            .at(cell)
            .endpoints()
            .map(|pos| Vec3::from_array(pos.map(|n| n as f32)));
        draw_cube_wires((lo + hi) * 0.5, hi - lo + Vec3::splat(0.005), BLACK);
    } else {
        draw_cube_wires(
            Vec3::from_array(cell.map(|x| x as f32 + 0.5)),
            Vec3::splat(1.005),
            BLACK,
        );
    }
}

pub(crate) fn mesh(world: &World, textures: &GpuArt) -> Vec<Mesh> {
    let mut result = Vec::new();
    let new_mesh = |tex: &Texture2D| Mesh {
        vertices: Vec::new(),
        indices: Vec::new(),
        texture: Some(tex.clone()),
    };
    let mut buckets: Vec<_> = textures.surfaces().map(&new_mesh).collect();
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
        if kind == crate::Material::OakFenceGate {
            continue;
        }
        let axis = world.wood_axis([x, y, z]).unwrap_or_default();
        let along = axis.component();
        for (dir, corners, light) in faces {
            let spans = visible_face_spans(world, [x, y, z], dir);
            if spans == [None, None] {
                continue;
            }
            let (index, texture, source) = textures.face(kind, dir, axis);
            let [red, green, blue] = face_tint(kind, source);
            let turn_bark =
                axis != crate::Axis::Y && dir[along] == 0 && corners[0][along] != corners[1][along];
            for [low, high] in spans.into_iter().flatten() {
                let m = &mut buckets[index];
                if m.vertices.len() >= 800 {
                    result.push(std::mem::replace(m, new_mesh(texture)));
                }
                let base = m.vertices.len() as u16;
                for (p, uv) in corners
                    .into_iter()
                    .zip([(0., 0.), (1., 0.), (1., 1.), (0., 1.)])
                {
                    let local_y = if p[1] == 0. { low } else { high };
                    let position = vec3(x as f32 + p[0], y as f32 + local_y, z as f32 + p[2]);
                    let v = if dir[1] == 0 { 1. - local_y } else { uv.1 };
                    let uv = if turn_bark { (v, uv.0) } else { (uv.0, v) };
                    m.vertices.push(Vertex::new2(
                        position,
                        vec2(uv.0, uv.1),
                        Color::new(light * red, light * green, light * blue, 1.),
                    ));
                }
                m.indices
                    .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            }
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

pub(crate) fn upload(pixels: &image::RgbaImage) -> Texture2D {
    let tex = Texture2D::from_rgba8(
        pixels.width() as u16,
        pixels.height() as u16,
        pixels.as_raw(),
    );
    tex.set_filter(FilterMode::Nearest);
    tex
}

pub async fn play(path: PathBuf, texture: Option<PathBuf>) {
    play_in_menu(path, texture, false).await
}

pub async fn play_in_menu(path: PathBuf, texture: Option<PathBuf>, return_to_client: bool) {
    play_with_view(
        path,
        texture,
        return_to_client,
        crate::ClientView::default(),
    )
    .await
}

pub async fn play_with_view(
    path: PathBuf,
    texture: Option<PathBuf>,
    return_to_client: bool,
    view: crate::ClientView,
) {
    play_with_art(path, texture, return_to_client, view, ArtInput::default()).await
}

pub async fn play_with_art(
    path: PathBuf,
    texture: Option<PathBuf>,
    return_to_client: bool,
    view: crate::ClientView,
    art: ArtInput,
) {
    let mut world = match World::open(&path) {
        Ok(world) => world,
        Err(e) => {
            error_screen(&e.to_string()).await;
            return;
        }
    };
    let mut status = String::new();
    let legacy = texture.and_then(|path| match read_texture(&path) {
        Ok(pixels) => Some(pixels),
        Err(_) => {
            status = "ground.png could not be loaded; using bundled texture".into();
            None
        }
    });
    let textures = GpuArt::new(&art, legacy.as_ref());
    let mut selected = 0;
    let mut last_selection = None;
    let mut icon = hotbar::icon_mesh();
    let mut player = crate::movement::Player::spawn(&world);
    let mut yaw = 0.0_f32;
    let mut pitch = -0.55_f32;
    let mut captured = false;
    let mut geometry = mesh(&world, &textures);
    loop {
        if return_to_client && !captured && is_key_pressed(KeyCode::Escape) {
            match crate::client_nav::ask_return(view).await {
                crate::client_nav::ReturnChoice::Stay => {}
                crate::client_nav::ReturnChoice::Leave => return,
                crate::client_nav::ReturnChoice::Save => match world.save(&path) {
                    Ok(()) => return,
                    Err(e) => status = format!("Save failed: {e}"),
                },
            }
        }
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
        let hotbar = BarLayout::new(vec2(screen_width(), screen_height()));
        let (mx, my) = mouse_position();
        let pointer = vec2(mx, my);
        let left_pressed = is_mouse_button_pressed(MouseButton::Left);
        if !just_grabbed {
            let next = hotbar.select(
                selected,
                captured,
                is_key_pressed,
                mouse_wheel().1,
                left_pressed.then_some(pointer),
            );
            if next != selected {
                selected = next;
                last_selection = Some(get_time());
            }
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
                hotbar::material_at(selected).is_some_and(|kind| world.place_against(p, cell, kind))
            } else {
                false
            };
            if edited {
                geometry = mesh(&world, &textures);
                status = "Edited; F5 to save".into();
            }
        }

        clear_background(Color::from_rgba(110, 150, 178, 255));
        set_camera(&view.camera(pos, forward));
        for m in &geometry {
            draw_mesh(m);
        }
        draw_gates(&world, &textures);
        if let Some((cell, _)) = target {
            draw_target_outline(&world, cell);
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
            "Fly: WASD Space/Shift | F walk | LMB/RMB | 1-9/wheel | F5 save"
        } else if captured {
            "Walk: WASD Space jump | F fly | LMB/RMB | 1-9/wheel | F5 save"
        } else {
            if return_to_client {
                "Click a slot | Enter: play | Esc: game menu"
            } else {
                "Click a block slot | Enter: play | Close window to exit"
            }
        };
        draw_text(controls, 20., 34., 20., WHITE);
        draw_text(&status, 20., 58., 18., WHITE);
        let alpha = last_selection.map_or(0., |time| {
            ((1.65 - (get_time() - time)) / 0.25).clamp(0., 1.) as f32
        });
        hotbar.draw(
            selected,
            (!captured).then_some(pointer),
            alpha,
            &textures,
            &mut icon,
        );
        next_frame().await;
    }
}

#[test]
fn hotbar_edit_save_and_reopen() {
    use crate::Material as BlockKind;
    let bar = BarLayout::new(vec2(1000., 680.));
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
        let selected = bar.select(2, true, |k| k == key, 0., None);
        assert_eq!(hotbar::material_at(selected), Some(kind));
        let (_, Some(cell)) = hit(&world, player.eye().to_array(), forward, 6.).unwrap() else {
            panic!()
        };
        assert!(player.can_place(cell) && hotbar::place_selected(&mut world, cell, selected));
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

#[test]
fn slab_faces_draw_only_the_exposed_span() {
    use crate::{Material, geometry::SlabKind};
    let mut w = World::starter();
    let a = [0, 1, 0];
    let b = [1, 1, 0];
    assert!(w.put_slab(a, SlabKind::Bottom));
    assert!(w.put_slab(b, SlabKind::Top));
    assert_eq!(
        visible_face_spans(&w, a, [1, 0, 0]),
        [Some([0., 0.5]), None]
    );
    assert_eq!(
        visible_face_spans(&w, b, [-1, 0, 0]),
        [None, Some([0.5, 1.])]
    );
    assert!(w.set(b, false) && w.place(b, Material::Stone));
    assert_eq!(
        visible_face_spans(&w, b, [-1, 0, 0]),
        [None, Some([0.5, 1.])]
    );
    assert_eq!(visible_face_spans(&w, a, [1, 0, 0]), [None, None]);
    assert!(w.place([0, 2, 0], Material::Stone));
    assert_eq!(
        visible_face_spans(&w, a, [0, 1, 0]),
        [Some([0., 0.5]), None]
    );
    assert_eq!(visible_face_spans(&w, a, [0, -1, 0]), [None, None]);
}
