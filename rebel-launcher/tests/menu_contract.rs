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
        view_bobbing:false,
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
    assert_eq!(tab(&rows, Some(0), false), Some(3));
    assert_eq!(directional(&rows, Some(0), 0., 1.), Some(4));
}

#[test]
fn supported_pages_keep_buttons_inside_the_logical_canvas_and_off_the_footer() {
    let opt = Options::default();
    for (w, h) in [(550., 420.), (1280., 720.), (1920., 1080.), (435., 300.)] {
        for scale in [85, 100, 115] {
            let frame = Layout::new(w, h, scale);
            let mut menus = vec![
                title(&opt),
                solo(&opt, &vec![WorldRow{name:"Мой мир".into(),detail:"Выживание".into(),managed:true};5], 0,Some(0),true),
                solo(&opt,&[],0,None,false),
                create_seeded(&opt,"Мой мир",true,true,"42",CreateTab::World),
                create_seeded(&opt,"Мой мир",true,true,"42",CreateTab::More),
                edit_world(&opt,"Мой мир",true),
                delete_confirm(&opt,"Мой мир"),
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
                            assert!(!r.visible_status(l).is_empty());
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


#[test]
fn ordinary_menu_requires_selection_and_never_exposes_technical_rooms(){
    let opt=Options::default();
    let list=vec![WorldRow{name:"A".into(),detail:"Survival".into(),managed:true},
        WorldRow{name:"Legacy".into(),detail:"Creative".into(),managed:false}];
    for chosen in [None,Some(0),Some(1)]{
        let rows=solo(&opt,&list,0,chosen,chosen==Some(0));
        let row=|id:&str|rows.iter().find(|r|r.id==id).unwrap();
        assert_eq!(row("solo.play").enabled,chosen.is_some());
        assert_eq!(row("solo.edit").enabled,chosen==Some(0));
        assert_eq!(row("solo.delete").enabled,chosen==Some(0));
        assert_eq!(row("solo.recreate").enabled,chosen==Some(0));
        assert_eq!(row("solo.world.0").action,Some(Action::Named(0)));
        assert_eq!(row("solo.world.0").selected,chosen==Some(0));
        assert!(!rows.iter().any(|r|matches!(r.action,Some(Action::Builtin(_)|Action::CratePractice|Action::SlabPractice|Action::StairPractice))));
    }
    let rows=title(&opt);
    assert!(rows.iter().take(3).all(|r|r.place.center().x==240.));
    assert_eq!(rows.iter().find(|r|r.id=="title.settings").unwrap().place.y,rows.iter().find(|r|r.id=="title.quit").unwrap().place.y);
    assert!(!rows.iter().find(|r|r.id=="title.multiplayer").unwrap().enabled);
}

#[test]
fn explicit_create_tabs_and_confirm_cancel_are_real_and_bounded(){
    let opt=Options::default();
    for tab in [CreateTab::Game,CreateTab::World,CreateTab::More]{
        let rows=create_seeded(&opt,"My World",true,true,"-2026",tab);
        let row=|id:&str|rows.iter().find(|r|r.id==id);
        assert_eq!(row("create.commit").unwrap().action,Some(Action::Create));
        assert_eq!(row("create.seed").is_some(),tab==CreateTab::World);
        assert_eq!(row("create.mode").is_some(),tab==CreateTab::Game);
        if let Some(difficulty)=row("create.difficulty"){assert!(!difficulty.enabled);}
        assert_eq!(rows.iter().filter(|r|r.selected).count(),1);
    }
    let confirm=delete_confirm(&opt,"A");
    let first=tab(&confirm,None,false).unwrap();
    assert_eq!(confirm[first].action,Some(Action::Back));
    assert_eq!(confirm.iter().find(|r|r.id=="delete.confirm").unwrap().action,Some(Action::ConfirmDelete));
}

#[test]
fn selected_rename_and_delete_only_change_verified_metadata(){
    let dir=tempfile::tempdir().unwrap();
    let worlds=dir.path();
    let a=store::create_world_with_seed(worlds,"A",false,42).unwrap();
    let b=store::create_world_with_seed(worlds,"B",true,43).unwrap();
    let a_saved=std::fs::read(&a.path).unwrap();
    let b_saved=std::fs::read(&b.path).unwrap();
    store::rename_world(worlds,&a,"A renamed").unwrap();
    assert!(store::retire_world(worlds,&a).is_err()); // stale confirmation cannot delete
    let renamed=store::list_worlds(worlds).unwrap().into_iter().find(|w|w.path==a.path).unwrap();
    assert_eq!(renamed.name,"A renamed");
    assert_eq!(std::fs::read(&a.path).unwrap(),a_saved);
    store::retire_world(worlds,&renamed).unwrap();
    let listed=store::list_worlds(worlds).unwrap();
    assert_eq!(listed.len(),1);
    assert_eq!(listed[0].path,b.path);
    assert_eq!(std::fs::read(&a.path).unwrap(),a_saved);
    assert_eq!(std::fs::read(&b.path).unwrap(),b_saved);
    assert!(a.path.parent().unwrap().join("retired-meta.json").is_file());
    assert!(!a.path.parent().unwrap().join("meta.json").exists());
    assert!(store::retire_world(worlds,&renamed).is_err());
    let legacy=worlds.join("default.json");
    atomic_client::World::starter().save(&legacy).unwrap();
    let listed=store::playable_worlds(worlds).unwrap();
    let legacy_world=listed.iter().find(|w|w.path==legacy).unwrap();
    assert!(!legacy_world.managed);
    assert!(store::retire_world(worlds,legacy_world).is_err());
    assert!(legacy.is_file());
}

#[test]
fn recreate_uses_exact_signed_seed_validated_mode_new_id_and_no_world_edits(){
    let dir=tempfile::tempdir().unwrap();let worlds=dir.path();
    let source=store::create_world_with_seed(worlds,"A long original world with edits",false,i64::MIN).unwrap();
    let mut opened=atomic_client::World::open(&source.path).unwrap();
    let cell=(1..159).rev().map(|y|[5,y,0]).find(|c|!opened.solid(*c)).unwrap();
    assert!(opened.place(cell,atomic_client::Material::Wood));
    opened.save(&source.path).unwrap();
    let source_bytes=std::fs::read(&source.path).unwrap();
    let copy=store::recreate_options(worlds,&source,Lang::En).unwrap();
    assert_eq!(copy.seed,i64::MIN);
    assert!(!copy.survival);
    assert!(copy.name.ends_with(" - Copy")&&store::valid_name(&copy.name));
    let copied=store::create_world_with_seed(worlds,&copy.name,copy.survival,copy.seed).unwrap();
    assert_ne!(source.path,copied.path);
    assert_eq!(atomic_client::World::verified_recreate_seed(&copied.path,false).unwrap(),i64::MIN);
    let mut fresh=atomic_client::World::open(&copied.path).unwrap();
    assert!(!fresh.solid(cell),"Re-create copied a source construction");
    let other=(1..159).rev().map(|y|[6,y,0]).find(|c|!fresh.solid(*c)).unwrap();
    assert!(fresh.place(other,atomic_client::Material::Wood));fresh.save(&copied.path).unwrap();
    assert_eq!(std::fs::read(&source.path).unwrap(),source_bytes);
    let survival=store::create_world_with_seed(worlds,"Выживание",true,i64::MIN).unwrap();
    let before=std::fs::read(&survival.path).unwrap();
    let copy=store::recreate_options(worlds,&survival,Lang::Ru).unwrap();
    assert_eq!(copy.seed,i64::MIN);assert!(copy.survival&&copy.name.ends_with(" — копия"));
    let dst=store::create_world_with_seed(worlds,&copy.name,copy.survival,copy.seed).unwrap();
    assert_ne!(dst.path,survival.path);
    assert_eq!(atomic_client::World::verified_recreate_seed(&dst.path,true).unwrap(),i64::MIN);
    assert!(atomic_client::World::verified_recreate_seed(&dst.path,false).is_err());
    assert_eq!(std::fs::read(&survival.path).unwrap(),before);
    assert_eq!(store::list_worlds(worlds).unwrap().len(),4);
}

#[test]
fn recreate_rejects_legacy_fake_seed_descriptor_and_symlink(){
    let tmp=tempfile::tempdir().unwrap();let worlds=tmp.path();
    let selected=store::create_world_with_seed(worlds,"Valid",false,-2026).unwrap();
    let doc:serde_json::Value=serde_json::from_slice(&std::fs::read(&selected.path).unwrap()).unwrap();
    let fake_dir=worlds.join("created/world-0099");std::fs::create_dir(&fake_dir).unwrap();
    let fake_path=fake_dir.join("world.json");
    let mut fake=doc.clone();fake["terrain"]["version"]=serde_json::json!(99);
    std::fs::write(&fake_path,serde_json::to_vec(&fake).unwrap()).unwrap();
    std::fs::write(fake_dir.join("meta.json"),r#"{"version":1,"name":"Fake","mode":"creative"}"#).unwrap();
    let fake=store::list_worlds(worlds).unwrap().into_iter().find(|w|w.path==fake_path).unwrap();
    assert!(store::recreate_options(worlds,&fake,Lang::En).is_err(),"seed-shaped JSON bypassed production validator");
    let legacy_path=worlds.join("default.json");
    atomic_client::World::starter().save(&legacy_path).unwrap();
    let legacy=store::playable_worlds(worlds).unwrap().into_iter().find(|w|w.path==legacy_path).unwrap();
    assert!(store::recreate_options(worlds,&legacy,Lang::En).is_err());
    let wrong_mode=store::NamedWorld{survival:true,..selected.clone()};
    assert!(store::recreate_options(worlds,&wrong_mode,Lang::En).is_err());
    #[cfg(unix)]{
        let dir=worlds.join("created/world-0098");std::fs::create_dir(&dir).unwrap();
        let target=dir.join("world.json");
        std::os::unix::fs::symlink(&selected.path,&target).unwrap();
        std::fs::write(dir.join("meta.json"),r#"{"version":1,"name":"Link","mode":"creative"}"#).unwrap();
        let injected=store::NamedWorld{path:target.clone(),name:"Link".into(),managed:true,survival:false};
        assert!(store::recreate_options(worlds,&injected,Lang::En).is_err());
        assert!(atomic_client::World::verified_recreate_seed(&target,false).is_err());
        assert!(store::check_recreate_target(worlds,&injected).is_err());
        let external=tmp.path().join("other-lock");std::fs::write(&external,b"unchanged").unwrap();
        let lock=selected.path.with_extension("lock");
        std::os::unix::fs::symlink(&external,&lock).unwrap();
        assert!(store::check_recreate_target(worlds,&selected).is_err());
        assert_eq!(std::fs::read(&external).unwrap(),b"unchanged");

    }
}

#[test]
fn canonical_accessibility_bobbing_is_one_real_setting_not_a_video_or_keybind_alias() {
    let mut opts=Options::default();
    let title_rows=title(&opts);
    assert_eq!(title_rows.iter().find(|r|r.id=="title.accessibility").unwrap().action,Some(Action::Open(Page::Accessibility)));
    assert_eq!(options_page(Page::Settings,&opts).iter().find(|r|r.id=="settings.accessibility").unwrap().action,Some(Action::Open(Page::Accessibility)));
    for lang in [Lang::Ru,Lang::En] {
        opts.lang=lang;
        for enabled in [true,false] {
            opts.view_bobbing=enabled;
            let rows=options_page(Page::Accessibility,&opts);
            let bob=rows.iter().find(|r|r.id=="accessibility.view_bobbing").unwrap();
            assert!(bob.enabled);
            assert_eq!(bob.action,Some(Action::ToggleViewBobbing));
            assert_eq!(bob.label.get(lang),lang.text("Покачивание камеры","View Bobbing"));
            assert_eq!(bob.detail,if enabled {lang.text("Вкл.","On")}else{lang.text("Выкл.","Off")});
            let layout=Layout::new(1000.,680.,100);
            assert_eq!(row_at(&rows,&layout,layout.rect(bob.place).center()).map(|i| rows[i].action).flatten(),Some(Action::ToggleViewBobbing));
            assert!(!options_page(Page::Graphics,&opts).iter().any(|r|r.action==Some(Action::ToggleViewBobbing)));
        }
    }
}

#[test]
fn preference_v1_keeps_existing_bytes_until_explicit_v2_bob_change_and_invalid_v2_is_rejected() {
    let dir=tempfile::tempdir().unwrap();
    let path=dir.path().join("client-options.json");
    let canary=dir.path().join("world.json");
    std::fs::write(&canary,b"exact original world").unwrap();
    let old=br#"{"version":1,"language":"en","fov":80,"menuScale":115}"#;
    std::fs::write(&path,old).unwrap();
    let original=store::read_options(&path).unwrap();
    assert!(original.view_bobbing);assert_eq!((original.lang,original.fov,original.scale),(Lang::En,80,115));
    assert_eq!(std::fs::read(&path).unwrap(),old);
    let mut changed=original;
    changed.toggle_view_bobbing();
    store::write_options(&path,changed).unwrap();
    assert_eq!(store::read_options(&path).unwrap(),changed);
    let value:serde_json::Value=serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(value,serde_json::json!({"version":2,"language":"en","fov":80,"menuScale":115,"viewBobbing":false}));
    changed.toggle_view_bobbing();
    store::write_options(&path,changed).unwrap();
    assert_eq!(store::read_options(&path).unwrap(),original);
    for bad in [
        br#"{"version":2,"language":"en","fov":80,"menuScale":115}"#.as_slice(),
        br#"{"version":2,"language":"en","fov":80,"menuScale":115,"viewBobbing":"false"}"#,
        br#"{"version":2,"language":"en","fov":80,"menuScale":115,"viewBobbing":null}"#,
        br#"{"version":2,"language":"en","fov":80,"menuScale":115,"viewBobbing":false,"other":true}"#,
        br#"{"version":1,"language":"en","fov":80,"menuScale":115,"viewBobbing":false}"#,
        br#"{"version":3,"language":"en","fov":80,"menuScale":115,"viewBobbing":false}"#,
    ]{
        std::fs::write(&path,bad).unwrap();
        assert!(store::read_options(&path).is_err());
        assert!(store::write_options(&path,original).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),bad);
    }
    assert_eq!(std::fs::read(&canary).unwrap(),b"exact original world");
}
