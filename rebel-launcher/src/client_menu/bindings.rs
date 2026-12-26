//! Game-owned key editor. Physical UI clicks remain UI clicks after rebinding Attack / Use.
use super::{
    Fonts, Input,
    model::{self, Action as Ui, Lang, Layout, Options, Page},
    theme,
};
use atomic_client::controls264::{self as ctl, Action, Bindings, Button};
use macroquad::prelude::*;
use std::path::Path;
const VISIBLE: usize = 10;
const WHEEL_STEP: isize = 2;
// Stable observation ID only: preserve the actual game binding name in settings.
fn visible_id(a: Action)->String { format!("bindings.{}", a.id().to_ascii_lowercase()) }

fn ordered() -> Vec<&'static ctl::Spec<'static>> {
    let mut v: Vec<_> = ctl::reference().iter().filter(|s|Action::from_id(s.id).is_some()).collect();
    v.sort_by_key(|s| Action::from_id(s.id).map_or(128, |a| a as usize));
    v
}
fn scroll_offset(offset: usize, delta:isize, count:usize)->usize {
    offset.saturating_add_signed(delta).min(count.saturating_sub(VISIBLE))
}
fn visible_rows(all:&[&ctl::Spec<'static>],offset:usize,b:Bindings,listen:Option<Action>,l:Lang)->Vec<model::Row>{
    // Only real editable gameplay actions enter this list. The reference
    // catalog remains intact; unimplemented actions are not fake buttons.
    let mut rows=Vec::new();
    for (i,s) in all.iter().skip(offset).take(VISIBLE).enumerate(){
        let a=Action::from_id(s.id).expect("ordered editable action");
        let detail=if listen==Some(a){
            l.text("Нажми клавишу…","Press a key…").into()
        }else{format!("{}{}",b.get(a).name(),if b.conflict(a){l.text(" · конфликт"," · conflict")}else{""})};
        rows.push(model::binding_row(i,a.label(true),a.label(false),Some(Ui::KeyChange(a as usize)),detail).id(visible_id(a)));
    }
    // Original Key Binds Reset All is only active when something changed.
    let mut reset=model::binding_row(VISIBLE,"Сбросить настройки","Reset All",Some(Ui::KeyReset),String::new());
    reset.enabled=b!=Bindings::default();
    rows.push(reset);
    rows.push(model::binding_done());
    rows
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
    let mut offset = 0_usize;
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
        let capture=listen.is_some();
        if !capture{
            // Ordinary list scroll, not an invented page-navigation button.
            // Wheel applies only over the visible key list. Keyboard PageUp/
            // PageDown is a conventional way to move through the same list.
            let wheel=mouse_wheel().1;
            let over=layout.rect(Rect::new(36.,77.,408.,170.)).contains(mouse_position().into());
            let step=if is_key_pressed(KeyCode::PageDown){VISIBLE as isize}
                else if is_key_pressed(KeyCode::PageUp){-(VISIBLE as isize)}
                else if over&&wheel!=0.{if wheel<0.{WHEEL_STEP}else{-WHEEL_STEP}}
                else{0};
            if step!=0{
                let next=scroll_offset(offset,step,all.len());
                if next!=offset{
                    offset=next;
                    // Do not let a click held over a former row select the
                    // new row after scrolling.
                    input=Input::default();
                }
            }
        }
        let rows=visible_rows(&all,offset,b,listen,l);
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
                        Button::Key(KeyCode::F | KeyCode::Enter)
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
    fn scroll_reaches_every_editable_key_and_no_pagination_widget(){
        let all=ordered();
        let mut offset=0;
        let mut seen=std::collections::HashSet::new();
        loop{
            let rows=visible_rows(&all,offset,Bindings::default(),None,Lang::En);
            model::check_audit_rows(Page::Bindings,&format!("origin=title;offset={offset}"),&rows);
            model::check_audit_rows(Page::Bindings,&format!("origin=pause;mode=singleplayer;offset={offset}"),&rows);
            assert!(!rows.iter().any(|r|matches!(r.id.as_str(),"bindings.prev"|"bindings.next")));
            assert!(!rows.iter().find(|r|r.id=="bindings.reset").unwrap().enabled);
            for row in &rows{
                if let Some(Ui::KeyChange(_))=row.action {seen.insert(row.id.clone());}
            }
            let next=scroll_offset(offset,WHEEL_STEP,all.len());
            if next==offset{break}
            offset=next;
        }
        assert_eq!(seen.len(),ctl::ACTIONS.len());
        assert_eq!(scroll_offset(0,-WHEEL_STEP,all.len()),0);
        assert_eq!(scroll_offset(offset,WHEEL_STEP,all.len()),offset);
        let mut changed=Bindings::default();changed.set(Action::Inventory,Button::Key(KeyCode::I));
        let rows=visible_rows(&all,0,changed,None,Lang::Ru);
        assert!(rows.iter().find(|r|r.id=="bindings.reset").unwrap().enabled);
        assert!(rows.iter().find(|r|r.id=="bindings.key.inventory").is_some());
    }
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
