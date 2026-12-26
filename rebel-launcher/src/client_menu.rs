mod bindings;
mod model;
mod pack_panel;
mod store;
mod theme;
#[path="pause264.rs"] mod pause264;

use super::Fonts;
use atomic_client::{
    ClientView, ReturnChoice, app, render_assets::ArtInput, rules::RuleSet, survival_app,
};
use macroquad::prelude::*;
use model::{Action, CreateTab, Lang, Layout, Nav, Options, Page, Row};
use std::path::PathBuf;
use pack_panel::PackPanel;
use rebel_launcher::standalone::{GamePaths, Mode};
use std::sync::Arc;
use store::{NamedWorld,RecreateOptions};

pub(super) fn config() -> Conf {
    Conf {
        window_title: "Atomic Client".into(),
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
                self.focus = hover;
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
                if action.is_none(){
                    action=self.focus.and_then(|i|rows.get(i)).and_then(|r|r.action)
                        .filter(|a|matches!(a,Action::Name|Action::Seed));
                }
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

fn pause_menu(view: ClientView)->std::pin::Pin<Box<dyn std::future::Future<Output=ReturnChoice>>>{
    Box::pin(pause264::run(view))
}

// Apply valid persisted values to the current game view, only after leaving
// the pause callback. Missing/corrupt settings keep the working view unchanged.
fn refresh_from_path(mut view:ClientView,path:&std::path::Path)->ClientView{
    if path.is_file() && let Ok(prefs)=store::read_options(path) {
        view.fov_degrees=prefs.fov;
        view.russian=prefs.lang==Lang::Ru;
        view.menu_scale=prefs.scale;
        view.view_bobbing=prefs.view_bobbing;
    }
    view
}
fn refresh_after_pause(view:ClientView)->ClientView {
    GamePaths::discover().ok().map_or(view,|paths|refresh_from_path(view,&paths.root.join("client-options.json")))
}
#[cfg(test)]
#[test]
fn live_pause_prefs_are_validated_and_missing_or_bad_files_keep_current_view(){
    let dir=tempfile::tempdir().unwrap();
    let path=dir.path().join("client-options.json");
    let initial=ClientView{fov_degrees:90,russian:false,menu_scale:100,..Default::default()};
    assert_eq!(refresh_from_path(initial,&path).fov_degrees,90);
    store::write_options(&path,Options{fov:100,lang:Lang::Ru,scale:115,view_bobbing:false}).unwrap();
    let current=refresh_from_path(initial,&path);
    assert_eq!((current.fov_degrees,current.russian,current.menu_scale,current.view_bobbing),(100,true,115,false));
    std::fs::write(&path,b"{bad").unwrap();
    let unchanged=refresh_from_path(current,&path);
    assert_eq!((unchanged.fov_degrees,unchanged.russian,unchanged.menu_scale,unchanged.view_bobbing),(100,true,115,false));
}

fn rescan(paths:&GamePaths,named:&mut Vec<NamedWorld>,list:&mut usize,selected:&mut Option<PathBuf>,note:&mut String,l:Lang){
    match store::playable_worlds(&paths.root.join("worlds")){
        Ok(worlds)=>*named=worlds,
        Err(_)=>{named.clear();*note=l.text("Не удалось прочитать список миров","Could not read saved worlds").into();}
    }
    if selected.as_ref().is_some_and(|p|!named.iter().any(|w|&w.path==p)){*selected=None;}
    let max=named.len().saturating_sub(1)/model::NAMED_PAGE;
    *list=(*list).min(max);
    if let Some(i)=selected.as_ref().and_then(|p|named.iter().position(|w|&w.path==p)){
        *list=i/model::NAMED_PAGE;
    }
}
fn recreate_for(paths:&GamePaths,w:&NamedWorld,l:Lang)->Option<RecreateOptions>{
    if !w.managed{return None}
    store::check_recreate_target(&paths.root.join("worlds"),w).ok()?;
    let mut p=paths.clone();p.world=w.path.clone();
    // The existing lock excludes another live copy of this exact world.
    let lock=p.lock_world().ok()?;
    let value=store::recreate_options(&paths.root.join("worlds"),w,l).ok();
    drop(lock);value
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Field{ Name,Seed }
struct TextEdit{ field:Field, original:String, replace:bool }

pub(super) async fn run() {
    let paths=match GamePaths::discover().and_then(|p|{p.prepare()?;Ok(p)}){
        Ok(p)=>p,
        Err(e)=>{app::error_screen(&e.to_string()).await;return}
    };
    let fonts=Fonts::load();
    let mut packs=PackPanel::load(paths.resource_packs());
    let key_path=paths.root.join("client-bindings.json");
    bindings::load(&key_path);
    let prefs_path=paths.root.join("client-options.json");
    let (mut prefs,mut note)=match store::read_options(&prefs_path){
        Ok(p)=>(p,String::new()),
        Err(_)=>(Options::default(),"Не удалось прочитать настройки. Файл не изменён.".into())
    };
    eprintln!("Atomic client menu: ready");
    eprintln!("Atomic client menu prefs: {:?} {} {}",prefs.lang,prefs.fov,prefs.scale);
    eprintln!("Atomic client menu screen: Title");
    let mut nav=Nav::new(Page::Title);
    let mut input=Input::default();
    let mut named=Vec::<NamedWorld>::new();
    let mut list=0;
    let mut selected:Option<PathBuf>=None;
    let mut selected_snapshot:Option<NamedWorld>=None;
    let mut recreate:Option<RecreateOptions>=None;
    let mut name=String::new();
    let mut seed_text=String::new();
    let mut editing:Option<TextEdit>=None;
    let mut survival=true;
    let mut create_tab=CreateTab::Game;
    set_cursor_grab(false);
    show_mouse(true);
    loop{
        let page=nav.page();
        let l=prefs.lang;
        let editing_now=editing.is_some();
        let consumed_escape=editing_now&&is_key_pressed(KeyCode::Escape);
        let leaving_tab=editing_now&&is_key_pressed(KeyCode::Tab);
        let old_field=editing.as_ref().map(|e|e.field);
        let chars:Vec<_>=std::iter::from_fn(get_char_pressed).collect();
        if consumed_escape{
            let e=editing.take().unwrap();
            if e.field==Field::Seed{seed_text=e.original;}else{name=e.original;}
        }else if let Some(e)=editing.as_mut(){
            let target=if e.field==Field::Seed{&mut seed_text}else{&mut name};
            if (is_key_down(KeyCode::LeftControl)||is_key_down(KeyCode::RightControl))&&is_key_pressed(KeyCode::A){
                e.replace=true;
            }
            if chars.iter().any(|c|!c.is_control()){
                if e.replace{target.clear();e.replace=false;}
                if e.field==Field::Seed{
                    for c in chars.into_iter().rev(){if target.chars().count()<128&&!c.is_control(){target.push(c)}}
                }else{store::append_name_batch(target,chars.into_iter());}
            }
            if is_key_pressed(KeyCode::Backspace){
                if e.replace{target.clear();e.replace=false;}else{target.pop();}
            }
            if is_key_pressed(KeyCode::Enter)||is_key_pressed(KeyCode::Tab){editing=None;}
        }
        let selected_index=selected.as_ref().and_then(|p|named.iter().position(|w|&w.path==p));
        let layout=Layout::new(screen_width(),screen_height(),prefs.scale);
        let caret=|field:Field,text:&str|if editing.as_ref().is_some_and(|e|e.field==field){format!("{text}▏")}else{text.to_owned()};
        let rows=match page{
            Page::Title=>model::title(&prefs),
            Page::Solo=>{
                let labels=named.iter().map(|w|model::WorldRow{
                    name:if w.managed{w.name.clone()}else if w.survival{l.text("Прежний мир выживания","Legacy Survival").into()}else{l.text("Прежний творческий мир","Legacy Creative").into()},
                    detail:l.text(if w.survival{"Выживание"}else{"Творческий"},if w.survival{"Survival"}else{"Creative"}).into(),
                    managed:w.managed,
                }).collect::<Vec<_>>();
                model::solo(&prefs,&labels,list,selected_index,recreate.is_some())
            }
            Page::Create=>model::create_seeded(&prefs,&caret(Field::Name,&name),survival,store::valid_name(&name),&caret(Field::Seed,&seed_text),create_tab),
            Page::EditWorld=>model::edit_world(&prefs,&caret(Field::Name,&name),store::valid_name(&name)),
            Page::DeleteConfirm=>model::delete_confirm(&prefs,selected_snapshot.as_ref().map_or("",|w|w.name.as_str())),
            _=>model::options_page(page,&prefs),
        };
        let hint=if !note.is_empty(){note.as_str()}else if editing.is_some(){
            l.text("Enter — готово, Esc — отменить ввод","Enter — accept, Esc — cancel input")
        }else{""};
        let (mut visual,mut action)=input.frame(&rows,&layout,!editing_now);
        if leaving_tab{
            let current=rows.iter().position(|r|r.action==Some(if old_field==Some(Field::Seed){Action::Seed}else{Action::Name}));
            input.focus=model::tab(&rows,current,is_key_down(KeyCode::LeftShift)||is_key_down(KeyCode::RightShift));
            visual.focus=input.focus;
            action=input.focus.and_then(|i|rows.get(i)).and_then(|r|r.action).filter(|a|matches!(a,Action::Name|Action::Seed));
        }
        theme::render(&fonts,&layout,page,l,&rows,visual,hint);
        if page==Page::Packs{theme::pack_lines(&fonts,&layout,&packs.lines(l));}
        if !consumed_escape&&is_key_pressed(KeyCode::Escape)&&!editing_now{
            action=Some(if page==Page::Title{Action::Exit}else{Action::Back});
        }
        // Publish geometry only after the ordinary rendered frame is presented.
        next_frame().await;
        theme::publish_probe();
        let view=ClientView{fov_degrees:prefs.fov,russian:l==Lang::Ru,menu_scale:prefs.scale,view_bobbing:prefs.view_bobbing,refresh_after_pause:Some(refresh_after_pause),pause_menu:Some(pause_menu)};
        let mut play=None;
        match action{
            Some(Action::Exit)=>return,
            Some(Action::Back)=>{
                if nav.back(){note.clear();input=Input::default();editing=None;selected_snapshot=None;
                    if nav.page()==Page::Solo{rescan(&paths,&mut named,&mut list,&mut selected,&mut note,l);recreate=selected.as_ref().and_then(|p|named.iter().find(|w|&w.path==p)).and_then(|w|recreate_for(&paths,w,l));}
                }
            }
            Some(Action::Open(Page::Bindings))=>{bindings::open(&fonts,prefs,&key_path).await;input=Input::default();}
            Some(Action::Open(p))=>{
                nav.open(p);note.clear();input=Input::default();editing=None;
                if p==Page::Packs{packs.refresh();}
                if p==Page::Solo{rescan(&paths,&mut named,&mut list,&mut selected,&mut note,l);recreate=selected.as_ref().and_then(|p|named.iter().find(|w|&w.path==p)).and_then(|w|recreate_for(&paths,w,l));}
                if p==Page::Create{
                    seed_text.clear();name=l.text("Новый мир","New World").into();survival=true;create_tab=CreateTab::Game;
                }
            }
            Some(Action::Named(i))=>{
                if let Some(w)=named.get(i){
                    selected=Some(w.path.clone());note.clear();
                    recreate=recreate_for(&paths,w,l);
                }
            }
            Some(Action::PlaySelected)=>{
                if let Some(w)=selected_index.and_then(|i|named.get(i)){
                    // Never implicitly generate a starter when a selected save
                    // was externally removed while the list remained open.
                    let current=store::playable_worlds(&paths.root.join("worlds")).ok().and_then(|worlds|worlds.into_iter().find(|v|v.path==w.path&&v.name==w.name&&v.survival==w.survival));
                    if let Some(w)=current{
                        let mut p=paths.clone();p.world=w.path;
                        play=Some((p,if w.survival{Mode::Survival}else{Mode::Creative}));
                    }else{
                        note=l.text("Выбранный мир недоступен","The selected world is no longer available").into();
                        rescan(&paths,&mut named,&mut list,&mut selected,&mut note,l);recreate=selected.as_ref().and_then(|p|named.iter().find(|w|&w.path==p)).and_then(|w|recreate_for(&paths,w,l));
                    }
                }
            }
            Some(Action::RecreateSelected)=>{
                if let Some(w)=selected_index.and_then(|i|named.get(i)){
                    // Re-read and validate the exact selected save at click,
                    // not a stale cached descriptor. The user still confirms
                    // creation through the ordinary Create button.
                    recreate=recreate_for(&paths,w,l);
                    if let Some(copy)=&recreate{
                        name=copy.name.clone();seed_text=copy.seed.to_string();survival=copy.survival;
                        create_tab=CreateTab::Game;nav.open(Page::Create);
                        editing=None;input=Input::default();note.clear();
                    }else{note=l.text("Этот мир нельзя пересоздать","This world cannot be re-created").into();}
                }
            }
            Some(Action::EditSelected|Action::DeleteSelected)=>{
                if let Some(w)=selected_index.and_then(|i|named.get(i)).filter(|w|w.managed){
                    selected_snapshot=Some(w.clone());
                    if action==Some(Action::EditSelected){name=w.name.clone();nav.open(Page::EditWorld);}
                    else{nav.open(Page::DeleteConfirm);}
                    note.clear();input=Input::default();editing=None;
                }
            }
            Some(Action::CommitEdit|Action::ConfirmDelete)=>{
                if let Some(w)=selected_snapshot.as_ref(){
                    let mut p=paths.clone();p.world=w.path.clone();
                    let result=p.lock_world().and_then(|_lock|{
                        if action==Some(Action::CommitEdit){store::rename_world(&paths.root.join("worlds"),w,&name)}else{store::retire_world(&paths.root.join("worlds"),w)}
                    });
                    match result{
                        Ok(())=>{
                            if action==Some(Action::ConfirmDelete){selected=None;}
                            selected_snapshot=None;editing=None;nav.back();input=Input::default();note.clear();
                            rescan(&paths,&mut named,&mut list,&mut selected,&mut note,l);recreate=selected.as_ref().and_then(|p|named.iter().find(|w|&w.path==p)).and_then(|w|recreate_for(&paths,w,l));
                        }
                        Err(_)=>note=l.text("Мир не изменён. Повторите попытку после закрытия мира.","World unchanged. Close any open copy and try again.").into(),
                    }
                }
            }
            Some(Action::ListPage(delta))=>{
                list=list.saturating_add_signed(isize::from(delta)).min(named.len().saturating_sub(1)/model::NAMED_PAGE);
                // Hidden rows are never treated as the visible selection.
                if selected_index.is_some_and(|i|i/model::NAMED_PAGE!=list){selected=None;recreate=None;}
                input=Input::default();
            }
            Some(Action::SetLang(_)|Action::Fov|Action::Scale|Action::ToggleViewBobbing)=>{
                let mut candidate=prefs;
                match action.expect("already present"){Action::SetLang(lang)=>candidate.lang=lang,Action::Fov=>candidate.advance_fov(),Action::Scale=>candidate.advance_scale(),Action::ToggleViewBobbing=>candidate.toggle_view_bobbing(),_=>unreachable!()}
                if candidate!=prefs{
                    match store::write_options(&prefs_path,candidate){
                        Ok(())=>{prefs=candidate;note.clear();eprintln!("Atomic client menu prefs: {:?} {} {}",prefs.lang,prefs.fov,prefs.scale);}
                        Err(_)=>note=l.text("Настройки не сохранены. Исходный файл не изменён.","Settings not saved. Previous file was not replaced.").into(),
                    }
                }
            }
            Some(Action::OpenPackFolder)=>{
                note=match packs.reveal(){
                    Ok(())=>l.text("Папка наборов открывается","Opening the resource pack folder").into(),
                    Err(_)=>l.text("Не удалось открыть папку. Путь указан выше.","Could not open folder. See the path above.").into(),
                };
            }
            Some(Action::Name|Action::Seed)=>{
                let field=if action==Some(Action::Seed){Field::Seed}else{Field::Name};
                if !editing.as_ref().is_some_and(|e|e.field==field){
                    let original=if field==Field::Seed{seed_text.clone()}else{name.clone()};
                    editing=Some(TextEdit{field,original,replace:true});
                }
                input.focus=rows.iter().position(|r|r.action==action);
                input.arm=None;
            }
            Some(Action::CycleMode)=>{survival=!survival;editing=None;}
            Some(Action::Tab(tab))=>{create_tab=tab;editing=None;input=Input::default();}
            Some(Action::Create)=>{
                editing=None;
                match store::create_world_with_seed(&paths.root.join("worlds"),&name,survival,store::seed_value(&seed_text)){
                    Ok(w)=>{
                        selected=Some(w.path.clone());
                        let mut p=paths.clone();p.world=w.path;
                        play=Some((p,if w.survival{Mode::Survival}else{Mode::Creative}));
                    }
                    Err(_)=>note=l.text("Не удалось создать мир. Другие миры не изменены.","Could not create world. Existing worlds were not changed.").into(),
                }
            }
            // Obsolete developer-only callbacks have no normal menu rows.
            _=>{}
        }
        if let Some((p,mode))=play{
            eprintln!("Atomic client camera FOV: {}",view.fov_degrees);
            packs.refresh();
            selected=Some(p.world.clone());recreate=None;
            let art=packs.art(p.resources.clone());
            enter_at(p,mode,true,None,view,art,Some(&fonts.ui)).await;
            set_cursor_grab(false);show_mouse(true);
            eprintln!("Atomic client menu: returned");
            nav=Nav::new(Page::Title);note.clear();editing=None;input=Input::default();
            if let Ok(saved)=store::read_options(&prefs_path){prefs=saved;}
            theme::reset_probe();
        }
        if nav.page()!=page{eprintln!("Atomic client menu screen: {:?}",nav.page());}
    }
}
