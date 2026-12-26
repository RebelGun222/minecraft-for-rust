//! Ordinary game-owned pause screen. This module is a sibling of the menu
//! implementation, compiled as its nested module to reuse the real theme,
//! keyboard hit testing and options writer without parallel settings state.
use super::*;
use serde_json::json;

fn row(place:Rect,ru:&'static str,en:&'static str,action:Option<Action>)->Row {
    Row{place,label:model::Label::new(ru,en),action,detail:String::new(),icon:None,enabled:action.is_some(),id:String::new(),selected:false,custom_label:None}
}
const PAUSE_IDS:[&str;7]=["pause.resume","pause.advancements","pause.statistics","pause.settings","pause.world_options","pause.save_quit","pause.friends"];
fn pause_rows()->Vec<Row>{
    // The primary actions span the central column; real but unavailable
    // vanilla categories are visually disabled and never accept an action.
    vec![
        row(Rect::new(60.,80.,360.,34.),"Вернуться в игру","Back to Game",Some(Action::Stay)),
        row(Rect::new(60.,122.,176.,34.),"Достижения","Advancements",None),
        row(Rect::new(244.,122.,176.,34.),"Статистика","Statistics",None),
        row(Rect::new(60.,164.,176.,34.),"Настройки…","Options…",Some(Action::Open(Page::Settings))),
        row(Rect::new(244.,164.,176.,34.),"Настройки мира…","World Options…",None),
        row(Rect::new(60.,206.,360.,34.),"Сохранить и выйти в главное меню","Save and Quit to Title",Some(Action::Save)),
        row(Rect::new(60.,248.,360.,34.),"Друзья","Friends",None),
    ]
}
fn settings_rows(page:Page,prefs:&Options)->Vec<Row>{
    let mut r=model::options_page(page,prefs);
    // Only the real in-game options are interactive here. Other categories
    // already exist in the title options and truthfully remain unavailable.
    r.retain(|r|r.action!=Some(Action::Open(Page::LocalRules)));
    for row in &mut r {
        if let Some(Action::Open(p))=row.action {
            if !matches!(p,Page::Graphics|Page::Language|Page::Controls|Page::Bindings|Page::Accessibility) {
                row.enabled=false;
                row.detail.clear();
            }
        }
    }
    r
}
fn screen(page:Page)->&'static str{
    match page {Page::Pause=>"pause",Page::Settings=>"settings",Page::Graphics=>"graphics",
        Page::Controls=>"controls",Page::Language=>"language",Page::Bindings=>"bindings",Page::Packs=>"packs",Page::Accessibility=>"accessibility",_=>"pause_subpage"}
}
fn id(page:Page,i:usize,r:&Row)->String {
    if page==Page::Pause{return PAUSE_IDS[i].into();}
    if r.action==Some(Action::Back) {return format!("{}.done",screen(page));}
    match r.action {
        Some(Action::Open(p))=>format!("{}.{}",screen(page),screen(p)),
        Some(Action::Fov)=>"graphics.fov".into(),Some(Action::Scale)=>"graphics.scale".into(),
        Some(Action::SetLang(Lang::Ru))=>"language.ru".into(),
        Some(Action::SetLang(Lang::En))=>"language.en".into(),
        Some(Action::ToggleViewBobbing)=>"accessibility.view_bobbing".into(),
        _=>format!("{}.unavailable.{}",screen(page),i),
    }
}
fn snapshot(page:Page,layout:&Layout,prefs:Options,rows:&[Row])->serde_json::Value {
    json!({"screen":screen(page),"language":prefs.lang.text("ru","en"),
        "controls":rows.iter().enumerate().map(|(i,row)|{
            let rect=layout.rect(row.place);
            json!({"id":id(page,i,row),"label":row.label.get(prefs.lang),
                "rect":[rect.x,rect.y,rect.w,rect.h],"enabled":row.enabled,"detail":row.visible_status(prefs.lang)})
        }).collect::<Vec<_>>()})
}

pub(super) async fn run(view:ClientView)->ReturnChoice {
    let _background=theme::PauseBackground::capture();
    let fonts=Fonts::load();
    let mut prefs=Options{lang:if view.russian{Lang::Ru}else{Lang::En},fov:view.fov_degrees,scale:view.menu_scale,view_bobbing:view.view_bobbing};
    let paths=GamePaths::discover().ok();
    let prefs_path=paths.as_ref().map(|p|p.root.join("client-options.json"));
    let key_path=paths.as_ref().map(|p|p.root.join("client-bindings.json"));
    if let Some(p)=&prefs_path {if let Ok(value)=store::read_options(p){prefs=value;}}
    let mut nav=Nav::new(Page::Pause);
    let mut input=Input::default();
    let mut note=String::new();
    let mut previous=None;
    let probe=std::env::var("ATOMIC_GUI_PROBE").as_deref()==Ok("1");
    if probe{eprintln!("Atomic client pause screen: {:?}",nav.page());}
    // Do not process the same Esc press that opened the screen.
    next_frame().await;
    loop {
        let page=nav.page();
        let layout=Layout::new(screen_width(),screen_height(),prefs.scale);
        let rows=if page==Page::Pause{pause_rows()}else{settings_rows(page,&prefs)};
        let (visual,input_action)=input.frame(&rows,&layout,true);
        let action=if is_key_pressed(KeyCode::Escape){Some(Action::Back)}else{input_action};
        let hint=if note.is_empty()&&matches!(page,Page::Graphics|Page::Language|Page::Accessibility){
            prefs.lang.text("Язык, обзор и покачивание применятся при возвращении. Масштаб меняет меню.","Language, FOV and view bobbing apply on resume. Scale affects menus.")
        }else{note.as_str()};
        theme::render(&fonts,&layout,page,prefs.lang,&rows,visual,hint);
        // A receipt describes only the rows actually submitted to the shared
        // renderer; never accepts actions or adds hidden coordinates/buttons.
        let receipt=probe.then(||snapshot(page,&layout,prefs,&rows));
        next_frame().await;
        if let Some(receipt)=receipt {
            if previous.as_ref()!=Some(&receipt) {
                eprintln!("Atomic menu frame: {receipt}");
                previous=Some(receipt);
            }
        }
        match action {
            Some(Action::Stay)=>return ReturnChoice::Stay,
            Some(Action::Save)=>return ReturnChoice::Save,
            Some(Action::Back)=>{
                if !nav.back(){return ReturnChoice::Stay;}
                input=Input::default();note.clear();
                if probe{eprintln!("Atomic client pause screen: {:?}",nav.page());}
            }
            Some(Action::Open(Page::Bindings))=>{
                if let Some(path)=&key_path {bindings::open(&fonts,prefs,path).await;input=Input::default();previous=None;}
                else {note=prefs.lang.text("Не удалось открыть настройки управления","Could not open control settings").into();}
            }
            Some(Action::Open(p)) if matches!(p,Page::Settings|Page::Graphics|Page::Language|Page::Controls|Page::Accessibility)=>{
                nav.open(p);input=Input::default();note.clear();
                if probe{eprintln!("Atomic client pause screen: {:?}",nav.page());}
            }
            Some(Action::Fov|Action::Scale|Action::SetLang(_)|Action::ToggleViewBobbing)=>{
                let mut candidate=prefs;
                match action.unwrap(){Action::Fov=>candidate.advance_fov(),Action::Scale=>candidate.advance_scale(),Action::SetLang(l)=>candidate.lang=l,Action::ToggleViewBobbing=>candidate.toggle_view_bobbing(),_=>{}}
                if candidate!=prefs {
                    if prefs_path.as_ref().is_some_and(|p|store::write_options(p,candidate).is_ok()){
                        prefs=candidate;
                        note=if action==Some(Action::Scale){
                            prefs.lang.text("Масштаб меню сохранён.","Menu scale saved.")
                        }else{prefs.lang.text("Сохранено. Настройки вида применятся при возвращении.","Saved. View preferences apply on resume.")}.into();
                        input=Input::default();
                    } else {note=prefs.lang.text("Настройки не сохранены.","Settings could not be saved.").into();}
                }
            }
            _=>{}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_only_commits_real_actions_and_disabled_categories_cannot_be_selected(){
        let rows=pause_rows();
        let layout=Layout::new(1000.,680.,100);
        assert_eq!(rows.len(),PAUSE_IDS.len());
        let enabled=rows.iter().filter_map(|r|r.action).collect::<Vec<_>>();
        assert_eq!(enabled,vec![Action::Stay,Action::Open(Page::Settings),Action::Save]);
        for (i,row) in rows.iter().enumerate(){
            let rect=layout.rect(row.place);assert!(rect.x>=0.&&rect.y>=0.&&rect.x+rect.w<=1000.&&rect.y+rect.h<=680.);
            for other in &rows[i+1..]{assert!(!row.place.overlaps(&other.place));}
            assert_eq!(model::row_at(&rows,&layout,rect.center()),row.enabled.then_some(i));
        }
        let settings=snapshot(Page::Settings,&layout,Options::default(),&settings_rows(Page::Settings,&Options::default()));
        let packs=settings["controls"].as_array().unwrap().iter().find(|r|r["id"]=="settings.packs").unwrap();
        assert_eq!(packs["enabled"],false);
        let controls=snapshot(Page::Controls,&layout,Options::default(),&settings_rows(Page::Controls,&Options::default()));
        assert!(controls["controls"].as_array().unwrap().iter().any(|r|r["id"]=="controls.bindings" && r["enabled"]==true));
        assert_eq!(snapshot(Page::Pause,&layout,Options::default(),&rows)["controls"][5]["id"],"pause.save_quit");
        assert!(settings["controls"].as_array().unwrap().iter().any(|r|r["id"]=="settings.accessibility" && r["enabled"]==true));
        let mut off=Options::default();off.view_bobbing=false;
        let access=snapshot(Page::Accessibility,&layout,off,&settings_rows(Page::Accessibility,&off));
        let bob=access["controls"].as_array().unwrap().iter().find(|r|r["id"]=="accessibility.view_bobbing").unwrap();
        assert_eq!(bob["enabled"],true);
        assert_eq!(bob["detail"],"Выкл.");
        for page in [Page::Settings,Page::Controls,Page::Graphics,Page::Language,Page::Accessibility]{
            assert!(settings_rows(page,&Options::default()).iter().all(|r|r.action!=Some(Action::Open(Page::LocalRules))));
        }
    }
}
