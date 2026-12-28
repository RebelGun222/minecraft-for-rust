mod bindings;
mod model;
mod pack_panel;
#[cfg(feature="candidate-pack-stack264")] mod pack_choices264;
#[cfg(feature="candidate-pack-stack264")] mod pack_picker264;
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
    fov_drag: Option<u16>,
    fov_key_edit:bool,
}
impl Input {
    fn show_fov_draft(&self,rows:&mut [Row],lang:Lang){
        if let Some(value)=self.fov_drag
        && let Some(row)=rows.iter_mut().find(|r|r.fov_value.is_some()){row.show_fov(value,lang);}
    }
    fn frame(
        &mut self,
        rows: &[Row],
        layout: &Layout,
        keys: bool,
    ) -> (theme::FrameState, Option<Action>) {
        let mouse = Vec2::from(mouse_position());
        let hover = model::row_at(rows, layout, mouse);
        let slider=rows.iter().position(|r|r.fov_value.is_some() && r.enabled);
        let was_armed=self.arm;
        if is_mouse_button_pressed(MouseButton::Left) {
            self.arm = hover;
            self.fov_drag=None;
            self.fov_key_edit=slider.is_some() && hover==slider;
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
        if let Some(i)=slider {
            let at=model::fov_at_x264(layout.rect(rows[i].place),layout.scale,mouse.x);
            if self.arm==Some(i) && is_mouse_button_down(MouseButton::Left){self.fov_drag=Some(at);}
            if release && (was_armed==Some(i)||self.fov_drag.is_some()||action==Some(Action::Fov)){
                action=Some(Action::SetFov(at));self.fov_drag=None;
            }else if !release && !is_mouse_button_down(MouseButton::Left){self.fov_drag=None;}
        }else{self.fov_drag=None;self.fov_key_edit=false;}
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
                self.fov_key_edit=slider.is_some()&&self.focus==slider;
                if action.is_none(){
                    action=self.focus.and_then(|i|rows.get(i)).and_then(|r|r.action)
                        .filter(|a|matches!(a,Action::Name|Action::Seed|Action::WorldSearch));
                }
            } else if let Some((_, dx, dy)) = moved {
                if keys && slider.is_some() && self.focus==slider && self.fov_key_edit && dy==0. {
                    let value=rows[slider.unwrap()].fov_value.unwrap();
                    action=Some(Action::SetFov((i32::from(value)+(if dx<0.{-1}else{1})).clamp(30,110)as u16));
                }else{self.focus = model::directional(rows, self.focus, dx, dy);self.fov_key_edit=false;}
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
                if slider.is_some() && action==Some(Action::Fov) {
                    self.focus=slider;self.fov_key_edit=!self.fov_key_edit;action=None;
                }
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

fn rescan(paths:&GamePaths,named:&mut Vec<NamedWorld>,list:&mut usize,selected:&mut Option<PathBuf>,note:&mut String,l:Lang)->bool{
    match store::playable_worlds(&paths.root.join("worlds")){
        Ok(worlds)=>*named=worlds,
        Err(_)=>{*note=l.text("Не удалось прочитать список миров","Could not read saved worlds").into();return false;}
    }
    if selected.as_ref().is_some_and(|p|!named.iter().any(|w|&w.path==p)){*selected=None;}
    *list=(*list).min(named.len().saturating_sub(model::NAMED_PAGE));
    if let Some(i)=selected.as_ref().and_then(|p|named.iter().position(|w|&w.path==p)){
        if i<*list{*list=i;}else if i>=*list+model::NAMED_PAGE{*list=i+1-model::NAMED_PAGE;}
    }
    true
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
enum Field{ Name,Seed,Search }
impl Field{
    fn action(self)->Action{
        match self{Self::Name=>Action::Name,Self::Seed=>Action::Seed,Self::Search=>Action::WorldSearch}
    }
}
struct TextEdit{ field:Field, replace:bool }
impl TextEdit{
    // Macroquad pops text newest-first. A Ctrl+A control character is an
    // actual event in that stream (WM_CHAR on Windows and the narrowly
    // normalized X11 callback). Process chronologically, without dropping
    // a neighboring genuine character or mistaking a literal a for Ctrl+A.
    fn apply(&mut self,target:&mut String,popped:Vec<char>,fallback_select_all:bool,backspace:bool)->bool{
        let mut selected=false;
        if fallback_select_all&&!popped.contains(&'\u{1}'){
            self.replace=true;selected=true;
        }
        for c in popped.into_iter().rev(){
            if c=='\u{1}'{self.replace=true;selected=true;continue;}
            if c.is_control(){continue;}
            if self.replace{target.clear();self.replace=false;}
            if self.field==Field::Name{store::append_name_batch(target,std::iter::once(c));}
            else if target.chars().count()<128{target.push(c);}
        }
        if backspace{
            if self.replace{target.clear();self.replace=false;}else{target.pop();}
        }
        selected
    }
}
#[cfg(test)]
#[test]
fn real_text_editor_select_all_preserves_value_and_adjacent_input(){
    for field in [Field::Name,Field::Seed,Field::Search]{
        let mut e=TextEdit{field,replace:false};
        let mut value=String::from("old");
        // Exact native select-all token, even if Ctrl is already released.
        assert!(e.apply(&mut value,vec!['\u{1}'],false,false));
        assert_eq!(value,"old");assert!(e.replace);
        assert!(e.apply(&mut value,vec!['\u{1}'],true,false));
        assert_eq!(value,"old");assert!(e.replace);
        assert!(!e.apply(&mut value,vec!['a','b'],false,false));
        assert_eq!(value,"ba");assert!(!e.replace);
        // Existing user text just before a shortcut and fresh text after it
        // share one input batch. Only the exact U+0001 is consumed.
        assert!(e.apply(&mut value,vec!['a','z','\u{1}','q'],true,false));
        assert_eq!(value,"za");assert!(!e.replace);
        assert!(e.apply(&mut value,vec![],true,false));
        assert_eq!(value,"za");assert!(e.replace);
        assert!(!e.apply(&mut value,vec![],false,true));
        assert_eq!(value,"");assert!(!e.replace);
        assert!(!e.apply(&mut value,vec!['a','\u{2}'],false,false));
        assert_eq!(value,"a");
    }
}
fn reset_creation(l:Lang,name:&mut String,seed:&mut String,survival:&mut bool,tab:&mut CreateTab){
    *name=l.text("Новый мир","New World").into();seed.clear();*survival=true;*tab=CreateTab::Game;
}
fn matching_worlds(named:&[NamedWorld],query:&str,l:Lang)->Vec<usize>{
    named.iter().enumerate().filter_map(|(i,w)|{
        let folder=if w.managed{w.path.parent().and_then(|p|p.file_name())}else{w.path.file_name()}
            .and_then(|s|s.to_str()).unwrap_or("");
        let display=if w.managed{w.name.as_str()}else if w.survival{l.text("Прежний мир выживания","Legacy Survival")}else{l.text("Прежний творческий мир","Legacy Creative")};
        model::world_matches(display,folder,query).then_some(i)
    }).collect()
}
fn select_page_or_first_create(nav:&mut Nav,count:usize){
    if nav.page()==Page::Solo && count==0{nav.back();}
    nav.open(model::singleplayer_target(count));
}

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
    let mut query=String::new();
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
        let escape=is_key_pressed(KeyCode::Escape);
        let ctrl=is_key_down(KeyCode::LeftControl)||is_key_down(KeyCode::RightControl);
        let shift=is_key_down(KeyCode::LeftShift)||is_key_down(KeyCode::RightShift);
        let shortcut=if page==Page::Create&&ctrl{
            if is_key_pressed(KeyCode::Tab){Some(create_tab.step(shift))}
            else{[KeyCode::Key1,KeyCode::Key2,KeyCode::Key3].into_iter().position(is_key_pressed).and_then(CreateTab::numbered)}
        }else{None};
        let leaving_tab=editing_now&&!ctrl&&is_key_pressed(KeyCode::Tab);
        let old_field=editing.as_ref().map(|e|e.field);
        let chars:Vec<_>=std::iter::from_fn(get_char_pressed).collect();
        let before_query=query.clone();
        let mut selection_action=None;
        if shortcut.is_none() && !escape && let Some(e)=editing.as_mut(){
            let target=match e.field{Field::Seed=>&mut seed_text,Field::Search=>&mut query,Field::Name=>&mut name};
            if e.apply(target,chars,ctrl&&is_key_pressed(KeyCode::A),is_key_pressed(KeyCode::Backspace)){
                selection_action=Some(e.field);
            }
            if is_key_pressed(KeyCode::Enter)||is_key_pressed(KeyCode::Tab){editing=None;}
        }
        let layout=Layout::new(screen_width(),screen_height(),prefs.scale);
        let matching=matching_worlds(&named,&query,l);
        if page==Page::Solo{
            if query!=before_query{list=0;selected=None;recreate=None;}
            if layout.rect(model::SOLO_LIST).contains(mouse_position().into()){
                let wheel=mouse_wheel().1;
                if wheel!=0.{
                    let next=model::list_scroll(list,matching.len(),if wheel>0.{-1}else{1});
                    if next!=list{list=next;input=Input::default();}
                }
            }
            list=model::list_scroll(list,matching.len(),0);
            if selected.as_ref().and_then(|p|named.iter().position(|w|&w.path==p))
                .is_some_and(|i|!matching.iter().skip(list).take(model::NAMED_PAGE).any(|n|*n==i)){
                selected=None;recreate=None;
            }
        }
        let selected_index=selected.as_ref().and_then(|p|named.iter().position(|w|&w.path==p));
        let caret=|field:Field,text:&str|if editing.as_ref().is_some_and(|e|e.field==field){format!("{text}▏")}else{text.to_owned()};
        let mut rows=match page{
            Page::Title=>model::title(&prefs),
            Page::Solo=>{
                let labels=named.iter().map(|w|model::WorldRow{
                    name:if w.managed{w.name.clone()}else if w.survival{l.text("Прежний мир выживания","Legacy Survival").into()}else{l.text("Прежний творческий мир","Legacy Creative").into()},
                    detail:l.text(if w.survival{"Выживание"}else{"Творческий"},if w.survival{"Survival"}else{"Creative"}).into(),
                    managed:w.managed,
                }).collect::<Vec<_>>();
                model::solo_filtered(&prefs,&labels,&matching,list,selected_index,recreate.is_some(),&caret(Field::Search,&query))
            }
            Page::Create=>model::create_seeded(&prefs,&caret(Field::Name,&name),survival,store::valid_name(&name),&caret(Field::Seed,&seed_text),create_tab),
            Page::EditWorld=>model::edit_world(&prefs,&caret(Field::Name,&name),store::valid_name(&name)),
            Page::DeleteConfirm=>model::delete_confirm(&prefs,selected_snapshot.as_ref().map_or("",|w|w.name.as_str())),
            _=>model::options_page(page,&prefs),
        };
        // Actual selected text paints as selected, not just an internal
        // replace flag; the semantic control receipt reports the same state.
        if let Some(e)=editing.as_ref()&&let Some(row)=rows.iter_mut().find(|r|r.action==Some(e.field.action())){
            row.selected=e.replace&&row.detail.strip_suffix('▏').is_some_and(|t|!t.is_empty());
        }
        let selection_receipt=selection_action.and_then(|field|rows.iter().find(|r|r.action==Some(field.action())))
            .map(|r|serde_json::json!({"screen":model::screen_id(page),"id":r.id,"language":l.text("ru","en"),
                "selected":r.selected,"detail":r.detail}));
        let hint=if !note.is_empty(){note.as_str()}else if editing.is_some(){
            l.text("Enter — готово, Esc — назад","Enter — accept, Esc — back")
        }else{""};
        // Do not let an unarmed Enter confirm destructive intent. The actual
        // visible Cancel button gets default keyboard focus in this dialog.
        if page==Page::DeleteConfirm && input.focus.is_none(){
            input.focus=rows.iter().position(|r|r.action==Some(Action::Back));
        }
        let (mut visual,mut action)=input.frame(&rows,&layout,!editing_now);
        input.show_fov_draft(&mut rows,l);
        if leaving_tab{
            let current=old_field.and_then(|field|rows.iter().position(|r|r.action==Some(field.action())));
            input.focus=model::tab(&rows,current,is_key_down(KeyCode::LeftShift)||is_key_down(KeyCode::RightShift));
            visual.focus=input.focus;
            action=input.focus.and_then(|i|rows.get(i)).and_then(|r|r.action).filter(|a|matches!(a,Action::Name|Action::Seed|Action::WorldSearch));
        }
        theme::render(&fonts,&layout,page,l,&rows,visual,hint);
        if page==Page::Solo{theme::solo_list_status(&fonts,&layout,l,list,matching.len());}
        if page==Page::DeleteConfirm{theme::delete_text(&fonts,&layout,l,selected_snapshot.as_ref().map_or("",|w|w.name.as_str()));}
        if page==Page::Packs{theme::pack_lines(&fonts,&layout,&packs.lines(l));}
        if let Some(tab)=shortcut{action=Some(Action::Tab(tab));}
        if escape{action=model::escape_action(page);}
        // Publish geometry only after the ordinary rendered frame is presented.
        next_frame().await;
        theme::publish_probe();
        if std::env::var("ATOMIC_GUI_PROBE").as_deref()==Ok("1")&&let Some(receipt)=selection_receipt{
            eprintln!("Atomic text selection presented: {receipt}");
        }
        let view=ClientView{fov_degrees:prefs.fov,russian:l==Lang::Ru,menu_scale:prefs.scale,view_bobbing:prefs.view_bobbing,refresh_after_pause:Some(refresh_after_pause),pause_menu:Some(pause_menu)};
        let mut play=None;
        match action{
            Some(Action::Exit)=>return,
            Some(Action::Back)=>{
                if nav.back(){note.clear();input=Input::default();editing=None;selected_snapshot=None;
                    if nav.page()==Page::Solo{
                        if rescan(&paths,&mut named,&mut list,&mut selected,&mut note,l)&&named.is_empty(){
                            select_page_or_first_create(&mut nav,0);reset_creation(l,&mut name,&mut seed_text,&mut survival,&mut create_tab);query.clear();
                        }
                        recreate=selected.as_ref().and_then(|p|named.iter().find(|w|&w.path==p)).and_then(|w|recreate_for(&paths,w,l));
                    }
                }
            }
            #[cfg(feature="candidate-pack-stack264")]
            Some(Action::Open(Page::Packs))=>{pack_picker264::screen(&fonts,prefs,&mut packs,false).await;input=Input::default();theme::reset_probe();}
            Some(Action::Open(Page::Bindings))=>{bindings::open(&fonts,prefs,&key_path).await;input=Input::default();}
            Some(Action::Open(p))=>{
                note.clear();input=Input::default();editing=None;
                if p==Page::Solo{
                    list=0;query.clear();selected=None;recreate=None;
                    if rescan(&paths,&mut named,&mut list,&mut selected,&mut note,l){
                        select_page_or_first_create(&mut nav,named.len());
                        if nav.page()==Page::Create{reset_creation(l,&mut name,&mut seed_text,&mut survival,&mut create_tab);}
                    }
                }else{
                    nav.open(p);
                    if p==Page::Packs{packs.refresh();}
                    if p==Page::Create{reset_creation(l,&mut name,&mut seed_text,&mut survival,&mut create_tab);}
                }
            }
            Some(Action::Named(i))=>{
                if let Some(w)=named.get(i){
                    selected=Some(w.path.clone());note.clear();editing=None;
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
                        if rescan(&paths,&mut named,&mut list,&mut selected,&mut note,l)&&named.is_empty(){
                            select_page_or_first_create(&mut nav,0);reset_creation(l,&mut name,&mut seed_text,&mut survival,&mut create_tab);query.clear();
                        }
                        recreate=selected.as_ref().and_then(|p|named.iter().find(|w|&w.path==p)).and_then(|w|recreate_for(&paths,w,l));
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
                            if rescan(&paths,&mut named,&mut list,&mut selected,&mut note,l)&&named.is_empty(){
                                select_page_or_first_create(&mut nav,0);reset_creation(l,&mut name,&mut seed_text,&mut survival,&mut create_tab);query.clear();
                            }
                            recreate=selected.as_ref().and_then(|p|named.iter().find(|w|&w.path==p)).and_then(|w|recreate_for(&paths,w,l));
                        }
                        Err(_)=>note=l.text("Мир не изменён. Повторите попытку после закрытия мира.","World unchanged. Close any open copy and try again.").into(),
                    }
                }
            }
            Some(Action::SetLang(_)|Action::Fov|Action::SetFov(_)|Action::Scale|Action::ToggleViewBobbing)=>{
                let mut candidate=prefs;
                match action.expect("already present"){Action::SetLang(lang)=>candidate.lang=lang,Action::Fov=>candidate.advance_fov(),Action::SetFov(value)=>candidate.fov=value,Action::Scale=>candidate.advance_scale(),Action::ToggleViewBobbing=>candidate.toggle_view_bobbing(),_=>unreachable!()}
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
            Some(Action::Name|Action::Seed|Action::WorldSearch)=>{
                let field=match action{Some(Action::Seed)=>Field::Seed,Some(Action::WorldSearch)=>Field::Search,_=>Field::Name};
                if !editing.as_ref().is_some_and(|e|e.field==field){
                    editing=Some(TextEdit{field,replace:true});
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


#[cfg(test)]
#[test]
fn first_and_last_world_selector_routes_have_the_real_parent(){
    let mut nav=Nav::new(Page::Title);
    select_page_or_first_create(&mut nav,0);
    assert_eq!(nav.page(),Page::Create);
    assert!(nav.back());assert_eq!(nav.page(),Page::Title);
    select_page_or_first_create(&mut nav,1);
    assert_eq!(nav.page(),Page::Solo);
    nav.open(Page::Create);assert!(nav.back());assert_eq!(nav.page(),Page::Solo);
    // Last confirmed retirement returns to the selector, which now bypasses
    // its empty list. Cancel returns to Title, not a dead empty screen.
    select_page_or_first_create(&mut nav,0);
    assert_eq!(nav.page(),Page::Create);assert!(nav.back());assert_eq!(nav.page(),Page::Title);
    assert!(!nav.back());
}
