//! Ordinary game-owned pause screen. This module is a sibling of the menu
//! implementation, compiled as its nested module to reuse the real theme,
//! keyboard hit testing and options writer without parallel settings state.
use super::*;

fn row(place:Rect,ru:&'static str,en:&'static str,action:Option<Action>)->Row {
    Row{place,label:model::Label::new(ru,en),action,detail:String::new(),icon:None,enabled:action.is_some(),id:String::new(),selected:false,custom_label:None,fov_value:None}
}
fn pause_rows()->Vec<Row>{
    // Local closed singleplayer. Original Friends control is retained as a
    // square unavailable icon, using the original Atomic Title glyph;
    // Other Players is a multiplayer-only action.
    // External Mojang feedback/bug links are not Atomic gameplay controls.
    // Keep the icon band before Options/World Options, not a second large
    // Friends navigation button underneath Save and Quit.
    let mut friends=row(Rect::new(225.,163.5,30.,30.),"Друзья","Friends",None).id("pause.friends");
    friends.icon=Some(model::Symbol::Friends);
    vec![
        row(Rect::new(60.,80.,360.,34.),"Вернуться к игре","Back to Game",Some(Action::Stay)).id("pause.resume"),
        row(Rect::new(60.,122.,176.,34.),"Достижения","Advancements",None).id("pause.advancements"),
        row(Rect::new(244.,122.,176.,34.),"Статистика","Statistics",None).id("pause.statistics"),
        friends,
        row(Rect::new(60.,206.,176.,34.),"Настройки...","Options...",Some(Action::Open(Page::Settings))).id("pause.settings"),
        row(Rect::new(244.,206.,176.,34.),"Настройки мира...","World Options...",Some(Action::Open(Page::WorldOptions))).id("pause.world_options"),
        row(Rect::new(60.,248.,360.,34.),"Сохранить и выйти","Save and Quit to Title",Some(Action::Save)).id("pause.save_quit"),
    ]
}
fn settings_rows(page:Page,prefs:&Options)->Vec<Row>{
    model::options_page(page,prefs)
}
#[cfg(test)]
fn snapshot(page:Page,layout:&Layout,prefs:Options,rows:&[Row])->serde_json::Value {
    theme::rendered_snapshot(page,prefs.lang,layout,rows,None,None)
}

pub(super) async fn run(view:ClientView)->ReturnChoice {
    let _background=theme::PauseBackground::capture();
    let fonts=Fonts::load();
    let mut prefs=Options{lang:if view.russian{Lang::Ru}else{Lang::En},fov:view.fov_degrees,scale:view.menu_scale,view_bobbing:view.view_bobbing};
    let paths=GamePaths::discover().ok();
    let prefs_path=paths.as_ref().map(|p|p.root.join("client-options.json"));
    let key_path=paths.as_ref().map(|p|p.root.join("client-bindings.json"));
    if let Some(p)=&prefs_path {if let Ok(value)=store::read_options(p){prefs=value;}}
    let mut packs:Option<PackPanel>=None;
    let mut nav=Nav::new(Page::Pause);
    let mut input=Input::default();
    let mut note=String::new();
    let probe=std::env::var("ATOMIC_GUI_PROBE").as_deref()==Ok("1");
    if probe{eprintln!("Atomic client pause screen: {:?}",nav.page());}
    theme::reset_probe();
    // Do not process the same Esc press that opened the screen.
    next_frame().await;
    loop {
        let page=nav.page();
        let layout=Layout::new(screen_width(),screen_height(),prefs.scale);
        let mut rows=if page==Page::Pause{pause_rows()}else{settings_rows(page,&prefs)};
        let (visual,input_action)=input.frame(&rows,&layout,true);
        input.show_fov_draft(&mut rows,prefs.lang);
        let action=if is_key_pressed(KeyCode::Escape){Some(Action::Back)}else{input_action};
        let hint=if note.is_empty()&&matches!(page,Page::Graphics|Page::Language|Page::Accessibility){
            prefs.lang.text("Язык, обзор и покачивание применятся при возвращении. Масштаб меняет меню.","Language, FOV and view bobbing apply on resume. Scale affects menus.")
        }else{note.as_str()};
        theme::render(&fonts,&layout,page,prefs.lang,&rows,visual,hint);
        if page==Page::Packs {
            if let Some(packs)=packs.as_ref(){
                let mut lines=packs.lines(prefs.lang);
                // Existing rendered world keeps its current art until next
                // normal open. Never claim an immediate pack reload.
                lines[0]=format!("{} {}",prefs.lang.text("При следующем открытии:","Next world open:"),lines[0]);
                lines[3]=prefs.lang.text("Изменения применятся при следующем открытии мира.","Changes apply the next time the world opens.").into();
                theme::pack_lines(&fonts,&layout,&lines);
            }
        }
        // Same renderer and post-present receipt as Title. Never publish
        // the independent pre-present snapshot of a possibly stale tooltip.
        next_frame().await;
        theme::publish_probe();
        match action {
            Some(Action::Stay)=>return ReturnChoice::Stay,
            Some(Action::Save)=>return ReturnChoice::Save,
            Some(Action::Back)=>{
                if !nav.back(){return ReturnChoice::Stay;}
                input=Input::default();note.clear();
                if probe{eprintln!("Atomic client pause screen: {:?}",nav.page());}
            }
            Some(Action::Open(Page::Bindings))=>{
                if let Some(path)=&key_path {bindings::open(&fonts,prefs,path).await;input=Input::default();theme::reset_probe();}
                else {note=prefs.lang.text("Не удалось открыть настройки управления","Could not open control settings").into();}
            }
            Some(Action::Open(Page::Packs))=>{
                if let Some(paths)=paths.as_ref(){
                    if let Some(p)=packs.as_mut(){p.refresh();}
                    else{packs=Some(PackPanel::load(paths.resource_packs()));}
                    #[cfg(feature="candidate-pack-stack264")]
                    {if let Some(p)=packs.as_mut(){pack_picker264::screen(&fonts,prefs,p,true).await;} input=Input::default();theme::reset_probe();continue;}
                    #[cfg(not(feature="candidate-pack-stack264"))]
                    {nav.open(Page::Packs);input=Input::default();note.clear();}
                }else{note=prefs.lang.text("Папка наборов недоступна.","Resource pack folder unavailable.").into();}
            }
            Some(Action::OpenPackFolder) if page==Page::Packs=>{
                note=match packs.as_ref().map(PackPanel::reveal) {
                    Some(Ok(()))=>prefs.lang.text("Папка наборов открывается.","Opening the resource pack folder.").into(),
                    _=>prefs.lang.text("Не удалось открыть папку.","Could not open the folder.").into(),
                };
            }
            Some(Action::Open(p)) if matches!(p,Page::Settings|Page::Graphics|Page::Language|Page::Controls|Page::Accessibility|Page::WorldOptions|Page::Online)=>{
                nav.open(p);input=Input::default();note.clear();
                if probe{eprintln!("Atomic client pause screen: {:?}",nav.page());}
            }
            Some(Action::Fov|Action::SetFov(_)|Action::Scale|Action::SetLang(_)|Action::ToggleViewBobbing)=>{
                let mut candidate=prefs;
                match action.unwrap(){Action::Fov=>candidate.advance_fov(),Action::SetFov(value)=>candidate.fov=value,Action::Scale=>candidate.advance_scale(),Action::SetLang(l)=>candidate.lang=l,Action::ToggleViewBobbing=>candidate.toggle_view_bobbing(),_=>{}}
                if candidate!=prefs {
                    if prefs_path.as_ref().is_some_and(|p|store::write_options(p,candidate).is_ok()){
                        prefs=candidate;
                        note=if action==Some(Action::Scale){
                            prefs.lang.text("Масштаб меню сохранён.","Menu scale saved.")
                        }else{prefs.lang.text("Сохранено. Настройки вида применятся при возвращении.","Saved. View preferences apply on resume.")}.into();
                        if !matches!(action,Some(Action::SetFov(_))) {input=Input::default();}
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
    fn pause_friends_uses_existing_square_icon_without_becoming_an_action(){
        let rows=pause_rows();
        let (i,friend)=rows.iter().enumerate().find(|(_,r)|r.id=="pause.friends").unwrap();
        let title=model::title(&Options::default());
        let title_friend=title.iter().find(|r|r.id=="title.friends").unwrap();
        assert!(friend.icon==Some(model::Symbol::Friends));
        assert!(friend.icon==title_friend.icon);
        assert_eq!((friend.place.w,friend.place.h),(title_friend.place.w,title_friend.place.h));
        assert_eq!(friend.place.center().x,240.);
        assert!(rows[i-1].place.bottom()<friend.place.y);
        assert!(friend.place.bottom()<rows[i+1].place.y);
        assert!(!friend.enabled&&friend.action.is_none());
        for (w,h) in [(640.,360.),(1000.,680.),(1920.,1080.)]{
            for scale in model::MENU_SCALES{
                let layout=Layout::new(w,h,scale);
                let r=layout.rect(friend.place);
                assert_eq!(model::row_at(&rows,&layout,r.center()),None);
                assert_eq!(model::release_action(&rows,&layout,Some(i),r.center()),None);
            }
        }
        let mut current=None;
        for _ in 0..rows.len(){
            current=model::tab(&rows,current,false);
            assert_ne!(current,Some(i));
        }
        for lang in [Lang::Ru,Lang::En]{
            let prefs=Options{lang,..Options::default()};
            let layout=Layout::new(1000.,680.,100);
            let hovered=theme::icon_tooltip(&rows,&layout,layout.rect(friend.place).center(),None,lang).unwrap();
            assert_eq!(hovered.label,lang.text("Друзья","Friends"));
            assert_eq!(hovered.detail,Some(lang.text("Недоступно в этой сборке","Unavailable in this build")));
            assert_eq!(hovered.trigger,"hover");
            assert!(theme::icon_tooltip(&rows,&layout,Vec2::ZERO,None,lang).is_none());
            let frame=snapshot(Page::Pause,&layout,prefs,&rows);
            assert_eq!(frame["controls"][i]["presentation"],"icon");
            assert_eq!(frame["controls"][i]["detail"],"");
            assert_eq!(frame["controls"][i]["enabled"],false);
            assert!(frame["controls"][i].get("tooltip").is_none());
            // Pure receipt-schema unit fixture, not a presented native draw.
            let r=Rect::new(550.,280.,230.,55.);
            let observed=theme::rendered_snapshot(Page::Pause,lang,&layout,&rows,None,Some((&hovered,r)));
            let controls=observed["controls"].as_array().unwrap();
            assert_eq!(controls.iter().filter(|c|c.get("tooltip").is_some()).count(),1);
            assert_eq!(controls[i]["tooltip"],hovered.label);
            assert_eq!(controls[i]["tooltip_detail"],hovered.detail.unwrap());
            assert_eq!(controls[i]["tooltip_rect"],serde_json::json!([550.,280.,230.,55.]));
        }
    }
    #[test]
    fn pause_only_commits_real_actions_and_disabled_categories_cannot_be_selected(){
        let rows=pause_rows();
        model::check_audit_rows(Page::Pause,"origin=pause;mode=singleplayer",&rows);
        let layout=Layout::new(1000.,680.,100);
        assert_eq!(rows.iter().map(|r|r.id.as_str()).collect::<Vec<_>>(),
            ["pause.resume","pause.advancements","pause.statistics","pause.friends",
             "pause.settings","pause.world_options","pause.save_quit"]);
        let enabled=rows.iter().filter_map(|r|r.action).collect::<Vec<_>>();
        assert_eq!(enabled,vec![Action::Stay,Action::Open(Page::Settings),Action::Open(Page::WorldOptions),Action::Save]);
        for (i,row) in rows.iter().enumerate(){
            let rect=layout.rect(row.place);assert!(rect.x>=0.&&rect.y>=0.&&rect.x+rect.w<=1000.&&rect.y+rect.h<=680.);
            for other in &rows[i+1..]{assert!(!row.place.overlaps(&other.place));}
            assert_eq!(model::row_at(&rows,&layout,rect.center()),row.enabled.then_some(i));
        }
        let settings=snapshot(Page::Settings,&layout,Options::default(),&settings_rows(Page::Settings,&Options::default()));
        let packs=settings["controls"].as_array().unwrap().iter().find(|r|r["id"]=="settings.packs").unwrap();
        assert_eq!(packs["enabled"],true);
        assert!(settings["controls"].as_array().unwrap().iter().any(|r|r["id"]=="settings.fov"&&r["enabled"]==true));
        assert!(settings["controls"].as_array().unwrap().iter().any(|r|r["id"]=="settings.online"&&r["enabled"]==true));
        let video=settings_rows(Page::Graphics,&Options::default());
        assert!(!video.iter().any(|r|r.id=="graphics.fov"||r.action==Some(Action::Fov)));
        assert!(video.iter().any(|r|r.id=="graphics.scale"&&r.enabled));
        let world=settings_rows(Page::WorldOptions,&Options::default());
        assert_eq!(world.len(),11);
        assert!(world[..10].iter().all(|r|!r.enabled&&r.action.is_none()));
        assert_eq!(world[10].id,"worldoptions.done");
        assert!(world[10].enabled);
        let online=settings_rows(Page::Online,&Options::default());
        assert!(online[..online.len()-1].iter().all(|r|!r.enabled&&r.action.is_none()));
        assert!(online.iter().all(|r|!r.id.contains("visibility")));
        let pack_rows=settings_rows(Page::Packs,&Options::default());
        assert_eq!(pack_rows.iter().map(|r|r.id.as_str()).collect::<Vec<_>>(),["packs.folder","packs.done"]);
        let controls=snapshot(Page::Controls,&layout,Options::default(),&settings_rows(Page::Controls,&Options::default()));
        assert!(controls["controls"].as_array().unwrap().iter().any(|r|r["id"]=="controls.bindings" && r["enabled"]==true));
        assert_eq!(snapshot(Page::Pause,&layout,Options::default(),&rows)["controls"][6]["id"],"pause.save_quit");
        assert!(rows.iter().all(|r|!matches!(r.id.as_str(),"pause.other_players"|"pause.feedback"|"pause.report_bugs")));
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
