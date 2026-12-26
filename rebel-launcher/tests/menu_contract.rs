#![allow(dead_code)]
#[path = "../src/client_menu/model.rs"]
mod model;
use model::*;

fn hit(rows: &[Row], layout: &Layout, p: macroquad::prelude::Vec2) -> Option<Action> {
    row_at(rows, layout, p).and_then(|i| rows[i].action)
}

#[test]
fn title_leads_to_singleplayer_and_only_active_pointer_hits() {
    let labels = title(&Options::default());
    let screen = Layout::new(1280., 720., 100);
    let primary = labels
        .iter()
        .find(|row| row.action == Some(Action::Open(Page::Solo)))
        .unwrap();
    let realms = labels.iter().find(|row| row.label.ru == "Realms").unwrap();
    let bounds = screen.rect(primary.place);
    assert_eq!(
        hit(&labels, &screen, bounds.center()),
        Some(Action::Open(Page::Solo))
    );
    assert_eq!(
        hit(&labels, &screen, screen.rect(realms.place).center()),
        None
    );
    assert!(bounds.center().x > 639. && bounds.center().x < 641.);
    assert_eq!(Lang::Ru.unavailable(), "В разработке");
    assert_eq!(Lang::En.unavailable(), "In development");
}

#[test]
fn back_returns_to_the_actual_parent_even_for_shared_screens() {
    let mut nav = Nav::new(Page::Title);
    nav.open(Page::Language);
    assert!(nav.back());
    assert_eq!(nav.page(), Page::Title);
    nav.open(Page::Settings);
    nav.open(Page::Language);
    assert!(nav.back());
    assert_eq!(nav.page(), Page::Settings);
    let mut pause = Nav::new(Page::WorldOptions);
    pause.open(Page::WorldMultiplayer);
    assert!(pause.back());
    assert_eq!(pause.page(), Page::WorldOptions);
    assert!(!pause.back());
}

#[test]
fn fov_and_scale_are_bounded_and_no_display_control_is_ambiguous() {
    let mut options = Options::default();
    // Default from the pinned Rustcraft camera settings, not our former 45°.
    assert_eq!(options.fov, 70);
    for _ in 0..15 {
        options.advance_fov();
        options.advance_scale();
        assert!((30..=110).contains(&options.fov));
        assert!([85, 100, 115].contains(&options.scale));
    }
    let layout = Layout::new(435., 300., 115);
    let list = options_page(Page::Graphics, &options);
    for (i, row) in list.iter().enumerate() {
        let rect = layout.rect(row.place);
        assert!(rect.x >= 0. && rect.y >= 0.);
        assert!(rect.x + rect.w <= 435. && rect.y + rect.h <= 300.);
        assert!(
            list[..i]
                .iter()
                .all(|other| rect.intersect(layout.rect(other.place)).is_none())
        );
    }
    assert!(list.iter().any(|r| r.action == Some(Action::Fov)));
    assert!(
        list.iter()
            .any(|r| r.label.en == "VSync" && r.action.is_none())
    );
}

#[path = "../src/client_menu/store.rs"]
mod store;

#[test]
fn preference_restart_round_trips_and_refuses_unknown_format_without_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("client-options.json");
    let values = Options {
        lang: Lang::En,
        fov: 80,
        scale: 115,
    };
    assert_eq!(store::read_options(&path).unwrap(), Options::default());
    store::write_options(&path, values).unwrap();
    assert_eq!(store::read_options(&path).unwrap(), values);
    let prior = Options{fov:45,..values};
    store::write_options(&path,prior).unwrap();
    assert_eq!(store::read_options(&path).unwrap(),prior); // existing deliberate preference remains

    let future = br#"{"version":9000,"lang":"ru"}"#;
    std::fs::write(&path, future).unwrap();
    assert!(store::read_options(&path).is_err());
    assert!(store::write_options(&path, values).is_err());
    assert_eq!(std::fs::read(path).unwrap(), future);
}

#[test]
fn named_world_creation_never_replaces_legacy_or_same_named_world_and_starts_selected_mode() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = dir.path();
    let creative = worlds.join("default.json");
    std::fs::write(&creative, b"untouched").unwrap();
    assert!(store::create_world(worlds, "../default", false).is_err());
    let saved = store::create_world_with_seed(worlds, "Учебный", false, 42).unwrap();
    let mut modified = atomic_client::World::open(&saved.path).unwrap();
    // Find a genuine empty cell instead of assuming flat demo ground at y=0.
    let cell = (1..159).rev().map(|y| [5,y,0]).find(|p| !modified.solid(*p)).unwrap();
    assert!(modified.place(cell, atomic_client::Material::Wood));
    modified.save(&saved.path).unwrap();
    let duplicate = store::create_world_with_seed(worlds, "Учебный", true, -2026).unwrap();
    assert_ne!(saved.path, duplicate.path);
    assert_eq!(store::list_worlds(worlds).unwrap().len(), 2);
    assert_eq!(std::fs::read(&creative).unwrap(), b"untouched");
    assert!(
        atomic_client::World::open(&saved.path)
            .unwrap()
            .solid(cell)
    );
    let survival: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&duplicate.path).unwrap()).unwrap();
    assert_eq!(survival["world"]["terrain"]["seed"], -2026);
    let creative_doc: serde_json::Value = serde_json::from_slice(&std::fs::read(&saved.path).unwrap()).unwrap();
    assert_eq!(creative_doc["terrain"]["seed"], 42);
    assert!(survival["world"].is_object());
    assert_eq!(survival["slots"].as_array().unwrap().len(), 9);
}

#[test]
fn arms_a_single_button_until_release_and_keyboard_skips_unavailable() {
    let opt = Options::default();
    let rows = title(&opt);
    let layout = Layout::new(1920., 1080., 100);
    let start = layout.rect(rows[0].place).center();
    let end = layout.rect(rows[1].place).center();
    assert_eq!(
        release_action(&rows, &layout, row_at(&rows, &layout, start), end),
        None
    );
    assert_eq!(
        release_action(&rows, &layout, row_at(&rows, &layout, start), start),
        Some(Action::Open(Page::Solo))
    );
    assert_eq!(tab(&rows, Some(1), false), Some(3));
    assert_eq!(directional(&rows, Some(0), 0., 1.), Some(1));
}

#[test]
fn supported_pages_keep_buttons_inside_the_logical_canvas_and_off_the_footer() {
    let opt = Options::default();
    for (w, h) in [(550., 420.), (1280., 720.), (1920., 1080.), (435., 300.)] {
        for scale in [85, 100, 115] {
            let frame = Layout::new(w, h, scale);
            let mut menus = vec![
                title(&opt),
                solo(&opt, [true, false, true], &vec!["Мой мир".into(); 5], 0),
                create(&opt, "Мой мир", false, true),
            ];
            for p in [
                Page::Settings,
                Page::Graphics,
                Page::Sounds,
                Page::Controls,
                Page::Language,
                Page::Accessibility,
                Page::Packs,
                Page::Appearance,
                Page::Chat,
                Page::Online,
                Page::Multiplayer,
                Page::Pause,
                Page::WorldOptions,
                Page::WorldMultiplayer,
                Page::GameRules,
                Page::Bindings,
                Page::Mouse,
                Page::Telemetry,
                Page::LocalRules,
            ] {
                menus.push(options_page(p, &opt));
            }
            for menu in menus {
                for (i, r) in menu.iter().enumerate() {
                    let rect = frame.rect(r.place);
                    assert!(
                        rect.x >= 0. && rect.y >= 0. && rect.right() <= w && rect.bottom() <= h
                    );
                    assert!(
                        menu[..i]
                            .iter()
                            .all(|other| rect.intersect(frame.rect(other.place)).is_none())
                    );
                    for l in [Lang::Ru, Lang::En] {
                        assert!(!r.label.get(l).is_empty());
                        if r.action.is_none() {
                            assert_eq!(r.visible_status(l), l.unavailable());
                            assert!(!r.enabled);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn rapid_text_input_applies_native_queue_in_event_order() {
    // Macroquad pushes the native WM_CHAR event at the queue tail, then returns
    // pop() (last event first). Multiple events can arrive before one frame.
    let mut name = String::new();
    store::append_name_batch(&mut name, "Menu ".chars().rev());
    store::append_name_batch(&mut name, "Sample\r".chars().rev());
    assert_eq!(name, "Menu Sample");
    let mut ru = String::new();
    store::append_name_batch(&mut ru, "Моя база".chars().rev());
    assert_eq!(ru, "Моя база");
}

#[path = "../src/client_menu/pack_panel.rs"]
mod pack_panel;

#[test]
fn resource_pack_menu_exposes_the_real_auto_scan_directory_and_a_live_open_action() {
    use rebel_launcher::standalone::GamePaths;
    let tmp = tempfile::tempdir().unwrap();
    let paths = GamePaths::from_data_dir(tmp.path()).unwrap();
    paths.prepare().unwrap();
    let dir = paths.root.join("resourcepacks");
    let menu = pack_panel::PackPanel::load(dir.clone());
    assert!(dir.is_dir());
    assert_eq!(menu.pack.loaded(), 0);
    let ru = menu.lines(Lang::Ru);
    let en = menu.lines(Lang::En);
    assert!(ru[0].contains("Не найден"));
    assert!(en[0].to_ascii_lowercase().contains("not found"));
    assert_eq!(ru[2], dir.to_string_lossy());
    assert_eq!(ru[2], en[2]);
    let page = options_page(Page::Packs, &Options::default());
    assert!(
        page.iter()
            .any(|r| r.enabled && r.label.en == "Open Pack Folder")
    );
    assert!(page.iter().any(|r| r.action == Some(Action::Back)));
}

#[test]
fn numeric_and_text_seed_inputs_preserve_signed_value_and_utf16() {
    assert_eq!(store::seed_value(" -9223372036854775808 "), i64::MIN);
    assert_eq!(store::seed_value("9223372036854775807"), i64::MAX);
    assert_eq!(store::seed_value("0"), 0);
    assert_eq!(store::seed_value("Aa"), 2112);
    assert_eq!(store::seed_value("😀"), 1772899);
}
