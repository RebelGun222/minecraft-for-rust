use crate::{
    ClientView, ReturnChoice, app,
    geometry::SlabKind,
    movement::Player,
    render_assets::{ArtInput, GpuArt},
    slab_practice::{self, Practice},
};
use macroquad::prelude::*;
use std::path::Path;

fn name(kind: SlabKind, ru: bool) -> &'static str {
    match (kind, ru) {
        (SlabKind::Bottom, false) => "bottom",
        (SlabKind::Top, false) => "top",
        (SlabKind::Double, false) => "double",
        (SlabKind::Bottom, true) => "нижний",
        (SlabKind::Top, true) => "верхний",
        (SlabKind::Double, true) => "двойной",
    }
}

fn save(practice: &mut Practice, ru: bool) -> String {
    match practice.save() {
        Ok(()) => {
            eprintln!("Atomic slabs: saved");
            if ru { "Сохранено" } else { "Saved" }.to_owned()
        }
        Err(e) => {
            if ru {
                format!("Не удалось сохранить: {e}")
            } else {
                format!("Could not save: {e}")
            }
        }
    }
}

pub async fn play_slab_practice(path: &Path, view: ClientView, art: ArtInput, font: &Font) {
    let mut practice = match Practice::open(path) {
        Ok(value) => value,
        Err(e) => return app::error_screen(&e.to_string()).await,
    };
    let textures = GpuArt::new(&art, None);
    let mut mesh = app::mesh(practice.world(), &textures);
    let mut player = Player::spawn(practice.world());
    let mut yaw = 0.0_f32;
    let mut pitch = -0.37_f32;
    let mut captured = false;
    let mut note = String::new();
    let ru = view.russian;
    set_cursor_grab(false);
    show_mouse(true);
    eprintln!("Atomic slabs: room ready");
    loop {
        let just_grabbed = !captured && is_key_pressed(KeyCode::Enter);
        if is_key_pressed(KeyCode::Escape) {
            if captured {
                captured = false;
                set_cursor_grab(false);
                show_mouse(true);
            } else {
                match crate::client_nav::ask_return(view).await {
                    ReturnChoice::Stay => {}
                    ReturnChoice::Leave => return,
                    ReturnChoice::Save => match practice.save() {
                        Ok(()) => {
                            eprintln!("Atomic slabs: saved");
                            return;
                        }
                        Err(e) => {
                            note = format!(
                                "{}: {e}",
                                if ru {
                                    "Ошибка сохранения"
                                } else {
                                    "Save failed"
                                }
                            )
                        }
                    },
                }
                next_frame().await;
                continue;
            }
        } else if just_grabbed {
            captured = true;
            set_cursor_grab(true);
            show_mouse(false);
        }
        let planar = vec3(yaw.sin(), 0., -yaw.cos());
        if captured && !just_grabbed {
            let sensitivity = 0.0016;
            let delta = mouse_delta_position();
            yaw = (yaw - delta.x * screen_width() * sensitivity).rem_euclid(std::f32::consts::TAU);
            pitch = (pitch + delta.y * screen_height() * sensitivity).clamp(-1.54, 1.54);
            let held = |plus, minus| {
                f32::from(u8::from(is_key_down(plus))) - f32::from(u8::from(is_key_down(minus)))
            };
            let wish = planar * held(KeyCode::W, KeyCode::S)
                + planar.cross(Vec3::Y) * held(KeyCode::D, KeyCode::A)
                + Vec3::Y * held(KeyCode::Space, KeyCode::LeftShift);
            if is_key_pressed(KeyCode::F) {
                player.toggle(practice.world());
            }
            player.tick(
                practice.world(),
                wish,
                is_key_pressed(KeyCode::Space),
                get_frame_time(),
            );
        }
        let forward = vec3(yaw.sin(), 0., -yaw.cos()) * pitch.cos() + Vec3::Y * pitch.sin();
        let eye = player.eye();
        let hit = slab_practice::select(
            practice.world(),
            eye.to_array().map(f64::from),
            forward.to_array().map(f64::from),
            6.,
        );
        if let Some(target) = hit.filter(|_| captured && !just_grabbed) {
            if is_mouse_button_pressed(MouseButton::Left) {
                if slab_practice::remove(practice.world_mut(), target.cell) {
                    mesh = app::mesh(practice.world(), &textures);
                    eprintln!("Atomic slabs: removed {:?}", target.cell);
                    note = if ru {
                        "Полублок снят"
                    } else {
                        "Slab removed"
                    }
                    .to_owned();
                }
            } else if is_mouse_button_pressed(MouseButton::Right) {
                let body = player.body();
                let next = slab_practice::plan(practice.world(), target);
                if slab_practice::place(practice.world_mut(), target, |test| {
                    body.is_some_and(|b| !b.overlaps(test))
                }) {
                    mesh = app::mesh(practice.world(), &textures);
                    if let Some((c, s)) = next {
                        eprintln!("Atomic slabs: placed {} at {:?}", name(s, false), c);
                        note = if ru {
                            format!("Поставлен: {}", name(s, true))
                        } else {
                            format!("Placed: {}", name(s, false))
                        };
                    }
                }
            }
        }
        if is_key_pressed(KeyCode::F5) {
            note = save(&mut practice, ru);
        }
        clear_background(Color::from_rgba(114, 139, 173, 255));
        set_camera(&view.camera(eye, forward));
        for mesh in &mesh {
            draw_mesh(mesh);
        }
        if let Some(aabb) = hit.and_then(|target| practice.world().shape(target.cell)) {
            let [a, b] = aabb
                .endpoints()
                .map(|xyz| Vec3::from_array(xyz.map(|n| n as f32)));
            draw_cube_wires((a + b) * 0.5, b - a + Vec3::splat(0.005), BLACK);
        }
        set_default_camera();
        let (x, y) = (screen_width() * 0.5, screen_height() * 0.5);
        draw_line(x - 6., y, x + 6., y, 2., WHITE);
        draw_line(x, y - 6., x, y + 6., 2., WHITE);
        let width = (screen_width() - 24.).clamp(200., 650.);
        draw_rectangle(12., 12., width, 80., Color::from_rgba(21, 19, 30, 238));
        let target = hit
            .and_then(|h| practice.world().slab(h.cell))
            .map(|k| name(k, ru));
        let title = match (ru, target) {
            (true, Some(s)) => format!("Каменный полублок · {s}"),
            (false, Some(s)) => format!("Stone slab · {s}"),
            (true, None) => "Полублоки · тренировка".to_owned(),
            (false, None) => "Slabs · practice".to_owned(),
        };
        let keys = match (ru, captured) {
            (true, true) => "WASD · ЛКМ убрать · ПКМ поставить · F5 сохранить · Esc",
            (false, true) => "WASD · LMB remove · RMB place · F5 save · Esc",
            (true, false) => "Enter: играть · F5: сохранить · Esc: меню",
            (false, false) => "Enter: play · F5: save · Esc: game menu",
        };
        let line = |text, y, size| {
            let w = measure_text(text, Some(font), size, 1.).width;
            draw_text_ex(
                text,
                24.,
                y,
                TextParams {
                    font: Some(font),
                    font_size: size,
                    font_scale: ((width - 22.) / w.max(1.)).min(1.),
                    color: WHITE,
                    ..Default::default()
                },
            );
        };
        line(&title, 34., 23);
        line(keys, 55., 17);
        line(&note, 79., 17);
        next_frame().await;
    }
}
