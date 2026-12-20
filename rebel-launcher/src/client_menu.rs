use super::{A, FG, Fonts, MUTED, PANEL, area, cmd, text};
use atomic_client::{app, rules::RuleSet, survival_app};
use macroquad::prelude::*;
use rebel_launcher::standalone::{GamePaths, Mode};
use std::sync::Arc;

pub(super) fn config() -> Conf {
    Conf {
        window_title: "Atomic Client · Main menu".into(),
        ..app::config()
    }
}

pub(super) async fn enter(mode: Mode, back: bool, local: Option<Arc<RuleSet>>) {
    let ready = (|| {
        let paths = GamePaths::discover()?.for_mode(mode);
        paths.prepare()?;
        let lock = paths.lock_world()?;
        let texture = paths.texture()?;
        Ok::<_, std::io::Error>((paths, lock, texture))
    })();
    match ready {
        Ok((paths, _lock, texture)) => {
            eprintln!("Atomic client world: {mode:?}");
            match mode {
                Mode::Creative => app::play_in_menu(paths.world, texture, back).await,
                Mode::Survival => {
                    survival_app::play_in_menu(paths.world, texture, back, false, None).await
                }
                Mode::MinePractice => {
                    survival_app::play_in_menu(paths.world, texture, back, true, local).await
                }
                Mode::Menu => unreachable!("select concrete world before locking"),
            }
        }
        Err(e) => app::error_screen(&format!("Local game: {e}")).await,
    }
}

pub(super) async fn run() {
    let paths = match GamePaths::discover() {
        Ok(p) => p,
        Err(e) => {
            app::error_screen(&e.to_string()).await;
            return;
        }
    };
    let fonts = Fonts::load();
    let mut local = None;
    let mut result = String::new();
    let mut settings = false;
    eprintln!("Atomic client menu: ready");
    set_cursor_grab(false);
    show_mouse(true);
    loop {
        set_default_camera();
        clear_background(Color::from_rgba(18, 21, 30, 255));
        let w = (screen_width() - 24.).clamp(200., 590.);
        let x = ((screen_width() - w) / 2.).max(0.);
        let s = ((screen_height() - 300.) / 25.).clamp(0., 8.);
        text(&fonts.mono, "ATOMIC / CLIENT", x, 34. + s, 16, A);
        text(
            &fonts.title,
            if settings {
                "Настройки игры"
            } else {
                "Главное меню"
            },
            x,
            75. + s,
            31,
            FG,
        );
        if settings {
            let active = if local.is_some() {
                "Выбран локальный пакет"
            } else {
                "Выбраны встроенные правила Рудника"
            };
            text(&fonts.ui, active, x, 115. + s, 17, FG);
            text(
                &fonts.ui,
                "resources/rules-26.3.json · выбирается только здесь",
                x,
                143. + s,
                14,
                MUTED,
            );
            if cmd(
                &fonts,
                "Загрузить локальный пакет",
                Rect::new(x, 164. + s, w, 38.),
                true,
                true,
            ) || is_key_pressed(KeyCode::L)
            {
                result = match RuleSet::load_path(&paths.local_rules()).and_then(|r| {
                    r.check_practice()?;
                    Ok(r)
                }) {
                    Ok(r) => {
                        let (n, m) = r.counts();
                        eprintln!("Atomic client rules: loaded {n} recipes, {m} tables");
                        local = Some(Arc::new(r));
                        format!(
                            "Пакет принят: {n} рецептов, {m} таблиц. Только Рудник использует доступные правила."
                        )
                    }
                    Err(e) => {
                        eprintln!("Atomic client rules: rejected, previous rules preserved");
                        format!("Пакет не принят. Текущий не изменён. {e}")
                    }
                };
            }
            if cmd(
                &fonts,
                "Вернуть встроенные правила",
                Rect::new(x, 210. + s, w, 38.),
                false,
                true,
            ) {
                local = None;
                result = "Выбраны встроенные правила".into();
            }
            if cmd(
                &fonts,
                "Назад [Esc]",
                Rect::new(x, 256. + s, w, 38.),
                false,
                true,
            ) || is_key_pressed(KeyCode::Escape)
            {
                settings = false;
            }
        } else {
            text(
                &fonts.ui,
                "Выбери мир. Другие сохранения не меняются.",
                x,
                114. + s,
                16,
                MUTED,
            );
            let mut selected = None;
            for (i, (label, key, mode)) in [
                ("1  Творческий", KeyCode::Key1, Mode::Creative),
                ("2  Выживание", KeyCode::Key2, Mode::Survival),
                ("3  Рудник", KeyCode::Key3, Mode::MinePractice),
            ]
            .into_iter()
            .enumerate()
            {
                let profile = paths.clone().for_mode(mode);
                let note = if profile.world.is_file() {
                    "Продолжить"
                } else {
                    "Новый мир"
                };
                let y = 135. + s + i as f32 * 46.;
                area(Rect::new(x, y, w, 40.), PANEL);
                if cmd(&fonts, label, Rect::new(x, y, w * 0.67, 40.), i == 0, true)
                    || is_key_pressed(key)
                {
                    selected = Some(mode);
                }
                text(&fonts.ui, note, x + w * 0.70, y + 24., 13, MUTED);
            }
            if cmd(
                &fonts,
                "Настройки игры [O]",
                Rect::new(x, 277. + s, w, 38.),
                false,
                true,
            ) || is_key_pressed(KeyCode::O)
            {
                settings = true;
            }
            if cmd(
                &fonts,
                "Закрыть игру [Esc]",
                Rect::new(x, 323. + s, w, 38.),
                false,
                true,
            ) || is_key_pressed(KeyCode::Escape)
            {
                return;
            }
            if let Some(mode) = selected {
                next_frame().await;
                enter(mode, true, local.clone()).await;
                set_cursor_grab(false);
                show_mouse(true);
                eprintln!("Atomic client menu: returned");
                next_frame().await;
            }
        }
        if !result.is_empty() {
            let chunks: Vec<char> = result.chars().take(240).collect();
            let letters = (w / 7.4).max(20.) as usize;
            for (i, line) in chunks.chunks(letters).enumerate() {
                text(
                    &fonts.ui,
                    &line.iter().collect::<String>(),
                    x,
                    390. + s + i as f32 * 17.,
                    14,
                    MUTED,
                );
            }
        }
        next_frame().await;
    }
}
