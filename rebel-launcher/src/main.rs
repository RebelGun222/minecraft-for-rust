#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod game;
use macroquad::prelude::*;
use rebel_launcher::{parse_feed, Release, RELEASE_FEED};
use std::{io::Read, path::PathBuf, process::Child, sync::mpsc, time::Duration};

const BG:Color=Color::from_hex(0x191820);
const RAIL:Color=Color::from_hex(0x14131a);
const SURFACE:Color=Color::from_hex(0x24222e);
const EDGE:Color=Color::from_hex(0x363241);
const ACCENT:Color=Color::from_hex(0x514078);
const A:Color=Color::from_hex(0xa48cf2);
const FG:Color=Color::from_hex(0xf0ecfa);
const MUTED:Color=Color::from_hex(0xada6bb);
const HORIZON:&str="https://github.com/horizon-rust/horizon/releases/tag/launcher%400.2.110";

fn core_mark(x:f32,y:f32,s:f32){
    let p=|a:f32,b:f32|vec2(x+a*s,y+b*s);
    let left=Color::from_hex(0xa48cf2);
    let right=Color::from_hex(0xc4b5fd);
    let rect=|a:f32,b:f32,w:f32,h:f32,c|draw_rectangle(x+a*s,y+b*s,w*s,h*s,c);
    rect(24.,24.,68.,24.,left);
    draw_triangle(p(92.,24.),p(116.,24.),p(92.,48.),left);
    rect(24.,48.,24.,44.,left);
    draw_triangle(p(24.,92.),p(48.,92.),p(24.,116.),left);
    rect(92.,72.,24.,44.,right);
    draw_triangle(p(92.,72.),p(116.,48.),p(116.,72.),right);
    rect(72.,92.,20.,24.,right);
    draw_triangle(p(48.,116.),p(72.,92.),p(72.,116.),right);
    rect(60.,60.,20.,20.,Color::from_hex(0x8063ce));
}
fn wordmark(f:Option<&Font>, x:f32, y:f32) {
    for (i,c) in ["A","T","O","M","I","C"].iter().enumerate(){
        label(f,c,x+i as f32*15.,y,17,FG);
    }
}
fn config()->Conf{Conf{window_title:"Atomic".into(),window_width:820,window_height:510,window_resizable:false,high_dpi:false,..Default::default()}}
fn label(f:Option<&Font>,s:&str,x:f32,y:f32,size:u16,c:Color){draw_text_ex(s,x,y,TextParams{font:f,font_size:size,color:c,..Default::default()});}
fn button(f:Option<&Font>,s:&str,r:Rect,fill:Color,on:bool)->bool{
    let (x,y)=mouse_position();
    let hover=r.contains(vec2(x,y))&&on;
    draw_rectangle(r.x,r.y,r.w,r.h,if hover{Color::new((fill.r+0.08).min(1.),(fill.g+0.08).min(1.),(fill.b+0.08).min(1.),1.)}else{fill});
    draw_rectangle_lines(r.x,r.y,r.w,r.h,1.,if fill==ACCENT{A}else{EDGE});
    let m=measure_text(s,f,16,1.);
    label(f,s,r.x+(r.w-m.width)/2.,r.y+r.h/2.+5.,16,if on{FG}else{MUTED});
    hover&&is_mouse_button_pressed(MouseButton::Left)
}
fn open_link(url:&str)->std::io::Result<()>{
    #[cfg(windows)]
    let mut cmd=std::process::Command::new("explorer.exe");
    #[cfg(not(windows))]
    let mut cmd=std::process::Command::new("xdg-open");
    cmd.arg(url).spawn().map(|_|())
}
fn release_check()->Result<Option<Release>,String>{
    let agent=ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).redirects(0).build();
    let response=agent.get(RELEASE_FEED).set("User-Agent","Atomic-Launcher/0.1")
        .set("Accept","application/vnd.github+json").call()
        .map_err(|e| match e {
            ureq::Error::Status(403 | 429, _) => "GitHub ограничил запросы. Попробуйте позже.".to_owned(),
            ureq::Error::Status(code, _) => format!("GitHub вернул HTTP {code}."),
            ureq::Error::Transport(_) => "Нет связи с GitHub. Проверьте сеть.".to_owned(),
        })?;
    let mut raw=Vec::new();
    response.into_reader().take(512*1024+1).read_to_end(&mut raw).map_err(|e|e.to_string())?;
    let installed=option_env!("ATOMIC_BUILD").and_then(|s|s.parse::<u64>().ok()).unwrap_or(0);
    parse_feed(&raw,installed).map_err(|e|format!("Некорректный ответ GitHub: {e:?}"))
}
fn root()->PathBuf{std::env::current_exe().ok().and_then(|p|p.parent().map(|p|p.to_path_buf())).unwrap_or_else(||PathBuf::from("."))}
async fn ui_font()->Option<Font>{
    let windows=std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(||PathBuf::from("C:/Windows"));
    for p in [windows.join("Fonts/segoeui.ttf"),PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")]{
        if let Ok(b)=std::fs::read(p){if let Ok(f)=load_ttf_font_from_bytes(&b){return Some(f);}}
    } None
}
#[macroquad::main(config)]
async fn main(){
    let font=ui_font().await; let f=font.as_ref();
    let base=root();
    let mut tab=0u8; let mut child:Option<Child>=None;
    let mut status=String::from("Atomic 0.1 · Готов к работе");
    let mut update=String::from("Обновления ещё не проверялись.");
    let mut selected:Option<Release>=None;
    let mut pending=None::<mpsc::Receiver<Result<Option<Release>,String>>>;
    loop {
        if let Some(p)=&mut child{
            match p.try_wait(){
                Ok(Some(s))=>{status=if s.success(){"Игра закрыта.".into()}else{format!("Horizon завершился ({s}). Проверьте вход и профиль.")}; child=None;}
                Ok(None)=>{}
                Err(e)=>{status=format!("Ошибка процесса: {e}");child=None;}
            }
        }
        if let Some(rx)=&pending{
            match rx.try_recv(){
                Ok(result)=>{pending=None;match result{
                    Ok(Some(r))=>{update=format!("Доступна сборка №{}",r.build);selected=Some(r);}
                    Ok(None)=>{update="Подходящих новых релизов 26.3 нет.".into();selected=None;}
                    Err(e)=>{update=e;selected=None;}
                }}
                Err(mpsc::TryRecvError::Disconnected)=>{pending=None;update="Проверка прервалась.".into();}
                Err(mpsc::TryRecvError::Empty)=>{}
            }
        }
        let backend=game::backend_at(&base);
        clear_background(BG);
        draw_rectangle(0.,0.,820.,44.,RAIL);
        draw_rectangle(0.,44.,188.,438.,RAIL);
        draw_rectangle(188.,44.,1.,438.,EDGE);
        draw_rectangle(0.,43.,820.,1.,EDGE);
        draw_rectangle(0.,482.,820.,28.,RAIL);
        draw_rectangle(0.,482.,820.,1.,EDGE);
        core_mark(9.,4.,0.26);
        wordmark(f,48.,28.);
        label(f,"Minecraft 26.3 / Rust",650.,29.,14,MUTED);
        label(f,"ПРОЕКТ",20.,72.,13,MUTED);
        for (i,name) in ["Игра","Обновления","Настройка"].into_iter().enumerate(){
            let y=88.+i as f32*38.;
            if button(f,name,Rect::new(12.,y,164.,32.),if tab==i as u8{SURFACE}else{RAIL},true){tab=i as u8;}
            if tab==i as u8{draw_rectangle(12.,y,3.,32.,A);}
        }
        label(f,match tab{0=>"Игра",1=>"Обновления",_=>"Настройка"},220.,94.,32,FG);
        draw_rectangle(220.,122.,568.,264.,SURFACE);
        draw_rectangle_lines(220.,122.,568.,264.,1.,EDGE);
        match tab{
            0=>{
                label(f,"Minecraft 26.3",246.,166.,25,FG);
                draw_rectangle(656.,146.,108.,108.,BG);
                core_mark(656.,146.,108./140.);
                label(f,"Beyond the Core",660.,275.,13,MUTED);
                label(f,"Запуск через Horizon",246.,199.,17,MUTED);
                label(f,if backend.is_some(){"Компонент Horizon найден."}else{"Добавьте Horizon через «Настройку»."},246.,234.,16,MUTED);
                if button(f,"Играть",Rect::new(246.,278.,150.,38.),ACCENT,backend.is_some()&&child.is_none()){
                    if let Some(path)=&backend{match game::start(path,true){Ok(p)=>{child=Some(p);status="Horizon запускает игру…".into();}Err(e)=>status=format!("Не удалось запустить Horizon: {e}")}}
                }
            }
            1=>{
                label(f,"GitHub Releases",246.,166.,25,FG);
                label(f,"Канал Atomic · Minecraft 26.3 · Windows x64",246.,199.,17,MUTED);
                let line:String=update.chars().take(65).collect();label(f,&line,246.,237.,16,FG);
                if button(f,if pending.is_some(){"Проверяем…"}else{"Проверить обновления"},Rect::new(246.,278.,234.,38.),ACCENT,pending.is_none()){
                    selected=None;let (tx,rx)=mpsc::channel();pending=Some(rx);update="Запрашиваем список релизов…".into();
                    std::thread::spawn(move ||{let _=tx.send(release_check());});
                }
                if let Some(r)=&selected{ if button(f,"Открыть релиз",Rect::new(491.,278.,150.,38.),RAIL,true){
                    let url=format!("https://github.com/RebelGun222/minecraft-for-rust/releases/tag/horizon-26.3-win-{}",r.build);
                    if let Err(e)=open_link(&url){status=format!("Не удалось открыть релиз: {e}");}
                }}
            }
            _=>{
                label(f,"Компонент игры",246.,166.,25,FG);
                label(f,"Рядом с Atomic: backend / horizon-launcher.exe",246.,199.,16,MUTED);
                label(f,"При первом входе Horizon попросит аккаунт владельца.",246.,228.,16,MUTED);
                label(f,"Выберите профиль Minecraft 26.3 в Horizon.",246.,254.,16,MUTED);
                if button(f,if backend.is_some(){"Открыть Horizon"}else{"Скачать Horizon"},Rect::new(246.,278.,194.,38.),ACCENT,child.is_none()){
                    let result=match &backend{Some(path)=>game::start(path,false).map(|_|()),None=>open_link(HORIZON)};
                    if let Err(e)=result{status=format!("Не удалось открыть: {e}");}
                }
            }
        }
        let line:String=status.chars().take(93).collect();label(f,&line,15.,502.,14,MUTED);
        next_frame().await;
    }
}

