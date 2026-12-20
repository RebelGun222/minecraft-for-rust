#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use atomic_client::{World, hit, read_texture};
use macroquad::prelude::*;
use std::path::PathBuf;

fn conf() -> Conf {
    Conf {
        window_title: "Atomic Client · prototype".into(),
        window_width: 1000,
        window_height: 680,
        ..Default::default()
    }
}

fn args() -> Result<(PathBuf, Option<PathBuf>), String> {
    let mut world = PathBuf::from("atomic-world.json");
    let mut texture = None;
    let mut it = std::env::args_os().skip(1);
    while let Some(flag) = it.next() {
        let path = PathBuf::from(it.next().ok_or("Expected a path after option")?);
        match flag.to_str() {
            Some("--world") => world = path,
            Some("--texture") => texture = Some(path),
            _ => return Err(format!("Unknown option: {}", flag.to_string_lossy())),
        }
    }
    Ok((world, texture))
}

fn mesh(world: &World, tex: &Texture2D) -> Vec<Mesh> {
    let mut result = Vec::new();
    let new_mesh = || Mesh {
        vertices: Vec::new(),
        indices: Vec::new(),
        texture: Some(tex.clone()),
    };
    let mut m = new_mesh();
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
        for (dir, corners, light) in faces {
            if world.solid([x + dir[0], y + dir[1], z + dir[2]]) {
                continue;
            }
            if m.vertices.len() >= 800 {
                result.push(m);
                m = new_mesh();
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
    if !m.vertices.is_empty() {
        result.push(m);
    }
    result
}

async fn error_screen(message: &str) {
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

fn load() -> Result<(PathBuf, World, Texture2D), Box<dyn std::error::Error>> {
    let (path, image) = args()?;
    let world = World::open(&path)?;
    let pixels = match image {
        Some(file) => read_texture(&file)?,
        None => image::RgbaImage::from_fn(16, 16, |x, y| {
            let v = ((x * 19 + y * 31 + x * y * 3) % 17) as u8;
            image::Rgba([44 + v, 124 + v, 117 + v, 255])
        }),
    };
    let tex = Texture2D::from_rgba8(
        pixels.width() as u16,
        pixels.height() as u16,
        pixels.as_raw(),
    );
    tex.set_filter(FilterMode::Nearest);
    Ok((path, world, tex))
}

#[macroquad::main(conf)]
async fn main() {
    let (path, mut world, tex) = match load() {
        Ok(value) => value,
        Err(e) => {
            error_screen(&e.to_string()).await;
            return;
        }
    };
    let mut pos = vec3(0.5, 3.5, 5.5);
    let mut yaw = 0.0_f32;
    let mut pitch = -0.35_f32;
    let mut captured = false;
    let mut geometry = mesh(&world, &tex);
    let mut status = String::new();
    loop {
        let mut just_grabbed = false;
        if is_key_pressed(KeyCode::Escape) && captured {
            captured = false;
            set_cursor_grab(false);
            show_mouse(true);
        }
        if is_key_pressed(KeyCode::Enter) && !captured {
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
        let planar = vec3(yaw.sin(), 0., -yaw.cos());
        let forward = planar * pitch.cos() + Vec3::Y * pitch.sin();
        if captured {
            let axis = |a, b| is_key_down(a) as i32 as f32 - is_key_down(b) as i32 as f32;
            let right = planar.cross(Vec3::Y);
            let dir = planar * axis(KeyCode::W, KeyCode::S)
                + right * axis(KeyCode::D, KeyCode::A)
                + Vec3::Y * axis(KeyCode::Space, KeyCode::LeftShift);
            pos += dir.normalize_or_zero() * 6. * get_frame_time().min(0.05);
            pos = pos.clamp(vec3(-32., -15., -32.), vec3(32., 40., 32.));
        }
        if is_key_pressed(KeyCode::F5) {
            status = match world.save(&path) {
                Ok(()) => "World saved".into(),
                Err(e) => format!("Save failed: {e}"),
            };
        }

        let target = hit(&world, pos.to_array(), forward.to_array(), 6.);
        if captured && let Some((cell, previous)) = target {
            let edited = if is_mouse_button_pressed(MouseButton::Left) {
                world.set(cell, false)
            } else if is_mouse_button_pressed(MouseButton::Right)
                && let Some(p) = previous
                && p != pos.floor().as_ivec3().to_array()
            {
                world.set(p, true)
            } else {
                false
            };
            if edited {
                geometry = mesh(&world, &tex);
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
        let controls = if captured {
            "WASD / mouse  |  Space / Shift  |  LMB / RMB  |  F5 save"
        } else {
            "Enter: play / capture mouse  |  Close window to exit"
        };
        draw_text(controls, 20., 34., 20., WHITE);
        draw_text(&status, 20., 58., 18., WHITE);
        next_frame().await;
    }
}
