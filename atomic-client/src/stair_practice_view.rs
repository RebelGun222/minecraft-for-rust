use crate::{
    ClientView, ReturnChoice, World, app,
    geometry::{
        Face,
        micro::{self, Facet},
        stairs::{Corner, Half},
    },
    movement::Player,
    render_assets::{ArtInput, GpuArt, face_tint},
    stair_practice::{self, Practice, State},
};
use macroquad::prelude::*;
use std::{collections::BTreeMap, path::Path};

type GridPoint = [u8; 3];
fn corners(f: Facet) -> [GridPoint; 4] {
    let offsets = match (f.face.axis, f.face.positive) {
        (0, true) => [[1, 1, 0], [1, 1, 1], [1, 0, 1], [1, 0, 0]],
        (0, false) => [[0, 1, 1], [0, 1, 0], [0, 0, 0], [0, 0, 1]],
        (1, true) => [[0, 1, 0], [1, 1, 0], [1, 1, 1], [0, 1, 1]],
        (1, false) => [[1, 0, 0], [0, 0, 0], [0, 0, 1], [1, 0, 1]],
        (2, true) => [[1, 1, 1], [0, 1, 1], [0, 0, 1], [1, 0, 1]],
        _ => [[0, 1, 0], [1, 1, 0], [1, 0, 0], [0, 0, 0]],
    };
    offsets.map(|v| std::array::from_fn(|i| f.part[i] + v[i]))
}

fn outline(mask: u8) -> Vec<(GridPoint, GridPoint)> {
    let mut edges: BTreeMap<(GridPoint, GridPoint), (Face, usize, bool)> = BTreeMap::new();
    for f in micro::facets([0; 3], |p| if p == [0; 3] { mask } else { 0 }) {
        let q = corners(f);
        for i in 0..4 {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            let k = if a < b { (a, b) } else { (b, a) };
            let e = edges.entry(k).or_insert((f.face, 0, false));
            e.1 += 1;
            e.2 |= e.0 != f.face;
        }
    }
    edges
        .into_iter()
        .filter_map(|(edge, (_, n, rim))| (n == 1 || rim).then_some(edge))
        .collect()
}

fn material_uv(face: Face, [x, y, z]: [f32; 3]) -> Vec2 {
    match (face.axis, face.positive) {
        (0, true) => vec2(z, 1. - y),
        (0, false) => vec2(1. - z, 1. - y),
        (1, true) => vec2(x, z),
        (1, false) => vec2(1. - x, z),
        (2, true) => vec2(1. - x, 1. - y),
        _ => vec2(x, 1. - y),
    }
}

fn rendered_quads(world: &World, cell: [i32; 3]) -> Vec<(Face, [GridPoint; 4])> {
    if world.quarter_mask(cell) == 0xff {
        let faces = [
            Face {
                axis: 0,
                positive: false,
            },
            Face {
                axis: 0,
                positive: true,
            },
            Face {
                axis: 1,
                positive: false,
            },
            Face {
                axis: 1,
                positive: true,
            },
            Face {
                axis: 2,
                positive: false,
            },
            Face {
                axis: 2,
                positive: true,
            },
        ];
        let masks = faces.map(|face| {
            let mut c = cell;
            c[face.axis] += if face.positive { 1 } else { -1 };
            world.quarter_mask(c)
        });
        if masks.iter().all(|&m| m == 0 || m == 0xff) {
            return faces
                .into_iter()
                .zip(masks)
                .filter(|(_, m)| *m == 0)
                .map(|(face, _)| {
                    let points = corners(Facet { part: [0; 3], face }).map(|p| p.map(|v| 2 * v));
                    (face, points)
                })
                .collect();
        }
    }
    micro::facets(cell, |c| world.quarter_mask(c))
        .into_iter()
        .map(|facet| (facet.face, corners(facet)))
        .collect()
}

fn mesh(world: &World, art: &GpuArt) -> Vec<Mesh> {
    let empty = |t: &Texture2D| Mesh {
        vertices: Vec::new(),
        indices: Vec::new(),
        texture: Some(t.clone()),
    };
    let mut groups: Vec<_> = art.surfaces().map(&empty).collect();
    let mut result = Vec::new();
    for cell in world.cells() {
        let base = Vec3::from_array(cell.map(|v| v as f32));
        let Some(material) = world.material(cell) else {
            continue;
        };
        for (f, quad) in rendered_quads(world, cell) {
            let mut n = [0; 3];
            n[f.axis] = if f.positive { 1 } else { -1 };
            let (i, t, source) = art.face(material, n, world.wood_axis(cell).unwrap_or_default());
            let shade = match (f.axis, f.positive) {
                (0, _) => 0.79,
                (1, true) => 1.0,
                (1, false) => 0.60,
                _ => 0.89,
            };
            let [r, g, b] = face_tint(material, source);
            let dst = &mut groups[i];
            if dst.vertices.len() >= 800 {
                result.push(std::mem::replace(dst, empty(t)));
            }
            let start = dst.vertices.len() as u16;
            for local in quad {
                let p = local.map(|v| f32::from(v) * 0.5);
                dst.vertices.push(Vertex::new2(
                    base + Vec3::from_array(p),
                    material_uv(f, p),
                    Color::new(r * shade, g * shade, b * shade, 1.),
                ));
            }
            dst.indices
                .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
        }
    }
    result.extend(groups.into_iter().filter(|g| !g.vertices.is_empty()));
    result
}

fn desc(s: State, ru: bool) -> String {
    let half = match (s.half, ru) {
        (Half::Bottom, true) => "нижняя",
        (Half::Top, true) => "верхняя",
        (Half::Bottom, false) => "bottom",
        (Half::Top, false) => "top",
    };
    let corner = match (s.corner, ru) {
        (Corner::Straight, true) => "прямая",
        (Corner::InnerLeft | Corner::InnerRight, true) => "внутренний угол",
        (Corner::OuterLeft | Corner::OuterRight, true) => "внешний угол",
        (Corner::Straight, false) => "straight",
        (Corner::InnerLeft | Corner::InnerRight, false) => "inner corner",
        (Corner::OuterLeft | Corner::OuterRight, false) => "outer corner",
    };
    format!("{half} · {corner}")
}

fn save(practice: &mut Practice, ru: bool) -> Result<(), String> {
    practice.save().map_err(|e| {
        if ru {
            format!("Ошибка сохранения: {e}")
        } else {
            format!("Save failed: {e}")
        }
    })?;
    eprintln!("Atomic stairs: saved");
    Ok(())
}

pub async fn play_stair_practice(path: &Path, view: ClientView, art: ArtInput, font: &Font) {
    let mut practice = match Practice::open(path) {
        Ok(v) => v,
        Err(e) => return app::error_screen(&e.to_string()).await,
    };
    let textures = GpuArt::new(&art, None);
    let mut render = mesh(practice.world(), &textures);
    let mut player = Player::spawn(practice.world());
    let mut yaw = 0.0_f32;
    let mut pitch = -0.47_f32;
    let mut captured = false;
    let mut note = String::new();
    let ru = view.russian;
    set_cursor_grab(false);
    show_mouse(true);
    eprintln!("Atomic stairs: room ready");
    loop {
        let grab = !captured && is_key_pressed(KeyCode::Enter);
        if is_key_pressed(KeyCode::Escape) {
            if captured {
                captured = false;
                set_cursor_grab(false);
                show_mouse(true);
            } else {
                match crate::client_nav::ask_return(view).await {
                    ReturnChoice::Stay => {}
                    ReturnChoice::Leave => return,
                    ReturnChoice::Save => match save(&mut practice, ru) {
                        Ok(()) => return,
                        Err(err) => note = err,
                    },
                }
                next_frame().await;
                continue;
            }
        } else if grab {
            captured = true;
            set_cursor_grab(true);
            show_mouse(false);
        }
        if captured && !grab {
            let m = mouse_delta_position();
            yaw = (yaw - m.x * screen_width() * 0.0016).rem_euclid(std::f32::consts::TAU);
            pitch = (pitch + m.y * screen_height() * 0.0016).clamp(-1.54, 1.54);
            let f = vec3(yaw.sin(), 0., -yaw.cos());
            let held = |plus, minus| {
                f32::from(u8::from(is_key_down(plus))) - f32::from(u8::from(is_key_down(minus)))
            };
            let wish = f * held(KeyCode::W, KeyCode::S)
                + f.cross(Vec3::Y) * held(KeyCode::D, KeyCode::A)
                + Vec3::Y * held(KeyCode::Space, KeyCode::LeftShift);
            if is_key_pressed(KeyCode::F) {
                player.toggle(practice.world());
            }
            let before = player.position().y;
            let jump = is_key_pressed(KeyCode::Space);
            player.tick_with_half_step(practice.world(), wish, jump, get_frame_time());
            let after = player.position().y;
            if !jump && !player.flying && (0.49..=0.51).contains(&(after - before)) {
                eprintln!("Atomic stairs: automatic step to Y={after:.1}");
            }
        }
        let planar = vec3(yaw.sin(), 0., -yaw.cos());
        let forward = planar * pitch.cos() + Vec3::Y * pitch.sin();
        let eye = player.eye();
        let look = forward.to_array().map(f64::from);
        let hit = micro::trace(eye.to_array().map(f64::from), look, 6., |c| {
            practice.world().quarter_mask(c)
        });
        if let Some(t) = hit.filter(|_| captured && !grab) {
            if is_mouse_button_pressed(MouseButton::Left) {
                if stair_practice::remove(practice.world_mut(), t.cell) {
                    render = mesh(practice.world(), &textures);
                    eprintln!("Atomic stairs: removed {:?}", t.cell);
                    note = if ru {
                        "Ступень снята"
                    } else {
                        "Stair removed"
                    }
                    .into();
                }
            } else if is_mouse_button_pressed(MouseButton::Right) {
                let body = player.body();
                let next = stair_practice::plan(practice.world(), t, look);
                if stair_practice::place(practice.world_mut(), t, look, |b| {
                    body.is_some_and(|s| !b.overlaps(s))
                }) {
                    render = mesh(practice.world(), &textures);
                    if let Some((c, s)) = next {
                        eprintln!(
                            "Atomic stairs: placed {:?} {:?} at {:?}",
                            s.facing, s.half, c
                        );
                        note = if ru {
                            format!("Поставлена: {}", desc(s, ru))
                        } else {
                            format!("Placed: {}", desc(s, ru))
                        };
                    }
                }
            }
        }
        if is_key_pressed(KeyCode::F5) {
            note = match save(&mut practice, ru) {
                Ok(()) => if ru { "Сохранено" } else { "Saved" }.into(),
                Err(e) => e,
            };
        }
        clear_background(Color::from_rgba(114, 139, 173, 255));
        set_camera(&view.camera(eye, forward));
        for bucket in &render {
            draw_mesh(bucket);
        }
        if let Some(t) = hit {
            let local = practice.world().quarter_mask(t.cell);
            let base = Vec3::from_array(t.cell.map(|v| v as f32));
            let endpoint = |p: GridPoint| {
                base + Vec3::splat(0.5) + Vec3::from_array(p.map(|v| (f32::from(v) - 1.) * 0.503))
            };
            for (a, b) in outline(local) {
                draw_line_3d(endpoint(a), endpoint(b), BLACK);
            }
        }
        set_default_camera();
        let (x, y) = (screen_width() * 0.5, screen_height() * 0.5);
        draw_line(x - 6., y, x + 6., y, 2., WHITE);
        draw_line(x, y - 6., x, y + 6., 2., WHITE);
        let width = (screen_width() - 24.).clamp(200., 635.);
        draw_rectangle(12., 12., width, 80., Color::from_rgba(21, 19, 30, 238));
        let title = hit
            .and_then(|h| practice.world().stair(h.cell))
            .map_or_else(
                || {
                    if ru {
                        "Ступени · тренировка".to_owned()
                    } else {
                        "Stairs · practice".to_owned()
                    }
                },
                |s| {
                    if ru {
                        format!("Каменная ступень · {}", desc(s, ru))
                    } else {
                        format!("Stone stair · {}", desc(s, ru))
                    }
                },
            );
        let keys = match (ru, captured) {
            (true, true) => "WASD · ЛКМ убрать · ПКМ поставить · F5 сохранить · Esc",
            (false, true) => "WASD · LMB remove · RMB place · F5 save · Esc",
            (true, false) => "Enter: играть · F5: сохранить · Esc: меню",
            (false, false) => "Enter: play · F5: save · Esc: game menu",
        };
        let draw = |txt, y, size| {
            let w = measure_text(txt, Some(font), size, 1.).width;
            draw_text_ex(
                txt,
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
        draw(&title, 34., 23);
        draw(keys, 55., 17);
        draw(&note, 79., 17);
        next_frame().await;
    }
}

#[cfg(test)]
mod tests;
