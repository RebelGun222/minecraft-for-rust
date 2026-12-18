#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod self_update;
use macroquad::prelude::*;
use rebel_launcher::{parse_feed, Release, RELEASE_FEED};
use std::{collections::VecDeque, io::Read, sync::mpsc, time::Duration};

const BG: Color = Color::from_hex(0x191820);
const RAIL: Color = Color::from_hex(0x141318);
const PANEL: Color = Color::from_hex(0x211f29);
const LINE: Color = Color::from_hex(0x353141);
const SELECT: Color = Color::from_hex(0x312747);
const A: Color = Color::from_hex(0xa48cf2);
const PALE: Color = Color::from_hex(0xc4b5fd);
const CORE: Color = Color::from_hex(0x8063ce);
const FG: Color = Color::from_hex(0xf1edf9);
const MUTED: Color = Color::from_hex(0xaaa2b8);

const WIDTH: f32 = 1100.;
const HEIGHT: f32 = 720.;
const RAIL_W: f32 = 52.;
const TOP: f32 = 48.;
const FOOT: f32 = 676.;
const X: f32 = 84.;
const W: f32 = 984.;
const INTER_OFL:&str=include_str!("../assets/fonts/Inter-OFL.txt");
const MONO_OFL:&str=include_str!("../assets/fonts/JetBrainsMono-OFL.txt");
const UPDATE_BUTTON: Rect = Rect::new(879., 683., 189., 29.);

#[derive(Clone, Copy, PartialEq)]
enum Page { Home, Updates, Log, Licenses }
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
fn button(f: &Font, s: &str, r: Rect, active: bool) -> bool {
    let hover=active&&hovering(r);
    area(r,if hover { SELECT } else { PANEL }); border(r);
    if hover {draw_rectangle(r.x,r.y,r.w,1.,A);}
    let m=measure_text(s,Some(f),13,1.);
    text(f,s,r.x+(r.w-m.width)/2.,r.y+r.h/2.+4.7,13,if active{FG}else{MUTED});
    hover && is_mouse_button_pressed(MouseButton::Left)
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
fn nav(f: &Fonts, page: &mut Page) {
    for (i,(target,name)) in [(Page::Home,"Библиотека"),(Page::Updates,"Обновления"),(Page::Log,"Журнал")].into_iter().enumerate(){
        let y=68.+i as f32*46.;
        let r=Rect::new(6.,y,40.,40.);
        let hover=hovering(r);
        if *page==target||hover { area(r,SELECT); }
        if *page==target {draw_rectangle(0.,y,2.,40.,A);}
        let c=if *page==target||hover {PALE}else{MUTED};
        let cx=26.;let cy=y+20.;
        match target {
            Page::Home=>{
                for dy in [-8.,2.] {for dx in [-8.,2.] {draw_rectangle_lines(cx+dx,cy+dy,6.,6.,1.2,c);}}
            }
            Page::Updates=>{
                draw_line(cx,cy-8.,cx,cy+3.,1.4,c);
                draw_line(cx-4.,cy-1.,cx,cy+3.,1.4,c);draw_line(cx+4.,cy-1.,cx,cy+3.,1.4,c);
                draw_line(cx-7.,cy+8.,cx+7.,cy+8.,1.4,c);
            }
            Page::Log|Page::Licenses=>{
                draw_rectangle_lines(cx-7.,cy-8.,14.,16.,1.2,c);
                for dy in [-3.,1.,5.] {draw_line(cx-4.,cy+dy,cx+4.,cy+dy,1.1,c);}
            }
        }
        if hover {
            if is_mouse_button_pressed(MouseButton::Left){*page=target;}
            else {
                let width=measure_text(name,Some(&f.ui),13,1.).width+20.;
                area(Rect::new(54.,y+7.,width,26.),RAIL);
                text(&f.ui,name,63.,y+25.,13,FG);
            }
        }
    }
}
fn banner(f:&Fonts) {
    let r=Rect::new(X,106.,W,358.);
    let sky0=Color::from_hex(0x211b37);let sky1=Color::from_hex(0x6e5a93);
    for i in 0..358{
        let t=i as f32/r.h;
        area(Rect::new(r.x,r.y+i as f32,r.w,1.),Color::new(
            sky0.r+(sky1.r-sky0.r)*t,sky0.g+(sky1.g-sky0.g)*t,sky0.b+(sky1.b-sky0.b)*t,1.));
    }
    let px=|x:f32|x*r.w/440.;let py=|y:f32|y*r.h/160.;
    area(Rect::new(r.x+px(320.),r.y+py(24.),px(32.),py(32.)),Color::new(0.769,0.710,0.992,0.65));
    let far=[(0.,115.),(30.,90.),(65.,65.),(100.,95.),(135.,110.),(175.,80.),(210.,55.),(240.,80.),(280.,105.),(315.,75.),(350.,90.),(390.,65.),(440.,65.)];
    let near=[(0.,125.),(50.,108.),(100.,130.),(160.,112.),(220.,133.),(270.,115.),(310.,140.),(365.,108.),(405.,128.),(440.,128.)];
    for (layer,c) in [(&far[..],0x39314d),(&near[..],0x242033)] {
        for pair in layer.windows(2) {
            let (x,y)=pair[0];let end=pair[1].0;
            area(Rect::new(r.x+px(x),r.y+py(y),px(end-x)+0.35,r.h-py(y)),Color::from_hex(c));
        }
    }
    area(Rect::new(r.x,r.y+py(148.),r.w,py(12.)),BG);
    border(r);
    tracked(&f.mono,"HORIZON  /  RUST",r.x+38.,r.y+69.,16,PALE,2.2);
    text(&f.title,"MINECRAFT",r.x+36.,r.y+137.,56,FG);
    text(&f.ui,"Твой мир. Твои правила.",r.x+39.,r.y+177.,22,PALE);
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
    let response=agent.get(RELEASE_FEED).set("User-Agent","Atomic-Launcher/0.4")
        .set("Accept","application/vnd.github+json").call().map_err(|e| match e {
            ureq::Error::Status(403 | 429, _) => "GitHub отклонил запрос. Попробуйте позже.".to_owned(),
            ureq::Error::Status(code, _) => format!("GitHub вернул HTTP {code}."),
            ureq::Error::Transport(_) => "Нет связи с GitHub. Проверьте сеть.".to_owned(),
        })?;
    let mut raw=Vec::new();
    response.into_reader().take(512*1024+1).read_to_end(&mut raw).map_err(|e|e.to_string())?;
    parse_feed(&raw,0).map_err(|e|format!("Некорректный ответ GitHub: {e:?}"))
}
type Check = mpsc::Receiver<Result<Option<Release>,String>>;
fn event(log:&mut VecDeque<String>, msg:String) {
    if log.len()>=12 {log.pop_front();}
    log.push_back(msg);
}
fn start_check(pending:&mut Option<Check>, status:&mut String, log:&mut VecDeque<String>) {
    if pending.is_some(){return}
    let (tx,rx)=mpsc::channel();
    *pending=Some(rx);*status="Проверяем релизы игры…".into();
    event(log,status.clone());
    std::thread::spawn(move || {let _=tx.send(release_check());});
}
fn main(){
    #[cfg(windows)]
    if self_update::boot(){return;}
    macroquad::Window::from_config(config(),run());
}
async fn run(){
    let f=Fonts::load();
    let mut page=Page::Home;
    let mut update="Релизы игры ещё не проверялись.".to_owned();
    let mut selected:Option<Release>=None;
    let mut pending:Option<Check>=None;
    let mut log=VecDeque::new();
    let mut license_scroll=0usize;
    let license_lines:Vec<&str>=INTER_OFL.lines().chain(std::iter::once("")).chain(MONO_OFL.lines()).collect();
    event(&mut log,"Atomic 0.4 запущен".to_owned());
    #[cfg(windows)]
    let mut updater=self_update::Menu::new();
    #[cfg(windows)]
    let mut last_updater=String::new();

    let t0=get_time();
    while get_time()-t0<0.28 {
        let t=((get_time()-t0)/0.28) as f32;
        clear_background(RAIL);
        core_mark(494.,248.,0.8,(t*std::f32::consts::PI).sin()*8.);
        tracked(&f.title,"ATOMIC",492.,398.,20,FG,6.);
        next_frame().await;
    }

    #[cfg(windows)]
    let mut mark_first_frame=true;
    loop {
        #[cfg(windows)]
        if let Some(menu)=&mut updater {
            menu.poll();
            if menu.status!=last_updater {
                last_updater=menu.status.clone();
                event(&mut log,last_updater.clone());
            }
            if menu.apply(){return;}
        }
        if let Some(rx)=&pending {
            match rx.try_recv() {
                Ok(result)=>{
                    pending=None;
                    match result{
                        Ok(Some(r))=>{update=format!("Найден игровой релиз №{}.",r.build);selected=Some(r);}
                        Ok(None)=>{update="Подходящих новых релизов 26.3 нет.".into();selected=None;}
                        Err(e)=>{update=e;selected=None;}
                    }
                    event(&mut log,update.clone());
                }
                Err(mpsc::TryRecvError::Disconnected)=>{
                    pending=None;update="Проверка прервалась.".into();event(&mut log,update.clone());
                }
                Err(mpsc::TryRecvError::Empty)=>{}
            }
        }

        clear_background(BG);
        area(Rect::new(0.,0.,WIDTH,TOP),RAIL);
        area(Rect::new(0.,TOP,RAIL_W,FOOT-TOP),RAIL);
        area(Rect::new(0.,FOOT,WIDTH,HEIGHT-FOOT),RAIL);
        draw_line(0.,TOP,WIDTH,TOP,1.,LINE);
        draw_line(RAIL_W,TOP,RAIL_W,FOOT,1.,LINE);
        draw_line(0.,FOOT,WIDTH,FOOT,1.,LINE);
        core_mark(10.,8.,0.228,0.);
        tracked(&f.title,"ATOMIC",53.,31.,16,FG,3.4);
        text(&f.mono,"WINDOWS  /  x64",938.,30.,12,MUTED);

        let check_global=button(&f.ui,"Проверить обновления",UPDATE_BUTTON,true)||is_key_pressed(KeyCode::F5);
        if check_global {
            page=Page::Updates;
            #[cfg(windows)]
            if let Some(menu)=&mut updater {menu.check();}
            #[cfg(not(windows))]
            start_check(&mut pending,&mut update,&mut log);
        }
        if button(&f.ui,"Открыть журнал",Rect::new(721.,683.,145.,29.),true){page=Page::Log;}
        draw_rectangle(17.,696.,5.,5.,A);
        text(&f.mono,"Atomic 0.4",31.,703.,12,FG);
        let last=log.back().map(String::as_str).unwrap_or("");
        let status:String=last.chars().take(77).collect();
        text(&f.ui,&status,139.,703.,12,MUTED);

        let where_=match page{Page::Home=>"БИБЛИОТЕКА / MINECRAFT",Page::Updates=>"ATOMIC / ОБНОВЛЕНИЯ",Page::Log=>"ATOMIC / ЖУРНАЛ",Page::Licenses=>"ATOMIC / ЛИЦЕНЗИИ"};
        tracked(&f.mono,where_,X,83.,12,MUTED,0.8);
        match page {
            Page::Home=>{
                banner(&f);
                text(&f.title,"Minecraft",X,500.,30,FG);
                text(&f.ui,"Основной профиль",X,526.,14,MUTED);
                let state=Rect::new(799.,475.,269.,51.);
                area(state,RAIL);border(state);
                tracked(&f.mono,"КЛИЕНТ НЕ ПОДКЛЮЧЁН",817.,506.,13,MUTED,0.6);
                draw_line(X,550.,X+W,550.,1.,LINE);
                for (i,(k,v)) in [("ВЕРСИЯ ИГРЫ","26.3"),("СБОРКА","Horizon"),("СРЕДА ВЫПОЛНЕНИЯ","Rust"),("ВЫДЕЛЕННАЯ ПАМЯТЬ","Не настроена")].into_iter().enumerate(){
                    let x=X+i as f32*246.;
                    if i>0 { draw_line(x-14.,571.,x-14.,633.,1.,LINE); }
                    tracked(&f.mono,k,x,590.,12,MUTED,0.65);
                    text(&f.title,v,x,621.,20,FG);
                }
            }
            Page::Updates=>{
                text(&f.title,"Обновления",X,131.,32,FG);
                let r=Rect::new(X,157.,W,145.);area(r,PANEL);border(r);
                text(&f.title,"Atomic",X+22.,195.,21,FG);
                #[cfg(windows)]
                {
                    let state=updater.as_ref().map(|m|m.status.as_str()).unwrap_or("Запустите файл с исходным именем Atomic.exe.");
                    text(&f.ui,state,X+22.,229.,15,MUTED);
                    if let Some(menu)=&mut updater{
                        if button(&f.ui,"Проверить Atomic",Rect::new(X+22.,248.,170.,32.),true){menu.check();}
                    }
                }
                #[cfg(not(windows))]
                text(&f.ui,"Самообновление доступно в версии Windows.",X+22.,229.,15,MUTED);
                let r=Rect::new(X,330.,W,153.);area(r,PANEL);border(r);
                text(&f.title,"Релизы игры",X+22.,368.,21,FG);
                text(&f.ui,&update,X+22.,402.,15,MUTED);
                if button(&f.ui,if pending.is_some(){"Проверяем…"}else{"Проверить релизы игры"},Rect::new(X+22.,424.,181.,32.),pending.is_none()){
                    selected=None;start_check(&mut pending,&mut update,&mut log);
                }
                if let Some(r)=&selected {
                    if button(&f.ui,"Открыть релиз",Rect::new(X+214.,424.,131.,32.),true) {
                        let url=format!("https://github.com/RebelGun222/minecraft-for-rust/releases/tag/horizon-26.3-win-{}",r.build);
                        if open_item(&url).is_err(){event(&mut log,"Не удалось открыть страницу релиза.".into());}
                    }
                }
            }
            Page::Log=>{
                text(&f.title,"Журнал",X,131.,32,FG);
                if button(&f.ui,"Лицензии",Rect::new(927.,106.,141.,31.),true){page=Page::Licenses;}
                
                let r=Rect::new(X,158.,W,468.);area(r,RAIL);border(r);
                tracked(&f.mono,"СОБЫТИЯ ЭТОГО ЗАПУСКА",X+22.,192.,12,MUTED,0.6);
                draw_line(X+20.,209.,X+W-20.,209.,1.,LINE);
                for (i,entry) in log.iter().enumerate(){
                    text(&f.mono,&format!("{:02}",i+1),X+22.,239.+i as f32*26.,13,A);
                    text(&f.mono,entry,X+60.,239.+i as f32*26.,13,FG);
                }
            }
            Page::Licenses=>{
                text(&f.title,"Лицензии",X,131.,32,FG);
                if button(&f.ui,"Исходный код",Rect::new(903.,106.,165.,31.),true){
                    if open_item("https://github.com/RebelGun222/minecraft-for-rust/tree/port/horizon-26.3/rebel-launcher").is_err(){
                        event(&mut log,"Не удалось открыть исходный код.".into());
                    }
                }
                let r=Rect::new(X,158.,W,468.);area(r,RAIL);border(r);
                let dy=mouse_wheel().1;
                if dy>0. {license_scroll=license_scroll.saturating_sub(3);}
                if dy<0. {license_scroll=(license_scroll+3).min(license_lines.len().saturating_sub(25));}
                for (i,line) in license_lines.iter().skip(license_scroll).take(25).enumerate(){
                    text(&f.mono,line,X+22.,187.+16.*i as f32,12,FG);
                }
                text(&f.mono,"Прокрутка колёсиком",X,653.,12,MUTED);
            }
        }
        nav(&f,&mut page);
        next_frame().await;
        #[cfg(windows)]
        if mark_first_frame{
            self_update::mark_ready();
            mark_first_frame=false;
        }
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
