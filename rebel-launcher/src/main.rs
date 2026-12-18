#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod self_update;
use macroquad::prelude::*;
use rebel_launcher::{parse_feed, Release, RELEASE_FEED};
use std::{io::Read, path::PathBuf, sync::mpsc, time::Duration};

const BG:Color=Color::from_hex(0x191820);
const RAIL:Color=Color::from_hex(0x14131a);
const SURFACE:Color=Color::from_hex(0x24222e);
const EDGE:Color=Color::from_hex(0x363241);
const ACCENT:Color=Color::from_hex(0x514078);
const A:Color=Color::from_hex(0xa48cf2);
const FG:Color=Color::from_hex(0xf0ecfa);
const MUTED:Color=Color::from_hex(0xada6bb);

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
fn banner(f:Option<&Font>,x:f32,y:f32,w:f32,h:f32){
    let top=Color::from_hex(0x211b37); let bottom=Color::from_hex(0x6e5a93);
    for r in 0..(h as u32){
        let t=r as f32/h;
        draw_rectangle(x,y+r as f32,w,1.,
            Color::new(top.r+(bottom.r-top.r)*t,top.g+(bottom.g-top.g)*t,top.b+(bottom.b-top.b)*t,1.));
    }
    let cols=[115.,90.,65.,95.,110.,80.,55.,80.,105.,75.,90.,65.];
    let front=[125.,108.,130.,112.,133.,115.,140.,108.,128.];
    draw_rectangle(x+w*0.76,y+h*0.15,h*0.19,h*0.19,Color::from_hex(0xc4b5fd));
    for (layer,color) in [(&cols[..],0x39314d),(&front[..],0x242033)]{
        let step=w/layer.len() as f32;
        for (i,v) in layer.iter().enumerate(){
            let off=h*v/160.;
            draw_rectangle(x+i as f32*step,y+off,step+0.6,h-off,Color::from_hex(color));
        }
    }
    label(f,"H O R I Z O N   /   2 6 . 3",x+28.,y+37.,14,Color::from_hex(0xc4b5fd));
    label(f,"MINECRAFT",x+26.,y+93.,46,FG);
    label(f,"Beyond the Core",x+28.,y+120.,17,FG);
    core_mark(x+w-124.,y+h-123.,0.70);
}
fn wordmark(f:Option<&Font>, x:f32, y:f32) {
    for (i,c) in ["A","T","O","M","I","C"].iter().enumerate(){
        label(f,c,x+i as f32*15.,y,17,FG);
    }
}
fn config()->Conf{Conf{window_title:"Atomic".into(),window_width:1100,window_height:720,window_resizable:false,high_dpi:false,..Default::default()}}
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
fn open_item(target:impl AsRef<std::ffi::OsStr>)->std::io::Result<()>{
    #[cfg(windows)]
    let mut cmd=std::process::Command::new("explorer.exe");
    #[cfg(not(windows))]
    let mut cmd=std::process::Command::new("xdg-open");
    cmd.arg(target).spawn().map(|_|())
}
fn release_check()->Result<Option<Release>,String>{
    let agent=ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).redirects(0).build();
    let response=agent.get(RELEASE_FEED).set("User-Agent","Atomic-Launcher/0.3")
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
async fn ui_font()->Option<Font>{
    let windows=std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(||PathBuf::from("C:/Windows"));
    for p in [windows.join("Fonts/segoeui.ttf"),PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")]{
        if let Ok(b)=std::fs::read(p){if let Ok(f)=load_ttf_font_from_bytes(&b){return Some(f);}}
    } None
}
fn main() {
    #[cfg(windows)]
    if self_update::boot() { return; }
    macroquad::Window::from_config(config(), run());
}
async fn run(){
    let font=ui_font().await; let f=font.as_ref();
    let mut tab=0u8;
    let mut status=String::from("Atomic 0.3 · Предпросмотр");
    let mut update=String::from("Релизы игры ещё не проверялись.");
    let mut selected:Option<Release>=None;
    let mut pending=None::<mpsc::Receiver<Result<Option<Release>,String>>>;
    #[cfg(windows)]
    let mut updater=self_update::Menu::new();
    clear_background(BG);
    label(f,"Atomic",24.,48.,28,FG);
    next_frame().await;
    #[cfg(windows)]
    self_update::mark_ready();
    loop {
        #[cfg(windows)]
        if let Some(menu)=&mut updater{
            menu.poll();
            if menu.apply(){return;}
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
        clear_background(BG);
        draw_rectangle(0.,0.,1100.,52.,RAIL);
        draw_rectangle(0.,52.,178.,638.,RAIL);
        draw_rectangle(178.,52.,1.,637.,EDGE);
        draw_rectangle(0.,51.,1100.,1.,EDGE);
        draw_rectangle(0.,690.,1100.,30.,RAIL);
        draw_rectangle(0.,690.,1100.,1.,EDGE);
        core_mark(11.,7.,0.27);
        wordmark(f,52.,32.);
        label(f,"HORIZON  /  26.3",946.,32.,14,MUTED);
        label(f,"БИБЛИОТЕКА",17.,89.,12,MUTED);
        for (i,name) in ["Главная","Обновления"].into_iter().enumerate(){
            let y=103.+i as f32*43.;
            if button(f,name,Rect::new(10.,y,158.,36.),if tab==i as u8{SURFACE}else{RAIL},true){tab=i as u8;}
            if tab==i as u8{draw_rectangle(10.,y,3.,36.,A);}
        }
        label(f,if tab==0{"БИБЛИОТЕКА / MINECRAFT"}else{"ОБНОВЛЕНИЯ"},213.,95.,16,MUTED);
        draw_rectangle(213.,118.,854.,510.,SURFACE);
        draw_rectangle_lines(213.,118.,854.,510.,1.,EDGE);
        match tab{
            0=>{
                banner(f,231.,137.,818.,238.);
                label(f,"Minecraft",244.,433.,33,FG);
                label(f,"Целевая версия: Horizon 26.3, нативный клиент Rust.",245.,465.,17,MUTED);
                label(f,"Игровой клиент ещё не подключён.",245.,497.,17,FG);
                label(f,"В этом архиве только Atomic. Вход и установка игры пока недоступны.",245.,527.,16,MUTED);
                if button(f,"Открыть обновления",Rect::new(244.,551.,209.,47.),RAIL,true){tab=1;}
            }
            1=>{
                label(f,"Обновления Atomic",244.,185.,30,FG);
                #[cfg(windows)]
                if let Some(menu)=&mut updater{
                    label(f,&menu.status,244.,224.,17,FG);
                    if button(f,"Проверить Atomic",Rect::new(244.,249.,208.,42.),ACCENT,true){menu.check();}
                }else{label(f,"Распакуйте архив и запустите файл с именем Atomic.exe.",244.,224.,17,MUTED);}
                #[cfg(not(windows))]
                label(f,"Автообновление доступно в версии для Windows.",244.,224.,17,MUTED);
                draw_rectangle(244.,326.,790.,1.,EDGE);
                label(f,"Релизы игры",244.,375.,28,FG);
                label(f,&update,244.,414.,17,FG);
                if button(f,if pending.is_some(){"Проверяем…"}else{"Проверить релизы игры"},Rect::new(244.,444.,244.,44.),ACCENT,pending.is_none()){
                    selected=None;let (tx,rx)=mpsc::channel();pending=Some(rx);update="Запрашиваем список релизов…".into();
                    std::thread::spawn(move ||{let _=tx.send(release_check());});
                }
                if let Some(r)=&selected{ if button(f,"Открыть релиз",Rect::new(501.,444.,160.,44.),RAIL,true){
                    let url=format!("https://github.com/RebelGun222/minecraft-for-rust/releases/tag/horizon-26.3-win-{}",r.build);
                    if let Err(e)=open_item(&url){status=format!("Не удалось открыть релиз: {e}");}
                }}
            }
            _=>{}
        }
        let line:String=status.chars().take(115).collect();label(f,&line,15.,711.,14,MUTED);
        next_frame().await;
    }
}

