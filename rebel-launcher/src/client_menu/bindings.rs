//! Game-owned key editor. Physical UI clicks remain UI clicks after rebinding Attack / Use.
use super::{
    Fonts, Input,
    model::{self, Action as Ui, Lang, Layout, Options, Page},
    theme,
};
use atomic_client::controls264::{self as ctl, Action, Bindings, Button};
use macroquad::prelude::*;
use std::path::Path;
const VISIBLE: usize = 8;
const WHEEL_STEP: isize = 2;
const LIST_AREA: Rect = Rect::new(36.,73.,408.,218.);
const SCROLL_HIT:Rect=Rect::new(438.,73.,8.,218.);
const CATEGORIES: &[&str] = &["movement","misc","gameplay","inventory"];
const LABEL_TSV: &str = include_str!("../../../docs/menus/binding-labels-v2-264.tsv");

#[derive(Clone, Copy)]
struct LabelEntry {
    id: &'static str,
    category: &'static str,
    label: model::Label,
}
static LABELS: std::sync::LazyLock<Vec<LabelEntry>> = std::sync::LazyLock::new(|| {
    LABEL_TSV.lines().skip(1).map(|line| {
        let mut f=line.split('\t');
        let id=f.next().unwrap();let category=f.next().unwrap();
        let en=f.next().unwrap();let ru=f.next().unwrap();
        assert!(f.next().is_none());
        LabelEntry{id,category,label:model::Label::new(ru,en)}
    }).collect()
});
fn label(id:&str)->LabelEntry {
    *LABELS.iter().find(|e|e.id==id).expect("checked binding UI label")
}
fn button_name(button:Button,lang:Lang)->String {
    let id=button.code().unwrap_or("key.keyboard.unknown");
    // Physical letters/digits use their uppercase printable names.  This
    // backend does not expose an independent scancode-to-layout text map.
    if let Some(key)=id.strip_prefix("key.keyboard.").filter(|s|s.len()==1){
        return key.to_ascii_uppercase();
    }
    label(id).label.get(lang).to_owned()
}
fn visible_id(a: Action)->String { format!("bindings.{}", a.id().to_ascii_lowercase()) }
fn reset_id(a:Action)->String {format!("bindings.reset.{}",a.id().to_ascii_lowercase())}

fn ordered(lang:Lang) -> Vec<Action> {
    // Only registered working actions receive a control.  The Sneak label
    // is available for integration but does not create a fake action itself.
    let mut v: Vec<_> = ctl::ACTIONS.iter().map(|&(a,_)|a).collect();
    v.sort_by(|a,b| {
        let a=label(a.id());let b=label(b.id());
        let rank=|c| CATEGORIES.iter().position(|x|*x==c).expect("known category");
        rank(a.category).cmp(&rank(b.category)).then_with(||a.label.get(lang).cmp(b.label.get(lang)))
    });
    v
}
fn scroll_offset(offset: usize, delta:isize, count:usize)->usize {
    offset.saturating_add_signed(delta).min(count.saturating_sub(VISIBLE))
}
fn scroll_step(over:bool,wheel:f32,page_down:bool,page_up:bool,capture:bool)->isize {
    if capture {0}
    else if page_down {VISIBLE as isize}
    else if page_up {-(VISIBLE as isize)}
    else if over&&wheel!=0. {if wheel<0. {WHEEL_STEP} else {-WHEEL_STEP}}
    else {0}
}
fn seek_scrollbar(local_y:f32,count:usize)->usize {
    let max=count.saturating_sub(VISIBLE);
    if max==0 {return 0;}
    let thumb=LIST_AREA.h*VISIBLE as f32/count as f32;
    (((local_y-LIST_AREA.y-thumb/2.)/(LIST_AREA.h-thumb)).clamp(0.,1.)*max as f32).round() as usize
}
pub(super) struct Section {pub label:&'static str,pub y:f32}
fn geometry(all:&[Action],offset:usize,l:Lang)->(Vec<(Action,f32)>,Vec<Section>){
    let mut y=76.;
    let mut last="";
    let mut sections=Vec::new();
    let mut positions=Vec::new();
    for &a in all.iter().skip(offset).take(VISIBLE) {
        let category=label(a.id()).category;
        if category!=last {
            let category_id=format!("key.category.minecraft.{category}");
            sections.push(Section{label:label(&category_id).label.get(l),y:y+5.});
            y+=13.;
            last=category;
        }
        positions.push((a,y));y+=20.;
    }
    (positions,sections)
}
fn visible_rows(all:&[Action],offset:usize,b:Bindings,listen:Option<Action>,l:Lang)->Vec<model::Row>{
    let mut rows=Vec::new();
    let base=Bindings::default();
    for (a,y) in geometry(all,offset,l).0 {
        let entry=label(a.id());
        let current=button_name(b.get(a),l);
        let detail=if listen==Some(a) {
            l.text("Нажмите клавишу…","Press a key…").into()
        } else if b.conflict(a) {
            format!("[ {current} ]")
        } else {current};
        rows.push(model::binding_change(y,entry.label.ru,entry.label.en,a as usize,detail).id(visible_id(a)));
        rows.push(model::binding_reset_one(y,a as usize,b.get(a)!=base.get(a)).id(reset_id(a)));
    }
    rows.push(model::binding_reset_all(b!=base));
    rows.push(model::binding_done());
    rows
}
fn reset_binding(b:Bindings,action:Ui)->Option<Bindings> {
    let base=Bindings::default();
    match action {
        Ui::KeyReset => (b!=base).then_some(base),
        Ui::KeyResetOne(i)=>{
            let a=ctl::ACTIONS.get(i)?.0;
            if b.get(a)==base.get(a){return None;}
            let mut next=b;next.set(a,base.get(a));Some(next)
        }
        _=>None
    }
}
#[derive(Debug,PartialEq,Eq)]
enum CaptureChoice {Cancel,Wait,Assign(Button),Reserved}
fn capture_choice(escape:bool,delete:bool,physical:Option<Button>)->CaptureChoice {
    if escape {return CaptureChoice::Cancel;}
    if delete {return CaptureChoice::Assign(Button::None);}
    match physical {
        Some(Button::Key(KeyCode::Enter))=>CaptureChoice::Reserved,
        // The old ordinary Creative path uses hardcoded F. The separate
        // flight integration registers Sneak and removes that reservation.
        Some(Button::Key(KeyCode::F)) if Action::from_id("key.sneak").is_none()=>CaptureChoice::Reserved,
        Some(key)=>CaptureChoice::Assign(key),
        None=>CaptureChoice::Wait,
    }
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
    let all = ordered(l);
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
    let mut dragging=false;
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
            let over=layout.rect(LIST_AREA).contains(mouse_position().into());
            let step=scroll_step(over,wheel,is_key_pressed(KeyCode::PageDown),is_key_pressed(KeyCode::PageUp),capture);
            let pointer:Vec2=mouse_position().into();
            if is_mouse_button_pressed(MouseButton::Left)&&layout.rect(SCROLL_HIT).contains(pointer){
                dragging=true;input=Input::default();
            }
            if !is_mouse_button_down(MouseButton::Left){dragging=false;}
            let next=if dragging {
                seek_scrollbar((pointer.y-layout.origin.y)/layout.scale,all.len())
            } else {scroll_offset(offset,step,all.len())};
            if next!=offset {
                offset=next;
                // A held click over a former row must not select the new row.
                input=Input::default();
            }
        }
        let rows=visible_rows(&all,offset,b,listen,l);
        let (visual, event) = input.frame(&rows, &layout, !capture&&!dragging);
        let event=if dragging {None}else{event};
        let hint = if capture {
            l.text(
                "Клавиша или кнопка мыши. Esc: отмена. Delete: убрать.",
                "Press a key or mouse button. Esc cancels; Delete clears.",
            )
        } else {
            &note
        };
        theme::render(fonts, &layout, Page::Bindings, l, &rows, visual, hint);
        theme::binding_sections(fonts,&layout,&geometry(&all,offset,l).1,offset,all.len(),VISIBLE,LIST_AREA);
        if let Some(a) = listen {
            let choice=capture_choice(is_key_pressed(KeyCode::Escape),is_key_pressed(KeyCode::Delete),Button::next_press());
            if choice!=CaptureChoice::Wait {
                match choice {
                    CaptureChoice::Cancel=>note.clear(),
                    CaptureChoice::Reserved=>note=l.text("Клавиша пока занята действием Atomic.","This key is reserved by Atomic for now.").into(),
                    CaptureChoice::Assign(k)=>{
                        let mut next=b;next.set(a,k);
                        let (ok,msg)=commit(path,next,l);note=msg;
                        eprintln!("Atomic client controls: edit {} ({})",a.id(),if ok{"applied"}else{"refused"});
                    }
                    CaptureChoice::Wait=>unreachable!(),
                }
                listen=None; input=Input::default();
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
                Some(action @ (Ui::KeyReset|Ui::KeyResetOne(_))) => {
                    if let Some(next)=reset_binding(b,action){
                        note=commit(path,next,l).1;
                    }
                    input=Input::default();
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
        let all=ordered(Lang::En);
        let mut offset=0;
        let mut seen=std::collections::HashSet::new();
        loop{
            let rows=visible_rows(&all,offset,Bindings::default(),None,Lang::En);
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
        let all=ordered(Lang::Ru);
        let rows=visible_rows(&all,all.len()-VISIBLE,changed,None,Lang::Ru);
        assert!(rows.iter().find(|r|r.id=="bindings.reset").unwrap().enabled);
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

#[cfg(test)]
#[test]
fn binding_v2_required_labels_and_real_reset_geometry() {
    let all=ordered(Lang::Ru);
    let mut b=Bindings::default();
    b.set(Action::Jump,Button::Key(KeyCode::J));
    let rows=visible_rows(&all,0,b,None,Lang::Ru);
    let jump=rows.iter().find(|r|r.id=="bindings.key.jump").unwrap();
    assert_eq!(jump.visible_label(Lang::Ru),"Прыжок");
    assert_eq!(jump.detail,"J");
    let reset=rows.iter().find(|r|r.id=="bindings.reset.key.jump").expect("individual reset");
    assert!(reset.enabled);
    assert!(jump.place.x+jump.place.w<=reset.place.x);
    assert_eq!(reset.place.y,jump.place.y);
}
#[cfg(test)]
mod binding_v2_model {
    use super::*;
    #[test]
    fn exact_dictionary_and_category_sort_for_both_locales() {
        assert_eq!(label("key.forward").label.en,"Walk Forward");
        assert_eq!(label("key.attack").label.ru,"Атаковать/Разрушить");
        assert_eq!(label("key.inventory").label.ru,"Открыть/закрыть инвентарь");
        assert_eq!(label("key.hotbar.9").label.ru,"Слот 9");
        let en=ordered(Lang::En);let ru=ordered(Lang::Ru);
        assert_eq!(en[0],Action::Jump);
        assert_eq!(ru[0],Action::Left);
        assert_ne!(en,ru);
        for (lang,all) in [(Lang::En,en),(Lang::Ru,ru)] {
            assert_eq!(all.len(),ctl::ACTIONS.len());
            for window in all.windows(2) {
                let a=label(window[0].id());let b=label(window[1].id());
                assert!(CATEGORIES.iter().position(|c|*c==a.category)<=CATEGORIES.iter().position(|c|*c==b.category));
                if a.category==b.category{assert!(a.label.get(lang)<=b.label.get(lang));}
            }
            for &k in &all {
                assert!(!label(k.id()).label.get(lang).is_empty());
                assert_ne!(button_name(Bindings::default().get(k),lang),Bindings::default().get(k).code().unwrap());
            }
        }
        assert_eq!(button_name(Button::Mouse(MouseButton::Left),Lang::En),"Left Button");
        assert_eq!(button_name(Button::Mouse(MouseButton::Right),Lang::Ru),"ПКМ");
        assert_eq!(button_name(Button::Key(KeyCode::Space),Lang::Ru),"Пробел");
        assert_eq!(button_name(Button::Key(KeyCode::RightControl),Lang::Ru),"Ctrl справа");
        assert_eq!(button_name(Button::Key(KeyCode::A),Lang::Ru),"A");
        assert_eq!(button_name(Button::Key(KeyCode::Slash),Lang::En),"/");
        assert_eq!(button_name(Button::None,Lang::Ru),"Не назначена");
        assert_eq!(button_name(Button::None,Lang::En),"Not Bound");
    }
    #[test]
    fn geometry_and_real_hit_targets_fit_all_scales_and_scrolled_offsets() {
        for lang in [Lang::En,Lang::Ru] {
            let all=ordered(lang);
            for offset in 0..=all.len()-VISIBLE {
                let mut b=Bindings::default();
                for a in &all{b.set(*a,Button::None);}
                let rows=visible_rows(&all,offset,b,None,lang);
                let (_,sections)=geometry(&all,offset,lang);
                assert!(sections.len()<=4);
                assert_eq!(rows.len(),2*VISIBLE+2);
                for row in &rows {
                    assert!(row.enabled);
                }
                for pair in rows[..2*VISIBLE].chunks_exact(2) {
                    assert!(pair[0].place.x+pair[0].place.w<pair[1].place.x);
                    assert_eq!(pair[0].place.y,pair[1].place.y);
                    assert!(pair[0].place.y+pair[0].place.h<299.);
                }
                for (w,h) in [(640.,360.),(1000.,700.),(1280.,720.),(390.,844.)] {
                    for scale in model::MENU_SCALES {
                        let layout=Layout::new(w,h,scale);
                        for (i,row) in rows.iter().enumerate() {
                            let r=layout.rect(row.place);
                            assert!(r.x>=0.&&r.y>=0.&&r.x+r.w<=w&&r.y+r.h<=h);
                            assert_eq!(model::row_at(&rows,&layout,r.center()),Some(i));
                            assert_eq!(model::release_action(&rows,&layout,Some(i),r.center()),row.action);
                            assert_eq!(model::release_action(&rows,&layout,Some(i),layout.point(1.,1.)),None);
                        }
                        for (i,a) in rows.iter().enumerate(){for b in rows.iter().skip(i+1){
                            assert!(!a.place.overlaps(&b.place));
                        }}
                    }
                }
            }
        }
        assert_eq!(scroll_step(false,-1.,false,false,false),0);
        assert_eq!(scroll_step(true,-1.,false,false,false),WHEEL_STEP);
        assert_eq!(scroll_step(true,1.,false,false,false),-WHEEL_STEP);
        assert_eq!(scroll_step(true,-1.,true,false,true),0);
        assert_eq!(scroll_step(false,0.,true,false,false),VISIBLE as isize);
        assert_eq!(seek_scrollbar(-100.,18),0);
        assert_eq!(seek_scrollbar(10_000.,18),10);
        assert_eq!(seek_scrollbar(LIST_AREA.y+LIST_AREA.h/2.,18),5);
    }
    #[test]
    fn actual_single_and_all_reset_preserve_unrelated_binding_and_persist() {
        let tmp=tempfile::tempdir().unwrap();let p=tmp.path().join("bindings.json");
        let mut b=Bindings::default();
        b.set(Action::Jump,Button::Key(KeyCode::I));
        b.set(Action::Inventory,Button::Key(KeyCode::I));
        assert!(b.conflict(Action::Jump)&&b.conflict(Action::Inventory));
        assert!(ctl::write(&p,b).is_ok());
        let read=ctl::read(&p).unwrap();
        assert_eq!(read,b);
        let all=ordered(Lang::En);
        let rows=visible_rows(&all,0,read,None,Lang::En);
        let jump=rows.iter().find(|r|r.id==visible_id(Action::Jump)).unwrap();
        assert_eq!(jump.detail,"[ I ]");
        assert!(rows.iter().find(|r|r.id==reset_id(Action::Jump)).unwrap().enabled);
        let reset=reset_binding(read,Ui::KeyResetOne(Action::Jump as usize)).unwrap();
        assert_eq!(reset.get(Action::Jump),Bindings::default().get(Action::Jump));
        assert_eq!(reset.get(Action::Inventory),Button::Key(KeyCode::I));
        assert!(!reset.conflict(Action::Inventory));
        assert!(commit(&p,reset,Lang::En).0);
        assert_eq!(ctl::read(&p).unwrap(),reset);
        assert!(reset_binding(reset,Ui::KeyResetOne(Action::Jump as usize)).is_none());
        let reset_all=reset_binding(reset,Ui::KeyReset).unwrap();
        assert!(commit(&p,reset_all,Lang::En).0);
        assert!(load(&p));
        assert_eq!(ctl::active(),Bindings::default());
        assert_eq!(ctl::read(&p).unwrap(),Bindings::default());
        assert!(reset_binding(reset_all,Ui::KeyReset).is_none());
        let before=std::fs::read(&p).unwrap();
        assert_eq!(capture_choice(true,false,Some(Button::Key(KeyCode::K))),CaptureChoice::Cancel);
        assert_eq!(std::fs::read(&p).unwrap(),before);
        assert_eq!(capture_choice(false,true,Some(Button::Key(KeyCode::Delete))),CaptureChoice::Assign(Button::None));
        assert_eq!(capture_choice(false,false,Some(Button::Mouse(MouseButton::Middle))),CaptureChoice::Assign(Button::Mouse(MouseButton::Middle)));
        assert_eq!(capture_choice(false,false,None),CaptureChoice::Wait);
        assert_eq!(capture_choice(false,false,Some(Button::Key(KeyCode::Enter))),CaptureChoice::Reserved);
    }
}
