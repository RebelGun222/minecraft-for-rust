#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod self_update;
#[cfg(any(windows,test))]
mod game_install;
mod profile;
mod minecraft_layout;
use macroquad::prelude::*;
use rebel_launcher::{parse_feed, Release, RELEASE_FEED};
use std::{io::Read, path::PathBuf, sync::mpsc, time::Duration};

const BG: Color = Color::from_hex(0x141318);
const RAIL: Color = Color::from_hex(0x18161e);
const PANEL: Color = Color::from_hex(0x1e1c25);
const LINE: Color = Color::from_hex(0x312c3b);
const SELECT: Color = Color::from_hex(0x302741);
const A: Color = Color::from_hex(0xa48cf2);
const PALE: Color = Color::from_hex(0xc4b5fd);
const CORE: Color = Color::from_hex(0x8063ce);
const FG: Color = Color::from_hex(0xf1edf9);
const MUTED: Color = Color::from_hex(0xaaa2b8);

const WIDTH: f32 = 1100.;
const HEIGHT: f32 = 720.;
const RAIL_W: f32 = 196.;
const TOP: f32 = 52.;
const FOOT: f32 = 690.;
const X: f32 = 224.;
const W: f32 = 848.;
const INTER_OFL:&str=include_str!("../assets/fonts/Inter-OFL.txt");
const MONO_OFL:&str=include_str!("../assets/fonts/JetBrainsMono-OFL.txt");

#[derive(Clone, Copy, PartialEq)]
enum Page { Home, Builds, Downloads, Settings, Profile, Licenses }
struct Fonts { ui: Font, title: Font, mono: Font }
impl Fonts {
    fn load() -> Self {
        Self {
            ui: load_ttf_font_from_bytes(include_bytes!("../assets/fonts/Inter-Regular.ttf")).expect("bundled Atomic UI font"),
            title: load_ttf_font_from_bytes(include_bytes!("../assets/fonts/Inter-Semibold.ttf")).expect("bundled Atomic UI semibold"),
            mono: load_ttf_font_from_bytes(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf")).expect("bundled Atomic Mono font"),
        }
    }
}
fn text(f: &Font, s: &str, x: f32, y: f32, size: u16, color: Color) {
    draw_text_ex(s, x, y, TextParams { font: Some(f), font_size: size, color, ..Default::default() });
}
fn tracked(f: &Font, s: &str, x: f32, y: f32, size: u16, color: Color, gap:f32) {
    let mut next=x;
    for c in s.chars(){
        let mut bytes=[0;4];let g=c.encode_utf8(&mut bytes);
        text(f,g,next,y,size,color);
        next+=measure_text(g,Some(f),size,1.).width+gap;
    }
}
fn area(r: Rect, fill: Color) { draw_rectangle(r.x,r.y,r.w,r.h,fill); }
fn border(r: Rect) {
    draw_rectangle_lines(r.x,r.y,r.w,r.h,1.,LINE);
}
fn hovering(r:Rect)->bool {
    let (x,y)=mouse_position(); r.contains(vec2(x,y))
}
fn shell_part(x:f32,y:f32,s:f32,c:Color,right:bool) {
    let p=|a:f32,b:f32|vec2(x+a*s,y+b*s);
    // The two paths are intentionally not mirror copies: the shorter right leg
    // leaves the diagonal break of the approved Atomic Core mark.
    let poly=if right{
        [(116.,116.),(48.,116.),(72.,92.),(92.,92.),(92.,72.),(116.,48.)]
    }else{
        [(24.,24.),(116.,24.),(92.,48.),(48.,48.),(48.,92.),(24.,116.)]
    };
    for &(a,b) in &[(1,2),(2,3),(3,4),(4,5)]{
        draw_triangle(p(poly[0].0,poly[0].1),p(poly[a].0,poly[a].1),p(poly[b].0,poly[b].1),c);
    }
}
fn core_mark(x:f32,y:f32,s:f32,split:f32) {
    shell_part(x-split,y-split,s,A,false);
    shell_part(x+split,y+split,s,PALE,true);
    let shrink=split*0.15;
    draw_rectangle(x+60.*s+shrink,y+60.*s+shrink,20.*s-2.*shrink,20.*s-2.*shrink,CORE);
}
fn icon_pixels<const N: usize>(size:usize)->[u8;N] {
    let mut out=[0;N];
    let left=|x:f32,y:f32|
        ((24.0..=92.).contains(&x)&&(24.0..=48.).contains(&y))
        || ((24.0..=48.).contains(&x)&&(48.0..=92.).contains(&y))
        || ((92.0..=116.).contains(&x)&&(24.0..=48.).contains(&y)&&x+y<=140.)
        || ((24.0..=48.).contains(&x)&&(92.0..=116.).contains(&y)&&x+y<=140.);
    let right=|x:f32,y:f32|
        ((92.0..=116.).contains(&x)&&(72.0..=116.).contains(&y))
        || ((72.0..=92.).contains(&x)&&(92.0..=116.).contains(&y))
        || ((92.0..=116.).contains(&x)&&(48.0..=72.).contains(&y)&&x+y>=164.)
        || ((48.0..=72.).contains(&x)&&(92.0..=116.).contains(&y)&&x+y>=164.);
    for y in 0..size { for x in 0..size {
        let fx=(x as f32+0.5)*140./size as f32;
        let fy=(y as f32+0.5)*140./size as f32;
        let p=if left(fx,fy){[164,140,242,255]}else if right(fx,fy){[196,181,253,255]}
            else if (60.0..=80.).contains(&fx)&&(60.0..=80.).contains(&fy){[128,99,206,255]}
            else {[25,24,32,255]};
        out[(y*size+x)*4..(y*size+x+1)*4].copy_from_slice(&p);
    }}
    out
}
fn config() -> Conf {
    Conf {
        window_title: "Atomic".into(),
        window_width: WIDTH as i32,
        window_height: HEIGHT as i32,
        window_resizable: false,
        high_dpi: false,
        icon: Some(miniquad::conf::Icon {
            small: icon_pixels::<1024>(16),
            medium: icon_pixels::<4096>(32),
            big: icon_pixels::<16384>(64),
        }),
        ..Default::default()
    }
}
fn cmd(f:&Fonts,label:&str,r:Rect,primary:bool,enabled:bool)->bool{
    let hover=enabled&&hovering(r);
    area(r,if primary&&enabled{A}else if hover{SELECT}else{PANEL});
    border(r);
    text(&f.ui,label,r.x+14.,r.y+r.h/2.+5.,15,if !enabled{MUTED}else if primary{BG}else{FG});
    hover&&is_mouse_button_pressed(MouseButton::Left)
}
fn nav(f:&Fonts,page:&mut Page){
    let nav=[(Some(Page::Home),"Главная"),(Some(Page::Builds),"Сборки"),(None,"Модификации"),(None,"Серверы"),
        (Some(Page::Downloads),"Загрузки"),(Some(Page::Settings),"Настройки"),(Some(Page::Profile),"Профиль")];
    text(&f.ui,"РАБОЧАЯ ОБЛАСТЬ",18.,86.,12,MUTED);
    for (i,(view,label)) in nav.into_iter().enumerate(){
        let y=110.+i as f32*47.;
        let r=Rect::new(10.,y,175.,40.);
        let active=view==Some(*page);let over=view.is_some()&&hovering(r);
        if active||over{area(r,SELECT);}
        if active{area(Rect::new(10.,y,3.,40.),A);}
        text(&f.ui,label,24.,y+25.,15,if view.is_some(){FG}else{Color::from_hex(0x6a6277)});
        if over&&is_mouse_button_pressed(MouseButton::Left){if let Some(v)=view{*page=v;}}
    }
}
fn section_title(f:&Fonts,title:&str){
    text(&f.ui,"БИБЛИОТЕКА  /  MINECRAFT",X,85.,13,MUTED);
    text(&f.title,title,X,136.,34,FG);
}
fn stripe(x:f32,y:f32,w:f32,h:f32,c:Color){
    draw_triangle(vec2(x,y),vec2(x+w,y),vec2(x+w-100.,y+h),c);
    draw_triangle(vec2(x,y),vec2(x+w-100.,y+h),vec2(x-100.,y+h),c);
}
fn tex(img:&image::RgbaImage)->Texture2D{
    let t=Texture2D::from_rgba8(img.width() as u16,img.height() as u16,img.as_raw());
    t.set_filter(FilterMode::Nearest);t
}
fn skin_preview(skin:&Texture2D,x:f32,y:f32){
    let b=|sx:f32,sy:f32,w:f32,h:f32,dx:f32,dy:f32| {
        draw_texture_ex(skin,x+dx,y+dy,WHITE,DrawTextureParams{source:Some(Rect::new(sx,sy,w,h)),
            dest_size:Some(vec2(w*6.,h*6.)),..Default::default()});
    };
    let tall=skin.height()>=64.;
    b(8.,8.,8.,8.,24.,0.);b(40.,8.,8.,8.,24.,0.);
    b(20.,20.,8.,12.,24.,48.);b(44.,20.,4.,12.,0.,48.);
    b(if tall{36.}else{44.},if tall{52.}else{20.},4.,12.,72.,48.);
    b(4.,20.,4.,12.,24.,120.);b(if tall{20.}else{4.},if tall{52.}else{20.},4.,12.,48.,120.);
    if tall{ b(20.,36.,8.,12.,24.,48.);b(44.,36.,4.,12.,0.,48.);b(52.,52.,4.,12.,72.,48.);b(4.,36.,4.,12.,24.,120.);b(4.,52.,4.,12.,48.,120.); }
}
fn open_item(target:impl AsRef<std::ffi::OsStr>)->std::io::Result<()> {
    #[cfg(windows)]
    let mut command=std::process::Command::new("explorer.exe");
    #[cfg(not(windows))]
    let mut command=std::process::Command::new("xdg-open");
    command.arg(target).spawn().map(|_|())
}
fn release_check()->Result<Option<Release>,String>{
    let agent=ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).redirects(0).build();
    let response=agent.get(RELEASE_FEED).set("User-Agent","Atomic-Launcher/0.7")
        .set("Accept","application/vnd.github+json").call().map_err(|e| match e {
            ureq::Error::Status(403 | 429, _) => "GitHub отклонил запрос. Попробуйте позже.".to_owned(),
            ureq::Error::Status(code, _) => format!("GitHub вернул HTTP {code}."),
            ureq::Error::Transport(_) => "Нет связи с GitHub. Проверьте сеть.".to_owned(),
        })?;
    let mut raw=Vec::new();
    response.into_reader().take(512*1024+1).read_to_end(&mut raw).map_err(|e|e.to_string())?;
    parse_feed(&raw,0).map_err(|e|format!("Некорректный ответ GitHub: {e:?}"))
}
type Check = mpsc::Receiver<Result<Option<(Release,Option<PathBuf>)>,String>>;
type Install = mpsc::Receiver<Result<PathBuf,String>>;
#[derive(Clone,Copy)]
enum Intent{Check,Download}

fn launch_probe(pending:&mut Option<(Intent,Check)>, intent:Intent, status:&mut String){
    if pending.is_some(){return;}
    let (tx,rx)=mpsc::channel();*pending=Some((intent,rx));*status="Проверяем релизы GitHub…".into();
    std::thread::spawn(move||{
        let found=release_check().map(|release|release.map(|r|{
            #[cfg(windows)]
            let installed=game_install::locate_existing(&r);
            #[cfg(not(windows))]
            let installed=None;
            (r,installed)
        }));
        let _=tx.send(found);
    });
}
fn main(){
    #[cfg(windows)]
    if self_update::boot(){return}
    macroquad::Window::from_config(config(),run());
}
async fn run(){
    let f=Fonts::load();
    let mut page=Page::Home;
    let mut profile=profile::Profile::load();
    let mut nick=profile.nick.clone();
    let mut focused=false;
    let mut skin=profile.preview().as_ref().map(tex);
    let mut profile_status=String::from("Настройки локального профиля");
    let mut status=String::from("Игровой клиент не подключён");
    let mut pending:Option<(Intent,Check)>=None;
    let mut install:Option<Install>=None;
    let mut installed:Option<PathBuf>=None;
    let mut game_is_preview=false;
    let mut layout=minecraft_layout::probe_default();
    launch_probe(&mut pending,Intent::Check,&mut status);
    #[cfg(windows)]
    let mut updater=self_update::Menu::new();
    #[cfg(windows)]
    let mut mark_first=true;
    let mut license_scroll=0usize;
    let licenses:Vec<_>=INTER_OFL.lines().chain(std::iter::once("")).chain(MONO_OFL.lines()).collect();
    loop {
        #[cfg(windows)]
        if let Some(m)=&mut updater {m.poll();if m.apply(){return;}}
        if let Some((intent,rx))=&pending{
            let intent=*intent;
            match rx.try_recv(){
                Ok(result)=>{
                    pending=None;
                    match result {
                        Ok(None)=>{game_is_preview=false;status="Совместимый релиз игры пока не опубликован.".into();},
                        Err(e)=>status=e,
                        Ok(Some((release,existing)))=>{
                          game_is_preview=release.preview;
                          if let Some(path)=existing{
                            installed=Some(path);
                            status=format!("Установлена сборка 26.3 №{}.",release.build);
                            continue;
                          }
                          match intent {
                            Intent::Check=>status=format!("Доступна {} сборка 26.3 №{}.",if release.preview{"тестовая"}else{"стабильная"},release.build),
                            Intent::Download=>{
                                #[cfg(windows)]
                                {
                                    status=format!("Скачиваем и проверяем сборку №{}…",release.build);
                                    let (tx,rx)=mpsc::channel();install=Some(rx);
                                    std::thread::spawn(move||{let _=tx.send(game_install::download(release).map_err(|e|e.to_string()));});
                                }
                                #[cfg(not(windows))]
                                {status="Загрузка игры доступна в Windows-версии Atomic.".into();}
                            }
                          }
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty)=>{}
                Err(mpsc::TryRecvError::Disconnected)=>{pending=None;status="Проверка релиза прервана.".into();}
            }
        }
        if let Some(rx)=&install{
            match rx.try_recv(){
                Ok(Ok(path))=>{install=None;installed=Some(path);status="Пакет проверен и установлен. Запуск пока не подключён.".into();}
                Ok(Err(e))=>{install=None;status=e;}
                Err(mpsc::TryRecvError::Disconnected)=>{install=None;status="Загрузка прервана.".into();}
                Err(mpsc::TryRecvError::Empty)=>{}
            }
        }
        if page==Page::Profile&&focused {
            while let Some(c)=get_char_pressed(){if nick.len()<16&&(c.is_ascii_alphanumeric()||c=='_'){nick.push(c);}}
            if is_key_pressed(KeyCode::Backspace){nick.pop();}
            if is_key_pressed(KeyCode::Enter){
                profile_status=match profile.set_nick(&nick){Ok(())=>"Профиль сохранён".into(),Err(e)=>e.to_string()};
            }
        }else{while get_char_pressed().is_some(){}}
        clear_background(BG);
        area(Rect::new(0.,0.,WIDTH,TOP),RAIL);
        area(Rect::new(0.,TOP,RAIL_W,FOOT-TOP),RAIL);
        area(Rect::new(0.,FOOT,WIDTH,HEIGHT-FOOT),RAIL);
        draw_line(0.,TOP,WIDTH,TOP,1.,LINE);draw_line(RAIL_W,TOP,RAIL_W,FOOT,1.,LINE);draw_line(0.,FOOT,WIDTH,FOOT,1.,LINE);
        core_mark(12.,7.,0.27,0.);
        tracked(&f.title,"ATOMIC",58.,33.,17,FG,5.);
        text(&f.ui,"/  CORE",185.,32.,13,MUTED);
        text(&f.mono,"ATOMIC  /  v0.7.0",14.,710.,12,MUTED);
        text(&f.mono,"WINDOWS  x64",939.,710.,12,MUTED);
        let available=pending.is_none()&&install.is_none();
        let download_label=if game_is_preview{"Скачать тестовый ZIP"}else{"Скачать игру"};
        let mut action=None;
        match page {
            Page::Home=>{
                section_title(&f,"Главная");
                text(&f.ui,"Управление игровым профилем",X,164.,17,MUTED);
                area(Rect::new(X,184.,W,186.),Color::from_hex(0x231e2f));
                for i in 0..8{let xx=(X+W)-280.+i as f32*32.;stripe(xx,184.,12.,186.,Color::from_hex(0x2a2338));}
                core_mark(X+W-190.,195.,160./140.,0.);
                text(&f.mono,"HORIZON 26.3",X+22.,222.,13,A);
                text(&f.title,"MINECRAFT",X+22.,272.,37,FG);
                text(&f.ui,&profile.nick,X+22.,301.,17,MUTED);
                let play=Rect::new(X+22.,315.,145.,42.);
                area(play,PANEL);border(play);text(&f.ui,"Играть",play.x+14.,play.y+27.,15,MUTED);
                if cmd(&f,download_label,Rect::new(X+178.,315.,190.,42.),installed.is_none(),available&&installed.is_none()){action=Some(Intent::Download);}
                let why=if installed.is_none(){"Сначала скачай клиент 26.3"}else if !layout.found(){"Нужна установленная копия Minecraft 26.3"}else{"Не подключён официальный вход Microsoft"};
                text(&f.ui,why,X+384.,342.,14,MUTED);
                let mid=X+W/2.;
                for (i,(key,value)) in [("Игровой профиль","Основной".to_owned()),("Режим запуска","Клиент не подключён".into()),
                    ("Память (настройка)",format!("{} MB",profile.ram)),("Исполняемый файл",if installed.is_some(){"Пакет установлен".into()}else{"Не установлен".into()})].into_iter().enumerate() {
                    let x=if i%2==0{X}else{mid+6.};let y=388.+(i/2)as f32*72.;
                    area(Rect::new(x,y,W/2.-6.,60.),PANEL);draw_line(x,y,x+W/2.-6.,y,1.,LINE);
                    text(&f.ui,key,x+12.,y+20.,13,MUTED);text(&f.ui,&value,x+12.,y+45.,17,FG);
                }
                text(&f.ui,&status,X,553.,15,MUTED);
                if cmd(&f,"Проверить готовность",Rect::new(X,565.,190.,40.),false,true){
                    layout=minecraft_layout::probe_default();
                    action=Some(Intent::Check);
                }
                if cmd(&f,"Открыть загрузки",Rect::new(X+W-200.,565.,200.,40.),false,true){page=Page::Downloads;}
            }
            Page::Builds=>{
                section_title(&f,"Мои сборки");
                area(Rect::new(X,175.,W,115.),PANEL);
                core_mark(X+12.,185.,85./140.,0.);
                text(&f.ui,"Основной профиль",X+110.,218.,18,FG);
                text(&f.ui,&status,X+110.,250.,15,MUTED);
                if cmd(&f,download_label,Rect::new(X,310.,200.,42.),true,available&&installed.is_none()){action=Some(Intent::Download);}
            }
            Page::Downloads=>{
                section_title(&f,"Загрузки");
                area(Rect::new(X,175.,W,154.),PANEL);
                text(&f.title,"Minecraft 26.3",X+16.,211.,19,FG);
                text(&f.ui,&status,X+16.,245.,15,MUTED);
                if cmd(&f,download_label,Rect::new(X+16.,269.,170.,40.),true,available&&installed.is_none()){action=Some(Intent::Download);}
                if cmd(&f,"Проверить релизы",Rect::new(X+198.,269.,180.,40.),false,available){action=Some(Intent::Check);}
                if let Some(path)=&installed{
                    if cmd(&f,"Открыть папку",Rect::new(X+390.,269.,160.,40.),false,true)&&open_item(path).is_err(){status="Не удалось открыть папку.".into();}
                }
                area(Rect::new(X,356.,W,140.),PANEL);
                text(&f.title,"Обновления Atomic",X+16.,392.,19,FG);
                #[cfg(windows)]
                if let Some(m)=&mut updater{
                    text(&f.ui,&m.status,X+16.,425.,15,MUTED);
                    if cmd(&f,"Проверить Atomic",Rect::new(X+16.,440.,175.,40.),false,true){m.check();}
                }
                #[cfg(not(windows))]
                text(&f.ui,"Самообновление доступно в Windows-версии.",X+16.,425.,15,MUTED);
            }
            Page::Settings=>{
                section_title(&f,"Настройки");
                text(&f.ui,"Параметры запуска",X,190.,18,FG);
                area(Rect::new(X,210.,W,130.),PANEL);
                text(&f.ui,&format!("Оперативная память: {} MB",profile.ram),X+16.,246.,17,FG);
                area(Rect::new(X+16.,260.,W-32.,4.),LINE);
                area(Rect::new(X+16.,260.,(W-32.)*(profile.ram as f32/12288.),4.),A);
                for (delta,x,label) in [(-512,X+16.,"− 512"),(512,X+120.,"+ 512")]{
                    let n=(profile.ram as i32+delta).clamp(1024,12288)as u32;
                    if cmd(&f,label,Rect::new(x,280.,94.,42.),false,n!=profile.ram){
                        status=match profile.set_ram(n){Ok(())=>"Настройка сохранена.".into(),Err(e)=>e.to_string()};
                    }
                }
                text(&f.ui,"Сохраняется в профиле, но не меняет память нативного клиента.",X,380.,14,MUTED);
                text(&f.ui,&status,X,415.,14,MUTED);
                text(&f.ui,"Ресурсы Minecraft 26.3",X,463.,18,FG);
                text(&f.ui,layout.label(),X,493.,14,MUTED);
                if let Some(path)=layout.root.as_ref(){
                    let display:String=path.display().to_string().chars().take(95).collect();
                    text(&f.ui,&display,X,518.,14,MUTED);
                }
                if cmd(&f,"Лицензии",Rect::new(X,546.,160.,38.),false,true){page=Page::Licenses;}
            }
            Page::Profile=>{
                section_title(&f,"Профиль");
                text(&f.ui,"Локальный игровой профиль",X,169.,17,MUTED);
                area(Rect::new(X,190.,220.,310.),PANEL);
                if let Some(t)=&skin{skin_preview(t,X+62.,220.);}else{core_mark(X+40.,234.,1.0,0.);}
                text(&f.ui,"Предпросмотр скина",X+16.,483.,13,MUTED);
                let xx=X+244.;
                text(&f.ui,"Никнейм",xx,211.,17,FG);
                let input=Rect::new(xx,225.,300.,34.);area(input,RAIL);border(input);
                if is_mouse_button_pressed(MouseButton::Left){focused=hovering(input);}
                if focused{draw_line(input.x,input.y+input.h,input.x+input.w,input.y+input.h,2.,A);}
                text(&f.ui,&nick,xx+10.,248.,16,FG);
                if cmd(&f,"Сохранить ник",Rect::new(xx,270.,200.,42.),true,true){
                    profile_status=match profile.set_nick(&nick){Ok(())=>"Профиль сохранён".into(),Err(e)=>e.to_string()};
                }
                text(&f.ui,"Скин Minecraft",xx,350.,17,FG);
                if cmd(&f,"Выбрать PNG",Rect::new(xx,365.,220.,42.),false,true){
                    if let Some(path)=profile::pick_png(){
                        profile_status=match profile.set_skin(&path){Ok(img)=>{skin=Some(tex(&img));"Скин сохранён".into()},Err(e)=>e.to_string()};
                    }
                }
                if cmd(&f,"Удалить скин",Rect::new(xx,417.,220.,42.),false,skin.is_some()){
                    profile_status=match profile.clear_skin(){Ok(())=>{skin=None;"Скин удалён".into()},Err(e)=>e.to_string()};
                }
                text(&f.ui,&profile_status,X,539.,14,MUTED);
                text(&f.ui,"Локальные данные: ник и скин пока не передаются игре.",X,563.,14,MUTED);
            }
            Page::Licenses=>{
                section_title(&f,"Лицензии");
                let dy=mouse_wheel().1;if dy>0.{license_scroll=license_scroll.saturating_sub(3);}if dy<0.{license_scroll=(license_scroll+3).min(licenses.len().saturating_sub(25));}
                area(Rect::new(X,162.,W,452.),PANEL);
                for (i,line) in licenses.iter().skip(license_scroll).take(25).enumerate(){text(&f.mono,line,X+14.,188.+i as f32*16.,12,FG);}
            }
        }
        nav(&f,&mut page);
        if let Some(a)=action {launch_probe(&mut pending,a,&mut status);}
        next_frame().await;
        #[cfg(windows)]
        if mark_first {self_update::mark_ready();mark_first=false;}
    }
}

#[cfg(test)]
mod visual_tests {
    #[test]
    fn core_mark_retains_both_diagonal_openings() {
        let p=super::icon_pixels::<78400>(140);
        let sample=|x:usize,y:usize| &p[(y*140+x)*4..(y*140+x+1)*4];
        assert_eq!(sample(110,41), &[25,24,32,255]);
        assert_eq!(sample(39,109), &[25,24,32,255]);
        assert_eq!(sample(32,32), &[164,140,242,255]);
        assert_eq!(sample(108,108), &[196,181,253,255]);
        assert_eq!(sample(70,70), &[128,99,206,255]);
    }
}
