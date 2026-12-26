#[path="panorama.rs"]
mod panorama;
use super::model::{Lang, Layout, Page, Row, Symbol, heading, screen_id};
use crate::{Fonts, area, shell_part, text};
use macroquad::prelude::*;

pub struct Theme;
impl Theme {
    const BG_TOP: Color = Color::from_hex(0x282333);
    const BG_BASE: Color = Color::from_hex(0x100e16);
    const FG: Color = Color::from_hex(0xf4f0fa);
    const MUTED: Color = Color::from_hex(0xbcb4c9);
    const FACE_TOP: Color = Color::from_hex(0x45414c);
    const FACE_BOTTOM: Color = Color::from_hex(0x393540);
    const DISABLED: Color = Color::from_hex(0x2d2a35);
    const BEVEL_TOP: Color = Color::from_hex(0x696270);
    const BEVEL_BOTTOM: Color = Color::from_hex(0x24212b);
    const FOCUS: Color = Color::from_hex(0xc4b5fd);
    const HOVER: Color = Color::from_hex(0x51485e);
    const PRESSED: Color = Color::from_hex(0x332b40);
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}
fn gradient(rect: Rect, top: Color, bottom: Color, bands: usize) {
    let h = rect.h / bands as f32;
    for i in 0..bands {
        let start = rect.y + h * i as f32;
        draw_rectangle(
            rect.x,
            start,
            rect.w,
            h + 0.6,
            mix(top, bottom, i as f32 / (bands - 1) as f32),
        );
    }
}
// One capture per real pause, shared by every nested options renderer.
thread_local! {
    static PAUSED_FRAME: std::cell::RefCell<Option<Texture2D>> = const { std::cell::RefCell::new(None) };
}
pub(super) struct PauseBackground;
impl PauseBackground {
    pub(super) fn capture() -> Self {
        // Called after the actual world draw, before Macroquad clears the next frame.
        let image = get_screen_data();
        let texture = Texture2D::from_image(&image);
        texture.set_filter(FilterMode::Linear);
        PAUSED_FRAME.with(|frame| {
            debug_assert!(frame.borrow().is_none());
            *frame.borrow_mut() = Some(texture);
        });
        Self
    }
}
impl Drop for PauseBackground {
    fn drop(&mut self) { PAUSED_FRAME.with(|frame| { frame.borrow_mut().take(); }); }
}
fn background() {
    let paused = PAUSED_FRAME.with(|frame| {
        let frame = frame.borrow();
        let Some(texture) = frame.as_ref() else { return false; };
        clear_background(BLACK);
        // Macroquad screenshot data is GL bottom-up (Image::export_png
        // flips it on disk). Render the uploaded pixels with flip_y.
        let (w,h) = (screen_width(),screen_height());
        let scale = (w / texture.width()).max(h / texture.height());
        let size = vec2(texture.width()*scale,texture.height()*scale);
        draw_texture_ex(texture,(w-size.x)*0.5,(h-size.y)*0.5,WHITE,DrawTextureParams{
            dest_size:Some(size),flip_y:true,..Default::default()
        });
        draw_rectangle(0.,0.,w,h,Color::new(0.,0.,0.,0.60));
        true
    });
    if !paused { panorama::draw(); }
}
fn size_to_fit(font: &Font, label: &str, size: f32, max: f32) -> u16 {
    let nominal = size.round().max(1.) as u16;
    let base = measure_text(label, Some(font), nominal, 1.).width.max(1.);
    let best = (nominal as f32 * (max / base).min(1.)).floor().max(1.) as u16;
    best.min(nominal)
}
fn center(font: &Font, label: &str, p: Vec2, size: f32, limit: f32, color: Color) {
    let size = size_to_fit(font, label, size, limit);
    let bounds = measure_text(label, Some(font), size, 1.);
    text(
        font,
        label,
        p.x - bounds.width / 2.,
        p.y + bounds.height * 0.48,
        size,
        color,
    );
}
fn brand_mark(layout: &Layout) {
    let p = layout.point(210., 7.);
    let s = layout.scale * 0.43;
    for (right, c) in [
        (false, Color::from_hex(0xc7c5d0)),
        (true, Color::from_hex(0x9898a8)),
    ] {
        shell_part(
            p.x,
            p.y + 2. * layout.scale,
            s,
            Color::from_hex(0x211c29),
            right,
        );
        shell_part(p.x, p.y, s, c, right);
    }
    let dim = s * 20.;
    draw_rectangle(
        p.x + 60. * s,
        p.y + 60. * s,
        dim,
        dim,
        Color::from_hex(0xa6a2b3),
    );
    draw_line(
        p.x + 60. * s,
        p.y + 60. * s,
        p.x + 80. * s,
        p.y + 60. * s,
        layout.scale,
        Theme::FG,
    );
}
fn brand(fonts: &Fonts, layout: &Layout) {
    brand_mark(layout);
    let p = layout.point(240., 87.);
    let k = layout.scale;
    let top_size = 66. * k;
    for (dy, col) in [
        (6., Color::from_hex(0x0d0b12)),
        (4., Color::from_hex(0x524a5c)),
        (2., Color::from_hex(0x8e8999)),
        (0., Color::from_hex(0xd0cdd9)),
    ] {
        center(
            &fonts.title,
            "ATOMIC",
            p + vec2(0., dy * k),
            top_size,
            326. * k,
            col,
        );
    }

}
fn symbol(icon: Symbol, p: Vec2, k: f32, color: Color) {
    let radius = 7.6 * k;
    let weight = (1.1 * k).max(0.7);
    if icon == Symbol::Language {
        draw_circle_lines(p.x, p.y, radius, weight, color);
        draw_line(p.x - radius, p.y, p.x + radius, p.y, weight, color);
        for side in [-1., 1.] {
            let mut last = p - vec2(0., radius);
            for (dx, dy) in [(3.3, -4.2), (4.1, 0.), (3.3, 4.2), (0., 7.6)] {
                let next = p + vec2(dx * side, dy) * k;
                draw_line(last.x, last.y, next.x, next.y, weight, color);
                last = next;
            }
        }
    } else if icon==Symbol::Friends {
        // Two original outlined silhouettes, no Mojang icon texture.
        draw_circle_lines(p.x-3.7*k,p.y-3.3*k,2.6*k,weight,color);
        draw_circle_lines(p.x+3.7*k,p.y-3.3*k,2.6*k,weight,color);
        for x in [p.x-3.7*k,p.x+3.7*k]{
            draw_line(x-3.2*k,p.y+4.8*k,x-2.5*k,p.y+1.0*k,weight,color);
            draw_line(x-2.5*k,p.y+1.0*k,x+2.5*k,p.y+1.0*k,weight,color);
            draw_line(x+2.5*k,p.y+1.0*k,x+3.2*k,p.y+4.8*k,weight,color);
            draw_line(x-3.2*k,p.y+4.8*k,x+3.2*k,p.y+4.8*k,weight,color);
        }
    } else {
        draw_circle_lines(p.x, p.y, radius + 0.6 * k, weight, color);
        draw_circle(p.x, p.y - 4. * k, 1.3 * k, color);
        draw_line(
            p.x - 4.8 * k,
            p.y - 1. * k,
            p.x + 4.8 * k,
            p.y - 1. * k,
            weight,
            color,
        );
        draw_line(p.x, p.y - 1. * k, p.x, p.y + 2. * k, weight, color);
        for side in [-1., 1.] {
            draw_line(
                p.x,
                p.y + 1.6 * k,
                p.x + 3. * k * side,
                p.y + 5. * k,
                weight,
                color,
            );
        }
    }
}
fn button(fonts: &Fonts, layout: &Layout, row: &Row, l: Lang, glow: bool, pressed: bool) {
    let r = layout.rect(row.place);
    let k = layout.scale;
    let edge = (k * 1.35).max(0.75);
    let usable_glow = row.enabled && (glow || row.selected);
    let (top, bottom) = match (row.enabled, usable_glow, pressed) {
        (false, _, _) => (Theme::DISABLED, Theme::BEVEL_BOTTOM),
        (_, _, true) => (Theme::PRESSED, Theme::PRESSED),
        (_, true, false) => (Theme::HOVER, Theme::FACE_BOTTOM),
        _ => (Theme::FACE_TOP, Theme::FACE_BOTTOM),
    };
    area(
        r,
        if usable_glow {
            Theme::FOCUS
        } else {
            Theme::BEVEL_BOTTOM
        },
    );
    let face = Rect::new(r.x + edge, r.y + edge, r.w - 2. * edge, r.h - 2. * edge);
    gradient(face, top, bottom, 5);
    let bright = if pressed {
        Theme::BEVEL_BOTTOM
    } else if row.enabled {
        Theme::BEVEL_TOP
    } else {
        Theme::FACE_TOP
    };
    let dark = if pressed {
        Theme::BEVEL_TOP
    } else {
        Theme::BEVEL_BOTTOM
    };
    draw_line(face.x, face.y, face.right(), face.y, edge, bright);
    draw_line(face.x, face.y, face.x, face.bottom(), edge, bright);
    draw_line(
        face.x,
        face.bottom(),
        face.right(),
        face.bottom(),
        edge,
        dark,
    );
    if row.selected{
        area(Rect::new(face.x+2.*k,face.y+3.*k,2.*k,face.h-6.*k),Theme::FOCUS);
    }
    let c = face.center() + vec2(0., if pressed { 1.5 * k } else { 0. });
    let fg = if row.enabled { Theme::FG } else { Theme::MUTED };
    if let Some(icon) = row.icon {
        symbol(icon, c, k, fg);
        return;
    }
    let label = row.visible_label(l);
    let detail = row.visible_status(l);
    if matches!(row.action,Some(super::model::Action::Named(_))){
        // A list entry uses the save's actual display name and mode, with
        // the 26.4 gray hover outline rather than a separate Play button.
        if glow && !row.selected{draw_rectangle_lines(r.x,r.y,r.w,r.h,1.2*k,Color::from_hex(0xa2a2ab));}
        let name_size=size_to_fit(&fonts.ui,label,13.8*k,r.w-18.*k);
        text(&fonts.ui,label,r.x+9.*k,c.y-1.*k,name_size,fg);
        let mode_size=size_to_fit(&fonts.ui,detail,10.4*k,r.w-18.*k);
        text(&fonts.ui,detail,r.x+9.*k,c.y+11.*k,mode_size,Theme::MUTED);
        return;
    }
    if matches!(row.action,Some(super::model::Action::WorldSearch)){
        // The actual search text is the field value. Its label is a
        // placeholder, not another control or always-visible caption.
        let value=if detail.is_empty(){label}else{detail};
        let size=size_to_fit(&fonts.ui,value,13.2*k,r.w-16.*k);
        if row.selected&&let Some(selected)=value.strip_suffix('▏'){
            let span=measure_text(selected,Some(&fonts.ui),size,1.);
            draw_rectangle(r.x+7.*k,c.y-7.*k,span.width+2.*k,14.*k,Color::from_hex(0x6a5494));
        }
        text(&fonts.ui,value,r.x+8.*k,c.y+4.5*k,size,if detail.is_empty(){Theme::MUTED}else{fg});
        return;
    }
    if detail.is_empty() {
        center(&fonts.ui, label, c, 14.2 * k, r.w - 10. * k, fg);
    } else {
        center(
            &fonts.ui,
            label,
            c - vec2(0., 6.0 * k),
            13.6 * k,
            r.w - 10. * k,
            fg,
        );
        if matches!(row.action,Some(super::model::Action::Name|super::model::Action::Seed))
            &&row.selected&&let Some(selected)=detail.strip_suffix('▏'){
            let size=size_to_fit(&fonts.ui,detail,10.4*k,r.w-10.*k);
            let width=measure_text(detail,Some(&fonts.ui),size,1.).width;
            let span=measure_text(selected,Some(&fonts.ui),size,1.);
            draw_rectangle(c.x-width/2.-k,c.y+1.8*k,span.width+2.*k,11.2*k,Color::from_hex(0x6a5494));
        }
        center(
            &fonts.ui,
            detail,
            c + vec2(0., 7.4 * k),
            10.4 * k,
            r.w - 10. * k,
            Theme::MUTED,
        );
    }
}
#[derive(Default, Clone, Copy)]
pub struct FrameState {
    pub hover: Option<usize>,
    pub focus: Option<usize>,
    pub armed: Option<usize>,
}
pub fn render(
    fonts: &Fonts,
    layout: &Layout,
    page: Page,
    lang: Lang,
    rows: &[Row],
    state: FrameState,
    note: &str,
) {
    set_default_camera();
    background();
    let k = layout.scale;
    if page == Page::Title {
        brand(fonts, layout);
    } else {
        center(
            &fonts.mono,
            "ATOMIC",
            layout.point(240., 26.),
            10. * k,
            405. * k,
            Theme::MUTED,
        );
        center(
            &fonts.title,
            heading(page).get(lang),
            layout.point(240., 52.),
            25. * k,
            420. * k,
            Theme::FG,
        );
        let (x, y) = (layout.point(36., 66.), layout.point(444., 66.));
        draw_line(x.x, x.y, y.x, y.y, k, Theme::BEVEL_TOP);
    }
    let section = |label: &str,x: f32,y: f32| {
        center(&fonts.ui,label,layout.point(x,y),12.*k,400.*k,Theme::MUTED);
    };
    match page {
        Page::WorldOptions=>{
            section(lang.text("Основные","General"),240.,80.);
            section(lang.text("Сетевая игра","Multiplayer"),240.,201.);
        }
        Page::Graphics=>{
            section(lang.text("Экран","Display"),240.,80.);
            section(lang.text("Качество","Quality"),240.,201.);
        }
        Page::Online=>{
            section(lang.text("Друзья","Friends"),240.,80.);
            section(lang.text("Серверы","Servers"),136.,201.);
            section("Realms",344.,201.);
        }
        _=>{}
    }
    for (i, r) in rows.iter().enumerate() {
        let hover = state.hover == Some(i);
        button(
            fonts,
            layout,
            r,
            lang,
            hover || state.focus == Some(i),
            hover && state.armed == Some(i),
        );
    }
    // Small standard icon buttons remain understandable even when disabled.
    let icon_tip=rows.iter().find(|r|r.icon.is_some()&&layout.rect(r.place).contains(mouse_position().into())).map(|r|{
        if r.enabled{r.visible_label(lang).to_owned()}else{format!("{} · {}",r.visible_label(lang),lang.unavailable())}
    });
    let tooltip=(!note.is_empty()).then_some(note).or(icon_tip.as_deref());
    if let Some(s) = tooltip {
        let y = if page == Page::Title { 322. } else { 338. };
        center(
            &fonts.ui,
            s,
            layout.point(240., y),
            11. * k,
            450. * k,
            Theme::MUTED,
        );
    }
    if page == Page::Title {
        let p = layout.point(20., 336.);
        text(
            &fonts.mono,
            crate::channel::TITLE,
            p.x,
            p.y,
            (10. * k).round().max(1.) as u16,
            Theme::MUTED,
        );

    }
    queue_probe(page,lang,layout,rows);
}

thread_local! {
    static PENDING_PROBE:std::cell::RefCell<Option<String>>=const{std::cell::RefCell::new(None)};
    static LAST_PROBE:std::cell::RefCell<Option<String>>=const{std::cell::RefCell::new(None)};
}
fn queue_probe(page:Page,lang:Lang,layout:&Layout,rows:&[Row]){
    if std::env::var("ATOMIC_GUI_PROBE").as_deref()!=Ok("1"){return}
    let controls:Vec<_>=rows.iter().map(|row|{
        let r=layout.rect(row.place);
        serde_json::json!({"id":row.id,"label":row.visible_label(lang),"detail":row.visible_status(lang),
            "rect":[r.x,r.y,r.w,r.h],"enabled":row.enabled,"selected":row.selected})
    }).collect();
    let snapshot=serde_json::json!({"screen":screen_id(page),"controls":controls,"language":lang.text("ru","en")}).to_string();
    PENDING_PROBE.with(|p|*p.borrow_mut()=Some(snapshot));
}
/// Observation-only: call immediately after the matching next_frame/present.
pub(super) fn publish_probe(){
    let pending=PENDING_PROBE.with(|p|p.borrow_mut().take());
    if let Some(snapshot)=pending{
        LAST_PROBE.with(|last|{
            if last.borrow().as_ref()!=Some(&snapshot){
                eprintln!("Atomic menu frame: {snapshot}");
                *last.borrow_mut()=Some(snapshot);
            }
        });
    }
}
pub(super) fn reset_probe(){
    LAST_PROBE.with(|last|*last.borrow_mut()=None);
    PENDING_PROBE.with(|last|*last.borrow_mut()=None);
}

pub fn pack_lines(fonts: &Fonts, layout: &Layout, lines: &[String; 4]) {
    let k = layout.scale;
    for (i, (y, size, col)) in [
        (153., 17., Theme::FG),
        (185., 11.4, Theme::MUTED),
        (211., 11.4, Theme::FG),
        (248., 10.4, Theme::MUTED),
    ]
    .into_iter()
    .enumerate()
    {
        let font = if i == 0 {
            &fonts.title
        } else if i == 2 {
            &fonts.mono
        } else {
            &fonts.ui
        };
        center(
            font,
            &lines[i],
            layout.point(240., y),
            size * k,
            410. * k,
            col,
        );
    }
}

/// Static list feedback/scroll position; not synthetic disabled buttons and
/// not a separate pointer target. Actual scrolling follows the list wheel.
pub(super) fn solo_list_status(fonts:&Fonts,layout:&Layout,l:Lang,start:usize,matching:usize){
    let k=layout.scale;
    if matching==0{
        center(&fonts.ui,l.text("Ничего не найдено","No matching worlds"),layout.point(240.,178.),13.*k,370.*k,Theme::MUTED);
        return;
    }
    let visible=super::model::NAMED_PAGE;
    if matching>visible{
        let bar=layout.rect(Rect::new(436.,110.,4.,136.));
        draw_rectangle(bar.x,bar.y,bar.w,bar.h,Theme::BEVEL_BOTTOM);
        let size=bar.h*visible as f32/matching as f32;
        let y=bar.y+(bar.h-size)*start as f32/(matching-visible) as f32;
        draw_rectangle(bar.x,y,bar.w,size.max(4.*k),Theme::MUTED);
    }
}
/// Confirmation's question, selected real name and truthful Atomic retention
/// policy are plain text. Only Delete and Cancel are interactive controls.
pub(super) fn delete_text(fonts:&Fonts,layout:&Layout,l:Lang,name:&str){
    let k=layout.scale;
    for (y,line,sz) in [
        (123.,l.text("Вы действительно хотите удалить этот мир?","Are you sure you want to delete this world?"),17.),
        (158.,name,17.),
        (203.,l.text("Мир исчезнет из списка.","The world will be removed from the list."),12.),
        (224.,l.text("Файлы сохранены для восстановления.","Files are retained for recovery."),12.),
    ]{
        center(&fonts.ui,line,layout.point(240.,y),sz*k,410.*k,Theme::FG);
    }
}
