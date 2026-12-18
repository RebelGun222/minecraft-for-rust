use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq,Debug)]
enum Page {Title,Singleplayer,Multiplayer}
enum Action {Next(Page),Singleplayer,Connect,Exit,None}
fn choose(page:Page,index:usize)->Action {
    match (page,index) {
        (Page::Title,0)=>Action::Next(Page::Singleplayer),
        (Page::Title,1)=>Action::Next(Page::Multiplayer),
        (Page::Title,2)=>Action::Exit,
        (Page::Singleplayer,0)=>Action::Singleplayer,
        (Page::Multiplayer,0)=>Action::Connect,
        (Page::Singleplayer|Page::Multiplayer,1)=>Action::Next(Page::Title),
        _=>Action::None,
    }
}

fn button(label:&str,x:f32,y:f32,width:f32)->bool {
    let area=Rect::new(x,y,width,38.);
    let (mx,my)=mouse_position();
    let hover=area.contains(vec2(mx,my));
    draw_rectangle(x,y,width,38.,if hover {Color::from_rgba(88,97,77,255)} else {Color::from_rgba(49,54,46,255)});
    draw_rectangle_lines(x,y,width,38.,2.,Color::from_rgba(136,145,128,255));
    let w=measure_text(label,None,22,1.).width;
    draw_text(label,x+(width-w)*0.5,y+26.,22.,WHITE);
    hover&&is_mouse_button_pressed(MouseButton::Left)
}
fn center(text:&str,x:f32,y:f32,size:u16,color:Color){
    draw_text(text,x-measure_text(text,None,size,1.).width*0.5,y,size as f32,color);
}
fn connection(input:&str)->anyhow::Result<crate::session::live::Link> {
    let f=input.split_whitespace().collect::<Vec<_>>();
    anyhow::ensure!(f.len()==3,"Enter host, port and player name.");
    crate::check_host(f[0])?;
    let port=f[1].parse::<u16>().map_err(|_|anyhow::anyhow!("Invalid server port."))?;
    anyhow::ensure!(port>0,"Invalid server port.");
    crate::auth::Player::local(f[2])?;
    Ok(crate::session::live::start(f[0].into(),port,f[2].into()))
}
async fn world_font()->Option<Font>{
    let path=if cfg!(windows){
        std::path::PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts/segoeui.ttf")
    }else{
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into()
    };
    let bytes=std::fs::read(path).ok()?;
    load_ttf_font_from_bytes(&bytes).ok()
}
pub async fn run(){
    let mut page=Page::Title;
    let root={
        let exe_dir=||std::env::current_exe().ok()?.parent().map(std::path::Path::to_path_buf);
        #[cfg(windows)]
        {crate::updater::resource_root().or_else(exe_dir)}
        #[cfg(not(windows))]
        {exe_dir()}
    };
    let mut input:String=root.and_then(|p|
        std::fs::read_to_string(p.join("server.txt")).ok()).map(|s|s.trim().chars().take(280).collect())
        .unwrap_or_else(||"localhost 25565 Steve".into());
    let mut error=String::new();
    let mut worlds:Vec<(String,std::path::PathBuf)>=Vec::new();
    let mut selected=0usize;
    #[cfg(windows)]
    let mut updates=crate::updater::Menu::new();
    #[cfg(windows)]
    let mut first_frame=true;
    let world_font=world_font().await;
    #[cfg(target_os="linux")]
    let diagnostics=std::env::var_os("MC_TITLE_PREVIEW");
    #[cfg(target_os="linux")]
    let mut frame=0;
    loop {
        set_default_camera();
        show_mouse(true);
        set_cursor_grab(false);
        clear_background(Color::from_rgba(31,43,33,255));
        let mid=screen_width()*0.5;
        let x=mid-160.;
        center("MINECRAFT",mid,104.,58,WHITE);
        center("Rust port  |  Java Edition 26.4.1",mid,139.,22,LIGHTGRAY);
        let mut choice=None;
        match page {
            Page::Title=>{
                if button("Singleplayer",x,201.,320.) {choice=Some(0);}
                if button("Multiplayer",x,251.,320.) {choice=Some(1);}
                if button("Quit Game",x,301.,320.) {choice=Some(2);}
                #[cfg(windows)]
                if let Some(menu)=&mut updates {
                    menu.poll();
                    if menu.label().is_some_and(|label|button(label,x,369.,320.))&&menu.primary(){break}
                    if menu.enabled()&&button("Disable Auto-check",x,419.,320.){menu.disable();}
                    if menu.can_restore()&&button("Restore Previous Build",x,469.,320.)&&menu.restore(){break}
                    if !menu.status.is_empty(){center(&menu.status,mid,540.,20,LIGHTGRAY);}
                }
            }
            Page::Singleplayer=>{
                center("Select World",mid,194.,26,WHITE);
                if !worlds.is_empty() {
                    let total=worlds.len()+1;
                    if button("<",x-55.,204.,46.)||is_key_pressed(KeyCode::Left) {selected=(selected+total-1)%total;error.clear();}
                    if button(">",x+329.,204.,46.)||is_key_pressed(KeyCode::Right) {selected=(selected+1)%total;error.clear();}
                    let msg=format!("{} of {}  |  {}",selected+1,total,if selected==0 {"Local creative preview"}else{"Java Overworld / Read-only"});
                    center(&msg,mid,253.,18,LIGHTGRAY);
                }
                let name=if selected==0 {"Classic Flat"}else{worlds[selected-1].0.as_str()};
                let name=name.chars().filter(|c|!c.is_control()).take(44).collect::<String>();
                let dims=measure_text(&name,world_font.as_ref(),22,1.);
                let scale=(310./dims.width.max(1.)).min(1.);
                draw_text_ex(&name,mid-dims.width*scale*0.5,231.,TextParams{
                    font:world_font.as_ref(),font_size:22,font_scale:scale,color:LIGHTGRAY,..Default::default()
                });
                if button("Play Selected World",x,269.,320.)||is_key_pressed(KeyCode::Enter) {choice=Some(0);}
                if button("Back",x,324.,320.) {choice=Some(1);}
            }
            Page::Multiplayer=>{
                center("Direct Connection",mid,194.,26,WHITE);
                draw_rectangle(x-55.,214.,430.,36.,Color::from_rgba(15,21,17,255));
                let tail=input.chars().rev().take(45).collect::<Vec<_>>().into_iter().rev().collect::<String>();
                draw_text(&tail,x-45.,238.,20.,WHITE);
                while let Some(c)=get_char_pressed(){if !c.is_control()&&input.len()<280 { input.push(c); }}
                if is_key_pressed(KeyCode::Backspace){input.pop();}
                if button("Join Server",x,267.,320.)||is_key_pressed(KeyCode::Enter) {choice=Some(0);}
                if button("Back",x,324.,320.) {choice=Some(1);}
            }
        }
        // Clear any key events accumulated while in another page.
        if page!=Page::Multiplayer {while get_char_pressed().is_some() {}}
        if page!=Page::Title && is_key_pressed(KeyCode::Escape) {choice=Some(1);}
        if !error.is_empty(){center(&error,mid,396.,20,ORANGE);}
        if let Some(i)=choice {
            match choose(page,i){
                Action::Next(p)=>{
                    if p==Page::Singleplayer {worlds=crate::java_save::discover();selected=0;}
                    page=p;error.clear();
                }
                Action::Singleplayer if selected>0=>match crate::java_save::open(&worlds[selected-1].1){
                    Ok(snapshot)=>{
                        println!("Opening Java read-only snapshot: {}",snapshot.name);
                        crate::graphics::play_java(snapshot).await;
                        page=Page::Title;
                    }
                    Err(e)=>error=format!("Cannot open Java world: {e:#}").chars().take(105).collect(),
                },
                Action::Singleplayer=>match crate::offline::save_path().and_then(|p| crate::offline::load(&p).map(|edits|(p,edits))) {
                    Ok(save)=>{
                        crate::graphics::play_flat(save).await;
                        page=Page::Title;
                    }
                    Err(e)=>error=format!("Cannot open preview save: {e}"),
                },
                Action::Connect=>match connection(&input){
                    Ok(link)=>{crate::graphics::play_live(link).await;page=Page::Title;}
                    Err(e)=>error=e.to_string(),
                },
                Action::Exit=>break,
                Action::None=>(),
            }
        }
        #[cfg(target_os="linux")]
        if let Some(p)=&diagnostics {
            if frame==4 {
                let capture=get_screen_data();
                capture.export_png(&p.to_string_lossy());
                break;
            }
            frame+=1;
        }
        next_frame().await;
        #[cfg(windows)]
        if std::mem::take(&mut first_frame){crate::updater::mark_ready();}
    }
}

#[test]
fn title_requires_a_mode_and_an_explicit_confirm() {
    assert!(matches!(choose(Page::Title,0),Action::Next(Page::Singleplayer)));
    assert!(matches!(choose(Page::Title,1),Action::Next(Page::Multiplayer)));
    assert!(matches!(choose(Page::Singleplayer,0),Action::Singleplayer));
    assert!(matches!(choose(Page::Multiplayer,0),Action::Connect));
    assert!(matches!(choose(Page::Singleplayer,1),Action::Next(Page::Title)));
}
