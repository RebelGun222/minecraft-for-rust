use crate::rules::RuleSet;
use crate::{
    Axis, Material, app,
    catalog::{Item, RecipeDef, catalog},
    hit,
    hotbar::{self, BarLayout},
    movement::Player,
    read_texture,
    render_assets::{ArtInput, GpuArt},
    survival::{Mining, Stack, Station, Survival},
};
use macroquad::prelude::*;
use std::{path::PathBuf, sync::Arc};

pub fn config() -> Conf {
    Conf {
        window_title: "Atomic Client · survival trial".into(),
        ..app::config()
    }
}

fn capture(value: bool) {
    set_cursor_grab(value);
    show_mouse(!value);
}

fn recipe_label(recipe: &RecipeDef) -> String {
    let costs = recipe
        .input
        .iter()
        .map(|(i, n)| format!("{n} {}", i.label()))
        .collect::<Vec<_>>()
        .join(" + ");
    format!("{costs}  ->  {} {}", recipe.amount, recipe.output.label())
}

fn draw_stack(stack: Stack, center: Vec2, side: f32, textures: &GpuArt, icon: &mut Mesh) {
    if let Some(tex) = textures.item(stack.item) {
        draw_texture_ex(
            tex,
            center.x - side / 2.,
            center.y - side / 2.,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::splat(side)),
                ..Default::default()
            },
        );
    } else if let Some(material) = catalog().item(stack.item).place {
        hotbar::draw_icon(icon, textures, material, center, side);
    } else {
        let q = side * 0.43;
        let wood = Color::from_rgba(161, 110, 65, 255);
        match stack.item {
            Item::Coal | Item::RawIron => {
                let fill = if stack.item == Item::Coal {
                    Color::from_rgba(58, 65, 84, 255)
                } else {
                    Color::from_rgba(198, 133, 98, 255)
                };
                draw_poly(center.x, center.y, 5, q, 14., fill);
                draw_poly_lines(center.x, center.y, 5, q, 14., 1., LIGHTGRAY);
            }
            _ => {
                draw_line(
                    center.x - q,
                    center.y + q,
                    center.x + q,
                    center.y - q,
                    side * 0.17,
                    wood,
                );
                if matches!(stack.item, Item::WoodenPickaxe | Item::StonePickaxe) {
                    let beam = if stack.item == Item::WoodenPickaxe {
                        Color::from_rgba(220, 178, 123, 255)
                    } else {
                        Color::from_rgba(171, 186, 202, 255)
                    };
                    draw_line(
                        center.x - q / 2.,
                        center.y - q,
                        center.x + q,
                        center.y - q,
                        side * 0.23,
                        beam,
                    );
                    draw_line(
                        center.x + q,
                        center.y - q,
                        center.x + q,
                        center.y + q / 2.,
                        side * 0.21,
                        beam,
                    );
                }
            }
        }
    }
    let duration = catalog().item(stack.item).durability;
    let font = (side * 0.49).clamp(8., 18.);
    if stack.count > 1 {
        let label = stack.count.to_string();
        draw_text(
            &label,
            center.x + side * 0.15,
            center.y + side * 0.62,
            font,
            WHITE,
        );
    } else if duration > 0 {
        let remaining = f32::from(duration - stack.wear) / f32::from(duration);
        draw_rectangle(
            center.x - side / 2.,
            center.y + side * 0.47,
            side,
            2.,
            BLACK,
        );
        draw_rectangle(
            center.x - side / 2.,
            center.y + side * 0.47,
            side * remaining,
            2.,
            GREEN,
        );
    }
}

fn craft_panel(
    station: Station,
    pointer: Vec2,
    click: bool,
    recipes: &[String],
    state: &Survival,
) -> Option<usize> {
    let w = (screen_width() - 20.).clamp(140., 588.);
    let h = if state.recipe_visible(4) { 250. } else { 215. };
    let x = (screen_width() - w) / 2.;
    let y = ((screen_height() - h) / 2.).max(0.);
    draw_rectangle(x, y, w, h, Color::from_rgba(22, 24, 31, 248));
    let title = match station {
        Station::Hands => "Hand crafting",
        Station::Workbench => "Crafting table",
    };
    draw_text(title, x + 12., y + 26., 24., WHITE);
    draw_text(
        if state.recipe_visible(4) {
            "Click recipe or press 1-5 | E / Esc: close"
        } else {
            "Click recipe or press 1-4 | E / Esc: close"
        },
        x + 12.,
        y + 46.,
        16.,
        LIGHTGRAY,
    );
    let mut recipe = None;
    for (i, key) in [
        KeyCode::Key1,
        KeyCode::Key2,
        KeyCode::Key3,
        KeyCode::Key4,
        KeyCode::Key5,
    ]
    .into_iter()
    .enumerate()
    {
        if !state.recipe_visible(i) {
            continue;
        }
        let r = &catalog().recipes[i];
        let available = (r.station == Station::Hands || station == Station::Workbench)
            && r.input
                .iter()
                .all(|&(item, n)| state.count(item) >= u16::from(n));
        let row = Rect::new(x + 10., y + 55. + 35. * i as f32, w - 20., 30.);
        let hovered = row.contains(pointer);
        draw_rectangle(
            row.x,
            row.y,
            row.w,
            row.h,
            if hovered {
                Color::from_rgba(57, 66, 79, 255)
            } else {
                Color::from_rgba(42, 49, 60, 255)
            },
        );
        let label = format!("{}  {}", i + 1, recipes[i]);
        draw_text(
            &label,
            row.x + 8.,
            row.y + 20.,
            15.,
            if available { WHITE } else { LIGHTGRAY },
        );
        // Unavailable buttons give a specific reason without consuming materials.
        if click && hovered || is_key_pressed(key) {
            recipe = Some(i);
        }
    }
    recipe
}

/// Creates the first real survival save in a freshly reserved Atomic directory.
pub fn write_starter_world(path: &std::path::Path) -> Result<(), crate::Failure> {
    if path.try_exists()? {
        return Err(
            std::io::Error::new(std::io::ErrorKind::AlreadyExists, "World already exists").into(),
        );
    }
    Survival::new().save(&Survival::starter_world(), path)
}

pub async fn play(path: PathBuf, texture: Option<PathBuf>) {
    play_in_menu(path, texture, false, false, None).await
}

pub async fn play_in_menu(
    path: PathBuf,
    texture: Option<PathBuf>,
    return_to_client: bool,
    practice: bool,
    rules: Option<Arc<RuleSet>>,
) {
    play_with_view(
        path,
        texture,
        return_to_client,
        practice,
        rules,
        crate::ClientView::default(),
    )
    .await
}

pub async fn play_with_view(
    path: PathBuf,
    texture: Option<PathBuf>,
    return_to_client: bool,
    practice: bool,
    rules: Option<Arc<RuleSet>>,
    view: crate::ClientView,
) {
    play_with_art(
        path,
        texture,
        return_to_client,
        practice,
        rules,
        view,
        ArtInput::default(),
    )
    .await
}

pub async fn play_with_art(
    path: PathBuf,
    texture: Option<PathBuf>,
    return_to_client: bool,
    practice: bool,
    rules: Option<Arc<RuleSet>>,
    view: crate::ClientView,
    art: ArtInput,
) {
    let opening = if practice {
        Survival::open_mode(&path, true, rules)
    } else {
        Survival::open(&path)
    };
    let (mut world, mut state) = match opening {
        Ok(game) => game,
        Err(e) => {
            app::error_screen(&e.to_string()).await;
            return;
        }
    };
    let mut message = String::new();
    let legacy = texture.and_then(|path| match read_texture(&path) {
        Ok(pixels) => Some(pixels),
        Err(_) => {
            message = "External texture unavailable; using Atomic grass".into();
            None
        }
    });
    let textures = GpuArt::new(&art, legacy.as_ref());
    let mut icon = hotbar::icon_mesh();
    let mut geometry = app::mesh(&world, &textures);
    let mut player = Player::spawn(&world);
    let (mut yaw, mut pitch) = (0_f32, -0.55_f32);
    let mut captured = false;
    let mut menu = None;
    let mut selected = 0;
    let mut last_selection = None;
    let mut tick_carry = 0_f64;
    let recipes: Vec<_> = catalog().recipes.iter().map(recipe_label).collect();
    loop {
        if return_to_client && menu.is_none() && !captured && is_key_pressed(KeyCode::Escape) {
            match crate::client_nav::ask_return(view).await {
                crate::client_nav::ReturnChoice::Stay => {}
                crate::client_nav::ReturnChoice::Leave => return,
                crate::client_nav::ReturnChoice::Save => match state.save(&world, &path) {
                    Ok(()) => return,
                    Err(e) => message = format!("Save failed: {e}"),
                },
            }
        }
        let mut switched = false;
        let dt = get_frame_time().clamp(0., 0.1);
        tick_carry += f64::from(dt) * 20.;
        let ticks = tick_carry as u16;
        tick_carry -= f64::from(ticks);
        let escape = is_key_pressed(KeyCode::Escape);
        let e = is_key_pressed(KeyCode::E);
        if let Some((_, resume)) = menu {
            if escape || e {
                menu = None;
                captured = resume;
                capture(captured);
                switched = true;
            }
        } else if escape && captured {
            captured = false;
            capture(false);
            switched = true;
        } else if is_key_pressed(KeyCode::Enter) && !captured {
            captured = true;
            capture(true);
            switched = true;
        }
        let (mx, my) = mouse_position();
        let pointer = vec2(mx, my);
        let click = is_mouse_button_pressed(MouseButton::Left);
        let bar = BarLayout::new(vec2(screen_width(), screen_height()));
        if captured && !switched {
            let d = mouse_delta_position();
            yaw = (yaw - d.x * screen_width() * 0.0016).rem_euclid(std::f32::consts::TAU);
            pitch = (pitch + d.y * screen_height() * 0.0016).clamp(-1.54, 1.54);
        }
        let flat = vec3(yaw.sin(), 0., -yaw.cos());
        let look = flat * pitch.cos() + Vec3::Y * pitch.sin();
        if captured && !switched && !e {
            let axis = |a, b| is_key_down(a) as i32 as f32 - is_key_down(b) as i32 as f32;
            let dir = flat * axis(KeyCode::W, KeyCode::S)
                + flat.cross(Vec3::Y) * axis(KeyCode::D, KeyCode::A);
            player.tick(&world, dir, is_key_pressed(KeyCode::Space), dt);
        }
        let eye = player.eye();
        let target = hit(&world, eye.to_array(), look.to_array(), 5.);
        if menu.is_none() && !switched && e {
            let station = if target
                .is_some_and(|(cell, _)| world.material(cell) == Some(Material::CraftingTable))
            {
                Station::Workbench
            } else {
                Station::Hands
            };
            menu = Some((station, captured));
            captured = false;
            capture(false);
            switched = true;
        }
        if menu.is_none() && !switched {
            let next = bar.select(
                selected,
                captured,
                is_key_pressed,
                mouse_wheel().1,
                click.then_some(pointer),
            );
            if next != selected {
                selected = next;
                last_selection = Some(get_time());
            }
        }
        let held = captured && !switched && is_mouse_button_down(MouseButton::Left);
        let work = state.mine(
            &mut world,
            target.map(|(cell, _)| cell),
            held,
            selected,
            ticks,
        );
        let (edited, progress) = match work {
            Mining::Progress(a, b) => (false, f32::from(a) / f32::from(b)),
            Mining::Broken => (true, 0.),
            Mining::Failed(e) => {
                message = e;
                (false, 0.)
            }
            Mining::Idle => (
                captured
                    && !switched
                    && is_mouse_button_pressed(MouseButton::Right)
                    && target.is_some_and(|(anchor, prev)| {
                        prev.is_some_and(|cell| {
                            player.can_place(cell)
                                && state.place_against(&mut world, cell, anchor, selected)
                        })
                    }),
                0.,
            ),
        };
        if edited {
            geometry = app::mesh(&world, &textures);
        }
        let taken = state.pickup(player.position().to_array(), ticks);
        if taken > 0 {
            message = format!("Picked up {taken}");
        }
        if is_key_pressed(KeyCode::F5) {
            message = match state.save(&world, &path) {
                Ok(()) => "Survival saved".into(),
                Err(e) => format!("Save failed: {e}"),
            };
        }

        clear_background(Color::from_rgba(110, 150, 178, 255));
        set_camera(&view.camera(eye, look));
        for m in &geometry {
            draw_mesh(m);
        }
        for d in &state.drops {
            let pos = Vec3::from_array(d.cell.map(|v| v as f32 + 0.5));
            let (material, color) = match d.item {
                Item::Coal => (Material::Stone, Color::from_rgba(58, 65, 84, 255)),
                Item::RawIron => (Material::Stone, Color::from_rgba(198, 133, 98, 255)),
                _ => (
                    catalog().item(d.item).place.unwrap_or(Material::Wood),
                    WHITE,
                ),
            };
            draw_cube(
                pos,
                Vec3::splat(0.23),
                Some(textures.face(material, [0, 0, 1], Axis::Y).1),
                color,
            );
        }
        if let Some((cell, _)) = target
            && world.solid(cell)
        {
            draw_cube_wires(
                Vec3::from_array(cell.map(|v| v as f32 + 0.5)),
                Vec3::splat(1.005),
                BLACK,
            );
        }
        set_default_camera();
        let center = vec2(screen_width() / 2., screen_height() / 2.);
        draw_line(center.x - 6., center.y, center.x + 6., center.y, 2., WHITE);
        draw_line(center.x, center.y - 6., center.x, center.y + 6., 2., WHITE);
        if progress > 0. {
            draw_rectangle(center.x - 45., center.y + 15., 90., 4., BLACK);
            draw_rectangle(center.x - 45., center.y + 15., 90. * progress, 4., WHITE);
        }
        draw_rectangle(
            10.,
            10.,
            (screen_width() - 20.).clamp(60., 630.),
            76.,
            Color::from_rgba(18, 23, 31, 213),
        );
        let hint = if !captured && menu.is_none() {
            if return_to_client {
                "Enter: play | Esc: game menu | E: craft"
            } else {
                "Enter: play | Esc: free cursor | E: craft"
            }
        } else {
            "Hold LMB: mine | RMB: place | E: craft | F5: save"
        };
        draw_text(hint, 20., 31., 19., WHITE);
        if let Some((cell, kind)) =
            target.and_then(|(cell, _)| world.material(cell).map(|k| (cell, k)))
        {
            let state_id = world.state_id(cell);
            let def = catalog().state(kind.catalog_id(), state_id).unwrap();
            let label = if def.fallback {
                format!("{} [Atomic placeholder texture]", kind.label())
            } else {
                if state_id == "default" {
                    kind.label().into()
                } else {
                    format!("{} [{state_id}]", kind.label())
                }
            };
            let label = if kind == Material::IronOre {
                format!("{label} | stone pickaxe or better")
            } else {
                label
            };
            draw_text(&label, 20., 53., 16., LIGHTGRAY);
        }
        let remaining = state.slots[selected]
            .filter(|s| catalog().item(s.item).durability > 0)
            .map(|s| catalog().item(s.item).durability - s.wear);
        let note = if message.is_empty() && state.slots.iter().all(Option::is_none) {
            "Start with the three logs under the crosshair"
        } else {
            &message
        };
        draw_text(note, 20., 74., 16., WHITE);
        if let Some(n) = remaining {
            let tool = state.slots[selected].expect("active tool").item.label();
            draw_text(&format!("{tool}: {n} uses"), 20., 107., 17., WHITE);
        }
        if practice {
            draw_text(
                "Ore practice: stone row, coal left / iron right. A / D to a fresh lane.",
                20.,
                132.,
                16.,
                WHITE,
            );
        }
        let alpha = last_selection.map_or(0., |t| {
            ((1.65 - (get_time() - t)) / 0.25).clamp(0., 1.) as f32
        });
        let label = state.slots[selected].map(|s| s.item.label());
        bar.draw_contents(
            selected,
            (!captured && menu.is_none()).then_some(pointer),
            label,
            alpha,
            |i, p, size| {
                if let Some(stack) = state.slots[i] {
                    draw_stack(stack, p, size, &textures, &mut icon)
                }
            },
        );
        if let Some((station, _)) = menu
            && let Some(i) = craft_panel(station, pointer, click && !switched, &recipes, &state)
            && !switched
        {
            message = match state.craft(i, station) {
                Ok(()) => format!(
                    "Made {} x{}",
                    catalog().recipes[i].output.label(),
                    catalog().recipes[i].amount
                ),
                Err(e) => e.into(),
            };
        }
        next_frame().await;
    }
}
