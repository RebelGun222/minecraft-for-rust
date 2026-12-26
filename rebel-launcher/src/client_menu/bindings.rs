//! Game-owned key editor. Physical UI clicks remain UI clicks after rebinding Attack / Use.
use super::{
    Fonts, Input,
    model::{self, Action as Ui, Lang, Layout, Options, Page},
    theme,
};
use atomic_client::controls264::{self as ctl, Action, Bindings, Button};
use macroquad::prelude::*;
use std::path::Path;
const PAGE: usize = 8;
// Stable observation ID only: preserve the actual game binding name in settings.
fn visible_id(a: Action)->String { format!("bindings.{}", a.id().to_ascii_lowercase()) }

fn ordered() -> Vec<&'static ctl::Spec<'static>> {
    let mut v: Vec<_> = ctl::reference().iter().filter(|s|Action::from_id(s.id).is_some()).collect();
    v.sort_by_key(|s| Action::from_id(s.id).map_or(128, |a| a as usize));
    v
}
fn commit(p: &Path, new: Bindings, l: Lang) -> (bool, String) {
    match ctl::write(p, new) {
        Ok(()) => {
            ctl::select(new);
            (true, l.text("Сохранено", "Saved").into())
        }
        Err(_) => (
            false,
            l.text(
                "Файл управления не изменён: ошибка записи или неизвестный формат.",
                "Cannot update controls: file unreadable, newer format, or write refused.",
            )
            .into(),
        ),
    }
}
pub(super) fn load(p: &Path) -> bool {
    match ctl::read(p) {
        Ok(b) => {
            ctl::select(b);
            true
        }
        Err(_) => {
            ctl::select(Bindings::default());
            false
        }
    }
}
pub(super) async fn open(fonts: &Fonts, prefs: Options, path: &Path) {
    let l = prefs.lang;
    let all = ordered();
    let mut page = 0_usize;
    let mut listen: Option<Action> = None;
    let mut note = if load(path) {
        String::new()
    } else {
        l.text(
            "Файл не прочитан; оригинал сохранён.",
            "Controls file unreadable; original preserved.",
        )
        .into()
    };
    let mut input = Input::default();
    eprintln!("Atomic client controls: opened");
    next_frame().await;
    loop {
        let b = ctl::active();
        let layout = Layout::new(screen_width(), screen_height(), prefs.scale);
        let mut rows = Vec::new();
        for (i, s) in all.iter().skip(page * PAGE).take(PAGE).enumerate() {
            if let Some(a) = Action::from_id(s.id) {
                let detail = if listen == Some(a) {
                    l.text("Нажми клавишу…", "Press a key…").into()
                } else {
                    format!(
                        "{}{}",
                        b.get(a).name(),
                        if b.conflict(a) {
                            l.text(" · конфликт", " · conflict")
                        } else {
                            ""
                        }
                    )
                };
                rows.push(model::binding_row(
                    i,
                    a.label(true),
                    a.label(false),
                    Some(Ui::KeyChange(a as usize)),
                    detail,
                ).id(visible_id(a)))
            } else {
                let description = s.id.strip_prefix("key.").unwrap_or(s.id);
                let key = s
                    .default
                    .map(|k| {
                        k.strip_prefix("key.keyboard.")
                            .or_else(|| k.strip_prefix("key."))
                            .unwrap_or(k)
                    })
                    .unwrap_or("—");
                rows.push(model::binding_row(
                    i,
                    description,
                    description,
                    None,
                    format!("{key} · {}", l.unavailable()),
                ))
            }
        }
        rows.push(model::binding_row(
            8,
            "Предыдущая",
            "Previous",
            Some(Ui::KeyPage(-1)),
            format!("{} / {}", page + 1, all.len().div_ceil(PAGE)),
        ));
        if page == 0 {
            let n = rows.len() - 1;
            rows[n].enabled = false;
        }
        rows.push(model::binding_row(
            9,
            "Следующая",
            "Next",
            Some(Ui::KeyPage(1)),
            String::new(),
        ));
        if (page + 1) * PAGE >= all.len() {
            let n = rows.len() - 1;
            rows[n].enabled = false;
        }
        rows.push(model::binding_row(
            10,
            "Сбросить назначения",
            "Reset bindings",
            Some(Ui::KeyReset),
            String::new(),
        ));
        rows.push(model::binding_done());
        let capture = listen.is_some();
        let (visual, event) = input.frame(&rows, &layout, !capture);
        let hint = if capture {
            l.text(
                "Клавиша или кнопка мыши. Esc: отмена. Delete: убрать.",
                "Press a key or mouse button. Esc cancels; Delete clears.",
            )
        } else {
            &note
        };
        theme::render(fonts, &layout, Page::Bindings, l, &rows, visual, hint);
        if let Some(a) = listen {
            if is_key_pressed(KeyCode::Escape) {
                listen = None;
                note.clear();
                input = Input::default();
            } else {
                let physical = if is_key_pressed(KeyCode::Delete) {
                    Some(Button::None)
                } else {
                    Button::next_press()
                };
                if let Some(k) = physical {
                    if matches!(
                        k,
                        Button::Key(KeyCode::F | KeyCode::F7 | KeyCode::Enter)
                    ) {
                        note = l
                            .text(
                                "Клавиша пока занята действием Atomic.",
                                "This key is reserved by Atomic for now.",
                            )
                            .into();
                    } else {
                        let mut next = b;
                        next.set(a, k);
                        let (ok, msg) = commit(path, next, l);
                        note = msg;
                        eprintln!(
                            "Atomic client controls: edit {} ({})",
                            a.id(),
                            if ok { "applied" } else { "refused" }
                        );
                    }
                    listen = None;
                    input = Input::default();
                }
            }
        } else if is_key_pressed(KeyCode::Escape) || event == Some(Ui::Back) {
            next_frame().await;
            return;
        } else {
            match event {
                Some(Ui::KeyChange(i)) => {
                    listen = Some(ctl::ACTIONS[i].0);
                    input = Input::default();
                }
                Some(Ui::KeyPage(delta)) => {
                    page = page
                        .saturating_add_signed(delta as isize)
                        .min((all.len() - 1) / PAGE);
                    input = Input::default();
                }
                Some(Ui::KeyReset) => {
                    note = commit(path, Bindings::default(), l).1;
                    input = Input::default();
                }
                _ => {}
            }
        }
        next_frame().await;
        theme::publish_probe();
    }
}

#[cfg(test)]
mod ordinary_bound_input_ids {
    use super::*;
    #[test]
    fn every_game_binding_has_a_unique_visible_identifier() {
        let mut seen=std::collections::HashSet::new();
        for (a,_) in ctl::ACTIONS {
            let id=visible_id(*a);
            assert!(id.starts_with("bindings.key."));
            assert!(!id.contains("key.key."));
            assert!(id.bytes().all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||b"._-".contains(&c)), "{id}");
            assert!(seen.insert(id));
        }
        assert!(seen.contains("bindings.key.inventory"));
        assert!(seen.contains("bindings.key.toggleperspective"));
    }
}
