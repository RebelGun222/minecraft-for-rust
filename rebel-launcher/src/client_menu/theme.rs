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
        let y = if page == Page::Title { 310. } else { 338. };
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
            concat!("ATOMIC ", env!("CARGO_PKG_VERSION")),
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
