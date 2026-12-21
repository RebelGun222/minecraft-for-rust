#![cfg_attr(target_os="windows",windows_subsystem="windows")]
mod official;
mod updates;
use macroquad::prelude::*;
use std::sync::mpsc;

enum DownloadEvent {
    Progress(official::DownloadProgress),
    Complete(anyhow::Result<official::PortableReady>),
}

const BG:Color=Color::from_hex(0x141318);
const RAIL:Color=Color::from_hex(0x18161e);
const PANEL:Color=Color::from_hex(0x1e1c25);
const LINE:Color=Color::from_hex(0x312c3b);
const SELECT:Color=Color::from_hex(0x302741);
const ACCENT:Color=Color::from_hex(0xa48cf2);
const PALE:Color=Color::from_hex(0xc4b5fd);
const CORE:Color=Color::from_hex(0x8063ce);
const TEXT:Color=Color::from_hex(0xf1edf9);
const MUTED:Color=Color::from_hex(0xaaa2b8);
const FONT:&[u8]=include_bytes!("../assets/Inter-Regular.ttf");
const LICENSE:&str=include_str!("../assets/Inter-OFL.txt");
const W:f32=1100.;
const H:f32=720.;

fn draw(f:&Font,s:&str,x:f32,y:f32,size:u16,c:Color){
    draw_text_ex(s,x,y,TextParams{font:Some(f),font_size:size,color:c,..Default::default()});
}
fn fill(r:Rect,c:Color){draw_rectangle(r.x,r.y,r.w,r.h,c);}
fn button(f:&Font,label:&str,r:Rect,primary:bool,enabled:bool)->bool {
    let (x,y)=mouse_position();
    let hot=enabled&&r.contains(vec2(x,y));
    fill(r,if primary&&enabled{ACCENT}else if hot{SELECT}else{PANEL});
    draw_rectangle_lines(r.x,r.y,r.w,r.h,1.,if hot{ACCENT}else{LINE});
    draw(f,label,r.x+13.,r.y+r.h/2.+5.,15,if primary&&enabled{BG}else if enabled{TEXT}else{MUTED});
    hot&&is_mouse_button_pressed(MouseButton::Left)
}
fn wrap(f:&Font,text:&str,width:f32)->Vec<String>{
    let mut list=Vec::new();
    let mut row=String::new();
    for token in text.split_whitespace(){
        let next=if row.is_empty(){token.to_string()}else{format!("{row} {token}")};
        if !row.is_empty()&&measure_text(&next,Some(f),16,1.).width>width{
            list.push(std::mem::take(&mut row));row=token.into();
        }else{row=next;}
    }
    if !row.is_empty(){list.push(row);}
    list
}
fn shell(x:f32,y:f32,s:f32,c:Color,right:bool) {
    let p=|a:f32,b:f32|vec2(x+a*s,y+b*s);
    let polygon=if right{[(116.,116.),(48.,116.),(72.,92.),(92.,92.),(92.,72.),(116.,48.)]}
        else{[(24.,24.),(116.,24.),(92.,48.),(48.,48.),(48.,92.),(24.,116.)]};
    for &(a,b) in &[(1,2),(2,3),(3,4),(4,5)]{
        draw_triangle(p(polygon[0].0,polygon[0].1),p(polygon[a].0,polygon[a].1),p(polygon[b].0,polygon[b].1),c);
    }
}
fn mark(x:f32,y:f32,s:f32) {
    shell(x,y,s,ACCENT,false);shell(x,y,s,PALE,true);
    draw_rectangle(x+60.*s,y+60.*s,20.*s,20.*s,CORE);
}
fn config()->Conf{
    Conf{window_title:"Atomic Core · VoxelCraft 1.11.0".into(),
         window_width:W as i32,window_height:H as i32,window_resizable:false,
         high_dpi:false,..Default::default()}
}
fn main(){
    if std::env::args_os().len()!=1 {std::process::exit(2);}
    macroquad::Window::from_config(config(),run());
}

async fn run(){
    prevent_quit();
    let f=load_ttf_font_from_bytes(FONT).expect("Bundled Inter font");
    let profile=official::Profile::current();
    let mut game:Option<official::Playing>=None;
    let mut download:Option<mpsc::Receiver<DownloadEvent>>=None;
    let mut status=match &profile {
        Ok(p) if p.game_path().is_file()=>"Нажми «Играть». Atomic проверит версию и откроет главное меню.".into(),
        Ok(_)=>"Нажми «Скачать VoxelCraft». Отдельный установщик не нужен.".into(),
        Err(e)=>format!("{e:#}"),
    };
    let mut updates=updates::Updates::new();
    let mut licenses=false;
    let mut scroll=0usize;
    loop{
        updates.poll();
        if let Some(p)=game.as_mut() {
            match p.poll() {
                Ok(Some(message)) => { game = None; status = message; },
                Ok(None) => (),
                Err(e) => status = format!("Не удалось получить состояние игры: {e}"),
            }
        }
        let mut finish = None;
        if let Some(rx) = &download {
            loop {
                use official::DownloadProgress::*;
                match rx.try_recv() {
                    Ok(DownloadEvent::Progress(Fetch {tool, bytes, total})) => {
                        let name = if tool { "распаковщик" } else { "официальную игру" };
                        status = format!("Скачиваем {name}: {:.1} из {:.1} МиБ.",
                            bytes as f64/1048576., total as f64/1048576.);
                    }
                    Ok(DownloadEvent::Progress(Verify)) => status = "Сверяем контрольные суммы файлов…".into(),
                    Ok(DownloadEvent::Progress(Extract)) => status = "Распаковываем игру. Установщик не запускается.".into(),
                    Ok(DownloadEvent::Progress(Commit)) => status = "Проверили файлы. Подготавливаем папку игры…".into(),
                    Ok(DownloadEvent::Complete(result)) => { finish = Some(result); break; }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        finish = Some(Err(anyhow::anyhow!("Загрузка прервалась.")));
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
        }
        if let Some(result) = finish {
            use official::PortableReady::*;
            download = None;
            status = match result {
                Ok(Existing) => "Файлы уже на месте и проверены. Можно играть без сети.".into(),
                Ok(Downloaded) => "VoxelCraft скачан и проверен. Нажми «Играть».".into(),
                Ok(Repaired) => "Файлы восстановлены, прежняя папка сохранена. Нажми «Играть».".into(),
                Err(e) => format!("{e:#} Попробуй ещё раз."),
            };
        }
        if is_quit_requested(){
            if game.is_some(){status="Сначала выйди из игры, чтобы мир успел сохраниться.".into();}
            else if download.is_some(){status="Дождись завершения загрузки и проверки файлов.".into();}
            else{return;}
        }
        clear_background(BG);
        fill(Rect::new(0.,0.,W,52.),RAIL);
        fill(Rect::new(0.,52.,196.,638.),RAIL);
        fill(Rect::new(0.,690.,W,30.),RAIL);
        draw_line(196.,52.,196.,690.,1.,LINE);
        for y in [52.,690.] {draw_line(0.,y,W,y,1.,LINE);}
        mark(16.,7.,0.27);
        draw(&f,"A T O M I C    / CORE",61.,33.,18,TEXT);
        draw(&f,concat!("ATOMIC / PREVIEW ",env!("CARGO_PKG_VERSION")),14.,709.,12,MUTED);
        if button(&f,"Главная",Rect::new(10.,110.,175.,40.),false,true){licenses=false;}
        if button(&f,"Лицензии",Rect::new(10.,157.,175.,40.),false,true){licenses=true;}
        if is_key_pressed(KeyCode::Escape){licenses=false;}
        if licenses {
            draw(&f,"Лицензии",224.,136.,34,TEXT);
            let rows=["Atomic: LGPL-3.0-or-later.",
                "VoxelCraft 1.11.0: Brendan Hallas, MIT OR Apache-2.0.",
                "Игра и инструмент распаковки не входят в Atomic.exe.",
                "Распаковщик: innoextract 1.13.0, Daniel Scharrer и fork CrazyMax (zlib).",
                "Источник: github.com/crazy-max/innoextract/releases/tag/v1.13.0",
                "Сайт релиза: github.com/BrendanH18/VoxelCraft/releases/tag/1.11",""]
                .into_iter().chain(LICENSE.lines()).collect::<Vec<_>>();
            if is_key_pressed(KeyCode::Down)||mouse_wheel().1<0.{scroll=(scroll+3).min(rows.len().saturating_sub(1));}
            if is_key_pressed(KeyCode::Up)||mouse_wheel().1>0.{scroll=scroll.saturating_sub(3);}
            for (i,line) in rows.iter().skip(scroll).take(25).enumerate(){
                draw(&f,line,224.,172.+18.*i as f32,13,MUTED);
            }
        } else {
            draw(&f,"БИБЛИОТЕКА / ATOMIC",224.,85.,13,MUTED);
            draw(&f,"Главная",224.,136.,34,TEXT);
            fill(Rect::new(224.,184.,848.,186.),Color::from_hex(0x231e2f));
            mark(878.,195.,1.15);
            draw(&f,"ОФИЦИАЛЬНЫЙ VOXELCRAFT / WINDOWS X64",246.,222.,13,ACCENT);
            draw(&f,"ATOMIC + VOXELCRAFT",246.,272.,37,TEXT);
            draw(&f,"Официальная игра 1.11.0 · отдельный профиль",246.,301.,17,MUTED);
            let ready=game.is_none()&&download.is_none()&&profile.is_ok();
            let label=if game.is_some(){"Игра запущена"}else{"Играть"};
            if button(&f,label,Rect::new(246.,315.,165.,42.),true,ready)||(ready&&is_key_pressed(KeyCode::Enter)){
                if let Ok(p)=&profile {
                    match p.play(){
                        Ok(child)=>{game=Some(child);status="Запущена официальная игра VoxelCraft 1.11.0.".into();}
                        Err(e)=>status=format!("{e:#}"),
                    }
                }
            }
            if button(&f,"Открыть папку игры",Rect::new(427.,315.,205.,42.),false,profile.is_ok()) {
                if let Ok(p)=&profile {
                    status=match p.open_folder(){
                        Ok(_)=>"Открывается отдельная папка игровых сохранений Atomic.".into(),
                        Err(e)=>format!("{e:#}"),
                    };
                }
            }
            if button(&f,"Проверить обновления",Rect::new(648.,315.,230.,42.),false,updates.ready()){
                updates.check();
            }
            let fetch_label=if download.is_some(){ "Подготавливаем игру…" }
                else if profile.as_ref().is_ok_and(official::Profile::has_runtime){ "Проверить файлы VoxelCraft" }
                else { "Скачать VoxelCraft 1.11.0" };
            if button(&f,fetch_label,Rect::new(224.,408.,288.,42.),false,ready){
                if let Ok(p)=&profile{
                    let p=p.clone();
                    let(tx,rx)=mpsc::channel();
                    std::thread::spawn(move||{
                        let result=official::download_portable(p, |stage| { let _=tx.send(DownloadEvent::Progress(stage)); });
                        let _=tx.send(DownloadEvent::Complete(result));
                    });
                    download=Some(rx);
                    status="Проверяем файлы VoxelCraft…".into();
                }
            }
            if button(&f,"Указать voxelcraft.exe",Rect::new(532.,408.,235.,42.),false,ready){
                if let Ok(p)=&profile{
                    status=match official::choose_game(){
                        Ok(Some(exe))=>match p.select(exe){
                            Ok(())=>"Официальный VoxelCraft 1.11.0 найден. Можно играть.".into(),
                            Err(e)=>format!("{e:#}"),
                        },
                        Ok(None)=>"Выбор установки отменён.".into(),
                        Err(e)=>format!("{e:#}"),
                    };
                }
            }
            if button(&f,"Журнал запуска",Rect::new(787.,408.,244.,42.),false,profile.is_ok()) {
                if let Ok(p)=&profile {
                    status = match p.open_launch_report() {
                        Ok(_) => "Открывается локальный atomic-last-launch.log.".into(),
                        Err(e) => format!("{e:#}"),
                    };
                }
            }
            for(i,line)in wrap(&f,&status,848.).iter().take(3).enumerate(){
                draw(&f,line,224.,503.+22.*i as f32,16,TEXT);
            }
            for(i,line)in wrap(&f,&updates.status,848.).iter().take(2).enumerate(){
                draw(&f,line,224.,580.+22.*i as f32,16,MUTED);
            }
            draw(&f,"Запуск игры не меняет обычную установку VoxelCraft и старые миры.",224.,644.,15,MUTED);
        }
        next_frame().await;
    }
}
