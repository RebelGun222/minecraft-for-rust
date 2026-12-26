mod bindings;
mod model;
mod pack_panel;
mod store;
mod theme;

use super::Fonts;
use atomic_client::{
    ClientView, ReturnChoice, app, crate_app, render_assets::ArtInput, rules::RuleSet, survival_app,
};
use macroquad::prelude::*;
use model::{Action, Lang, Layout, Nav, Options, Page, Row};
use pack_panel::PackPanel;
use rebel_launcher::standalone::{GamePaths, Mode};
use std::sync::Arc;
use store::NamedWorld;

pub(super) fn config() -> Conf {
    Conf {
        window_title: "Atomic Client · Main menu".into(),
        ..app::config()
    }
}

pub(super) async fn enter(mode: Mode, back: bool, local: Option<Arc<RuleSet>>) {
    match GamePaths::discover().and_then(|p| {
        p.prepare()?;
        Ok(p)
    }) {
        Ok(paths) => {
            bindings::load(&paths.root.join("client-bindings.json"));
            let art = PackPanel::load(paths.resource_packs()).art(paths.resources.clone());
            enter_at(
                paths.for_mode(mode),
                mode,
                back,
                local,
                ClientView::default(),
                art,
                None,
            )
            .await
        }
        Err(e) => app::error_screen(&e.to_string()).await,
    }
}

async fn enter_at(
    paths: GamePaths,
    mode: Mode,
    back: bool,
    local: Option<Arc<RuleSet>>,
    view: ClientView,
    art: ArtInput,
    ui_font: Option<&Font>,
) {
    let ready = (|| {
        paths.prepare()?;
        let lock = paths.lock_world()?;
        let texture = paths.texture()?;
        Ok::<_, std::io::Error>((paths, lock, texture))
    })();
    match ready {
        Ok((paths, _lock, texture)) => {
            eprintln!("Atomic client world: {mode:?}");
            let skin = super::profile::Profile::load().preview();
            match mode {
                Mode::Creative => {
                    app::play_with_profile(paths.world, texture, back, view, art, ui_font, skin.as_ref())
                        .await
                }
                Mode::Survival => {
                    survival_app::play_with_profile(paths.world, texture, back, false, local, view, art, ui_font, skin.as_ref())
                        .await
                }
                Mode::MinePractice => {
                    survival_app::play_with_profile(paths.world, texture, back, true, local, view, art, ui_font, skin.as_ref())
                        .await
                }
                Mode::Menu => unreachable!("select concrete world before locking"),
            }
        }
        Err(e) => app::error_screen(&format!("Local game: {e}")).await,
    }
}

#[derive(Default)]
struct Input {
    focus: Option<usize>,
    arm: Option<usize>,
}
impl Input {
    fn frame(
        &mut self,
        rows: &[Row],
        layout: &Layout,
        keys: bool,
    ) -> (theme::FrameState, Option<Action>) {
        let mouse = Vec2::from(mouse_position());
        let hover = model::row_at(rows, layout, mouse);
        if is_mouse_button_pressed(MouseButton::Left) {
            self.arm = hover;
            if hover.is_some() {
                self.focus = None;
            }
        }
        let release = is_mouse_button_released(MouseButton::Left);
        let mut action = if release {
            model::release_action(rows, layout, self.arm.take(), mouse)
        } else {
            None
        };
        let moved = [
            (KeyCode::Left, -1., 0.),
            (KeyCode::Right, 1., 0.),
            (KeyCode::Up, 0., -1.),
            (KeyCode::Down, 0., 1.),
        ]
        .into_iter()
        .find(|&(key, _, _)| is_key_pressed(key));
        if keys {
            if is_key_pressed(KeyCode::Tab) {
                self.focus = model::tab(
                    rows,
                    self.focus,
                    is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift),
                );
            } else if let Some((_, dx, dy)) = moved {
                self.focus = model::directional(rows, self.focus, dx, dy);
            }
            if action.is_none()
                && (is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space))
            {
                action = self
                    .focus
                    .or_else(|| model::tab(rows, None, false))
                    .and_then(|i| rows.get(i))
                    .filter(|r| r.enabled)
                    .and_then(|r| r.action);
            }
        }
        (
            theme::FrameState {
                hover,
                focus: self.focus,
                armed: self.arm,
            },
            action,
        )
    }
}

fn pause_menu(
    view: ClientView,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = ReturnChoice>>> {
    Box::pin(async move {
        let fonts = Fonts::load();
        let prefs = Options {
            lang: if view.russian { Lang::Ru } else { Lang::En },
            fov: view.fov_degrees,
            scale: view.menu_scale,
        };
        let mut nav = Nav::new(Page::Pause);
        let mut input = Input::default();
        eprintln!("Atomic client pause screen: {:?}", nav.page());
        next_frame().await;
        loop {
            let layout = Layout::new(screen_width(), screen_height(), prefs.scale);
            let page = nav.page();
            let rows = model::options_page(page, &prefs);
            let (visual, action) = input.frame(&rows, &layout, true);
            theme::render(&fonts, &layout, page, prefs.lang, &rows, visual, "");
            let action = if is_key_pressed(KeyCode::Escape) {
                Some(Action::Back)
            } else if page == Page::Pause && is_key_pressed(KeyCode::Enter) && input.focus.is_none()
            {
                Some(Action::Save)
            } else if page == Page::Pause && is_key_pressed(KeyCode::Q) {
                Some(Action::Leave)
            } else {
                action
            };
            let choice = match action {
                Some(Action::Back) if !nav.back() => Some(ReturnChoice::Stay),
                Some(Action::Stay) => Some(ReturnChoice::Stay),
                Some(Action::Save) => Some(ReturnChoice::Save),
                Some(Action::Leave) => Some(ReturnChoice::Leave),
                Some(Action::Back) => None,
                Some(Action::Open(p)) => {
                    nav.open(p);
                    None
                }
                _ => {
                    next_frame().await;
                    continue;
                }
            };
            if let Some(choice) = choice {
                eprintln!("Atomic client pause screen: return");
                next_frame().await;
                return choice;
            }
            input = Input::default();
            eprintln!("Atomic client pause screen: {:?}", nav.page());
            next_frame().await;
        }
    })
}

fn rescan(
    paths: &GamePaths,
    named: &mut Vec<NamedWorld>,
    page: &mut usize,
    note: &mut String,
    l: Lang,
) {
    match store::list_worlds(&paths.root.join("worlds")) {
        Ok(list) => *named = list,
        Err(_) => {
            *note = l
                .text(
                    "Именованные миры не удалось прочитать",
                    "Could not read the named worlds",
                )
                .into()
        }
    }
    *page = (*page).min(named.len().saturating_sub(1) / model::NAMED_PAGE);
}

pub(super) async fn run() {
    let paths = match GamePaths::discover().and_then(|p| {
        p.prepare()?;
        Ok(p)
    }) {
        Ok(p) => p,
        Err(e) => {
            app::error_screen(&e.to_string()).await;
            return;
        }
    };
    let fonts = Fonts::load();
    let mut packs = PackPanel::load(paths.resource_packs());
    let key_path=paths.root.join("client-bindings.json");
    bindings::load(&key_path);
    let prefs_path = paths.root.join("client-options.json");
    let (mut prefs, mut note) = match store::read_options(&prefs_path) {
        Ok(p) => (p, String::new()),
        Err(_) => (
            Options::default(),
            "Не удалось прочитать настройки. Файл не изменён.".into(),
        ),
    };
    eprintln!("Atomic client menu: ready");
    eprintln!(
        "Atomic client menu prefs: {:?} {} {}",
        prefs.lang, prefs.fov, prefs.scale
    );
    eprintln!("Atomic client menu screen: Title");
    let mut nav = Nav::new(Page::Title);
    let mut input = Input::default();
    let mut local: Option<Arc<RuleSet>> = None;
    let mut bulk_reference: Option<Arc<RuleSet>> = None;
    let mut named = Vec::<NamedWorld>::new();
    let mut list = 0;
    let mut name = String::new();
    let mut seed_text=String::new(); let mut seed_focus=false;
    let mut editing: Option<String> = None;
    let mut survival = false;
    const BUILTIN: [Mode; 3] = [Mode::Creative, Mode::Survival, Mode::MinePractice];
    set_cursor_grab(false);
    show_mouse(true);

    loop {
        let page = nav.page();
        let l = prefs.lang;
        let editing_now = editing.is_some();
        let consumed_escape = editing_now && is_key_pressed(KeyCode::Escape);
        if consumed_escape {
            if seed_focus {seed_text=editing.take().unwrap()}else{name=editing.take().unwrap()}
        }
        let chars = std::iter::from_fn(get_char_pressed);
        if editing.is_some() {
            if seed_focus {
                let cs:Vec<_>=chars.collect(); for c in cs.into_iter().rev(){
                    if seed_text.chars().count()<128&&!c.is_control(){seed_text.push(c)}
                }
            } else { store::append_name_batch(&mut name, chars); }
            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Tab) {
                editing = None;
            } else if is_key_pressed(KeyCode::Backspace) {
                if seed_focus{seed_text.pop();}else{name.pop();}
            }
        } else {
            chars.for_each(drop);
        }
        let layout = Layout::new(screen_width(), screen_height(), prefs.scale);
        let rows = match page {
            Page::Title => model::title(&prefs),
            Page::Solo => {
                let available = BUILTIN.map(|m| paths.clone().for_mode(m).world.is_file());
                let labels: Vec<_> = named
                    .iter()
                    .map(|world| {
                        format!(
                            "{} · {}",
                            world.name,
                            if world.survival {
                                l.text("Выживание", "Survival")
                            } else {
                                l.text("Творческий", "Creative")
                            }
                        )
                    })
                    .collect();
                model::solo(&prefs, available, &labels, list)
            }
            Page::Create => {
                let shown = if editing.is_some() && !seed_focus {
                    format!("{name}▏")
                } else {
                    name.clone()
                };
                let seed_label=if editing.is_some()&&seed_focus{format!("{seed_text}▏")}else{seed_text.clone()};
                model::create_seeded(&prefs,&shown,survival,store::valid_name(&name),&seed_label)
            }
            _ => model::options_page(page, &prefs),
        };
        let hint = if !note.is_empty() {
            note.as_str()
        } else if page == Page::LocalRules {
            if bulk_reference.is_some() && local.is_none() {
                l.text(
                    "Каталог 26.3: доступны подтверждённые обычные рецепты.",
                    "26.3 catalog: verified ordinary recipes available.",
                )
            } else if local.is_some() {
                l.text("Активен локальный пакет", "Local package is active")
            } else {
                l.text("Выживание: 26.4 · учебная шахта: 26.3", "Survival: 26.4 · practice mine: 26.3")
            }
        } else if page == Page::Bindings {
            l.text(
                "WASD · ЛКМ / ПКМ · 1–9 / колесо · E крафт · Esc: меню сохранения",
                "WASD · LMB / RMB · 1–9 / wheel · E craft · Esc: save menu",
            )
        } else if page == Page::Create && editing.is_some() {
            l.text(
                "Введи имя: Enter подтвердить, Esc отменить",
                "Type a name: Enter accepts, Esc cancels",
            )
        } else {
            ""
        };
        let (visual, mut action) = input.frame(&rows, &layout, !editing_now);
        theme::render(&fonts, &layout, page, l, &rows, visual, hint);
        if page == Page::Packs {
            theme::pack_lines(&fonts, &layout, &packs.lines(l));
        }
        if !consumed_escape && is_key_pressed(KeyCode::Escape) {
            action = Some(if page == Page::Title {
                Action::Exit
            } else {
                Action::Back
            });
        }
        if action.is_none() && !editing_now {
            action = match page {
                Page::Title if is_key_pressed(KeyCode::O) => Some(Action::Open(Page::Settings)),
                Page::Solo => [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3]
                    .into_iter()
                    .position(is_key_pressed)
                    .map(Action::Builtin),
                Page::LocalRules if is_key_pressed(KeyCode::L) => Some(Action::LoadRules),
                _ => None,
            };
        }
        let view = ClientView {
            fov_degrees: prefs.fov,
            russian: l == Lang::Ru,
            menu_scale: prefs.scale,
            pause_menu: Some(pause_menu),
        };
        let mut play = None;
        let mut crate_trial = false;
        let mut slab_trial = false;
        let mut stair_trial = false;
        match action {
            Some(Action::Exit) => return,
            Some(Action::Back) => {
                if nav.back() {
                    note.clear();
                    input = Input::default();
                    editing = None;
                }
            }
            Some(Action::Open(Page::Bindings)) => {
                bindings::open(&fonts,prefs,&key_path).await; input=Input::default();
            }
            Some(Action::Open(p)) => {
                nav.open(p);
                note.clear();
                input = Input::default();
                editing = None;
                if p == Page::Packs {
                    packs.refresh();
                }
                if p == Page::Solo {
                    rescan(&paths, &mut named, &mut list, &mut note, l);
                }
                if p == Page::Create {
                    seed_focus=false;seed_text.clear();
                    name = l.text("Новый мир", "New World").into();
                    survival = false;
                }
            }
            Some(Action::Builtin(i)) => {
                if let Some(mode) = BUILTIN.get(i).copied() {
                    play = Some((paths.clone().for_mode(mode), mode));
                }
            }
            Some(Action::CratePractice) => crate_trial = true,
            Some(Action::SlabPractice) => slab_trial = true,
            Some(Action::StairPractice) => stair_trial = true,
            Some(Action::Named(i)) => {
                if let Some(world) = named.get(i) {
                    let mut p = paths.clone();
                    p.world = world.path.clone();
                    play = Some((
                        p,
                        if world.survival {
                            Mode::Survival
                        } else {
                            Mode::Creative
                        },
                    ));
                }
            }
            Some(Action::ListPage(delta)) => {
                list = list.saturating_add_signed(isize::from(delta));
                input = Input::default();
            }
            Some(Action::SetLang(_) | Action::Fov | Action::Scale) => {
                let mut candidate = prefs;
                match action.expect("already present") {
                    Action::SetLang(lang) => candidate.lang = lang,
                    Action::Fov => candidate.advance_fov(),
                    Action::Scale => candidate.advance_scale(),
                    _ => unreachable!(),
                }
                if candidate != prefs {
                    match store::write_options(&prefs_path, candidate) {
                        Ok(()) => {
                            prefs = candidate;
                            note.clear();
                            eprintln!(
                                "Atomic client menu prefs: {:?} {} {}",
                                prefs.lang, prefs.fov, prefs.scale
                            );
                        }
                        Err(_) => {
                            note = l
                                .text(
                                    "Настройки не сохранены. Исходный файл не изменён.",
                                    "Settings not saved. Previous file was not replaced.",
                                )
                                .into()
                        }
                    }
                }
            }
            Some(Action::OpenPackFolder) => {
                note = match packs.reveal() {
                    Ok(()) => {
                        eprintln!("Atomic resources: folder open requested");
                        l.text("Запрошено открытие папки", "Requested opening the folder")
                            .into()
                    }
                    Err(e) => {
                        eprintln!("Atomic resources: folder open failed ({e})");
                        l.text(
                            "Не удалось открыть папку. Путь указан выше.",
                            "Could not open the folder. See the path above.",
                        )
                        .into()
                    }
                };
            }
            Some(Action::LoadRules) => {
                let rules_path = paths.local_rules();
                let catalog_path = paths.resources.join("catalog-26.3");
                if matches!(rules_path.try_exists(), Ok(false))
                    && !matches!(catalog_path.try_exists(), Ok(false))
                {
                    note = match atomic_client::bulk_catalog::BulkCatalog::load(&catalog_path)
                        .and_then(|catalog| {
                            Ok((catalog.sections().len(), catalog.ordinary_rules()?))
                        }) {
                        Ok((sections, rules)) => {
                            eprintln!(
                                "Atomic reference catalog: loaded {sections} pinned sections; only proven ordinary recipes enabled"
                            );
                            bulk_reference = Some(Arc::new(rules));
                            format!(
                                "{} {sections}",
                                l.text("Каталог 26.3, разделов:", "26.3 catalog, sections:")
                            )
                        }
                        Err(e) => {
                            eprintln!(
                                "Atomic reference catalog: rejected, previous rules preserved: {e}"
                            );
                            l.text(
                                "Каталог не принят. Предыдущий выбор не изменён.",
                                "Catalog rejected. Previous selection is unchanged.",
                            )
                            .into()
                        }
                    };
                    continue;
                }
                note = match RuleSet::load_path(&rules_path).and_then(|r| {
                    r.check_practice()?;
                    Ok(r)
                }) {
                    Ok(r) => {
                        let (n, m) = r.counts();
                        eprintln!("Atomic client rules: loaded {n} recipes, {m} tables");
                        local = Some(Arc::new(r));
                        format!(
                            "{} {n} / {m}",
                            l.text(
                                "Пакет принят: рецепты / таблицы",
                                "Accepted: recipes / tables"
                            )
                        )
                    }
                    Err(e) => {
                        eprintln!("Atomic client rules: rejected, previous rules preserved: {e}");
                        l.text(
                            "Пакет не принят. Предыдущий выбор не изменён.",
                            "Package rejected. Previous selection is unchanged.",
                        )
                        .into()
                    }
                };
            }
            Some(Action::ResetRules) => {
                local = None;
                bulk_reference = None;
                note = l
                    .text(
                        "Выбраны встроенные правила Рудника",
                        "Built-in practice rules selected",
                    )
                    .into();
            }
            Some(Action::Name) => {
                if editing.is_none() || seed_focus {editing=Some(name.clone());name.clear();}
                seed_focus=false; input=Input::default();
            }
            Some(Action::Seed) => {
                if editing.is_none() || !seed_focus {editing=Some(seed_text.clone());seed_text.clear();}
                seed_focus=true; input=Input::default();
            }
            Some(Action::CycleMode) => {
                survival = !survival;
                editing = None;
            }
            Some(Action::Create) => {
                editing = None;
                match store::create_world_with_seed(&paths.root.join("worlds"),&name,survival,store::seed_value(&seed_text)) {
                    Ok(world) => {
                        let mut p = paths.clone();
                        p.world = world.path;
                        play = Some((
                            p,
                            if world.survival {
                                Mode::Survival
                            } else {
                                Mode::Creative
                            },
                        ));
                    }
                    Err(_) => {
                        note = l
                            .text(
                                "Не удалось создать мир. Другие миры не изменены.",
                                "Could not create the world. Existing worlds were not changed.",
                            )
                            .into()
                    }
                }
            }
            Some(Action::Stay | Action::Save | Action::Leave | Action::KeyChange(_) | Action::KeyPage(_) | Action::KeyReset) | None => {}
        }
        if crate_trial || slab_trial || stair_trial {
            let mut spot = paths.clone();
            spot.world.set_file_name(if stair_trial {
                "stairs-practice.json"
            } else if slab_trial {
                "slab-practice.json"
            } else {
                "crate-practice.json"
            });
            next_frame().await;
            match spot.lock_world() {
                Ok(_lock) => {
                    packs.refresh();
                    let art = packs.art(spot.resources);
                    if stair_trial {
                        eprintln!("Atomic client world: StairPractice");
                        atomic_client::play_stair_practice(&spot.world, view, art, &fonts.ui).await;
                    } else if slab_trial {
                        eprintln!("Atomic client world: SlabPractice");
                        atomic_client::play_slab_practice(&spot.world, view, art, &fonts.ui).await;
                    } else {
                        eprintln!("Atomic client world: CratePractice");
                        crate_app::play(&spot.world, view, art, &fonts.ui).await;
                    }
                }
                Err(e) => app::error_screen(&format!("Practice room: {e}")).await,
            }
            set_cursor_grab(false);
            show_mouse(true);
            eprintln!("Atomic client menu: returned");
            nav = Nav::new(Page::Title);
            note.clear();
            input = Input::default();
        }
        if let Some((p, mode)) = play {
            if mode == Mode::MinePractice {
                eprintln!(
                    "Atomic client practice rules: {}",
                    if local.is_some() { "local" } else { "builtin" }
                );
            }
            eprintln!("Atomic client camera FOV: {}", view.fov_degrees);
            next_frame().await;
            packs.refresh();
            let art = packs.art(p.resources.clone());
            let rules = match mode {
                Mode::Survival => bulk_reference.clone(),
                Mode::MinePractice => local.clone(),
                _ => None,
            };
            enter_at(p, mode, true, rules, view, art, Some(&fonts.ui)).await;
            set_cursor_grab(false);
            show_mouse(true);
            eprintln!("Atomic client menu: returned");
            nav = Nav::new(Page::Title);
            note.clear();
            editing = None;
            input = Input::default();
        }
        if nav.page() != page {
            eprintln!("Atomic client menu screen: {:?}", nav.page());
        }
        next_frame().await;
    }
}
