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
    if let Some(value)=row.fov_value {
        let handle_x=super::model::fov_handle_x264(r,k,value);
        area(Rect::new(handle_x-3.*k,r.y+2.*k,6.*k,r.h-4.*k),if glow||pressed{Theme::FOCUS}else{Theme::BEVEL_TOP});
        center(&fonts.ui,&format!("{}: {}",label,detail),c,13.4*k,r.w-10.*k,fg);return;
    }
    if matches!(row.action,Some(super::model::Action::KeyChange(_))){
        let label_x=layout.point(45.,0.).x;
        let caption_size=size_to_fit(&fonts.ui,label,12.8*k,224.*k);
        text(&fonts.ui,label,label_x,c.y+4.2*k,caption_size,Theme::FG);
        let warning=detail.starts_with("[ ");
        center(&fonts.ui,detail,c,12.*k,r.w-8.*k,if warning{Color::from_hex(0xffcf50)}else{fg});
        return;
    }
    if matches!(row.action,Some(super::model::Action::Named(_))){
        // A list entry uses the save's actual display name and mode, with
        // the 26.4 gray hover outline rather than a separate Play button.
        if glow && !row.selected{draw_rectangle_lines(r.x,r.y,r.w,r.h,1.2*k,Color::from_hex(0xa2a2ab));}
        #[cfg(feature="candidate-world-rows264")]
        if let Some((folder_date,mode_format))=detail.split_once('\n') {
            for (s,y,h,col) in [(label,-5.7,10.8,fg),(folder_date,3.8,9.0,Theme::MUTED),(mode_format,12.7,9.0,Theme::MUTED)]{
                let size=size_to_fit(&fonts.ui,s,h*k,r.w-18.*k);
                text(&fonts.ui,s,r.x+9.*k,c.y+y*k,size,col);
            }
            return;
        }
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
// Hover must include disabled icons, independently of the actionable
// hit-test. Keyboard tooltips follow actual enabled focus; unavailable
// Friends does not become an additional focus stop or action.
pub(super) struct IconTooltip<'a> {
    pub id: &'a str,
    pub anchor: Rect,
    pub label: &'a str,
    pub detail: Option<&'static str>,
    pub trigger: &'static str,
}
pub(super) fn icon_tooltip<'a>(
    rows: &'a [Row], layout: &Layout, mouse: Vec2, focus: Option<usize>, lang: Lang,
) -> Option<IconTooltip<'a>> {
    let hovered = rows.iter().find(|r| r.icon.is_some() && layout.rect(r.place).contains(mouse));
    let (row,trigger) = if let Some(row) = hovered {
        (row,"hover")
    } else {
        (focus.and_then(|i| rows.get(i)).filter(|r| r.enabled && r.icon.is_some())?,"focus")
    };
    Some(IconTooltip {
        id: &row.id,
        anchor: layout.rect(row.place),
        label: row.visible_label(lang),
        detail: (!row.enabled).then(||lang.text("Недоступно в этой сборке","Unavailable in this build")),
        trigger,
    })
}

// Anchor the transient popup beside its icon (not a permanent second
// caption or separate hit target). At the screen edge try the other side,
// then below, and clamp the measured text panel inside the real viewport.
fn tooltip_rect(anchor: Rect, dimensions: Vec2, screen: Vec2, k: f32) -> Rect {
    let gap = 6. * k;
    let margin = (3. * k).min(screen.x.min(screen.y) / 4.);
    let size = dimensions.min(screen - Vec2::splat(2. * margin));
    let right = anchor.right() + gap;
    let left = anchor.x - gap - size.x;
    let (x, y) = if right + size.x <= screen.x - margin {
        (right, anchor.center().y - size.y / 2.)
    } else if left >= margin {
        (left, anchor.center().y - size.y / 2.)
    } else {
        (anchor.center().x - size.x / 2., anchor.bottom() + gap)
    };
    let x = x.clamp(margin, (screen.x - margin - size.x).max(margin));
    let y = y.clamp(margin, (screen.y - margin - size.y).max(margin));
    // Snap the actual panel to whole framebuffer pixels. A fractional
    // rectangle-lines stroke can fall between pixel centers on either side.
    let left = x.floor();
    let top = y.floor();
    let right = (x + size.x).ceil().min(screen.x.floor());
    let bottom = (y + size.y).ceil().min(screen.y.floor());
    Rect::new(left, top, right-left, bottom-top)
}
fn draw_icon_tooltip(font: &Font, layout: &Layout, tip: &IconTooltip<'_>) -> Rect {
    let k = layout.scale;
    let screen = vec2(screen_width(), screen_height());
    let padding = 6. * k;
    let gap = 3. * k;
    let max_width = (screen.x - 18. * k).max(1.);
    let size = size_to_fit(font, tip.label, 12. * k, max_width);
    let bounds = measure_text(tip.label, Some(font), size, 1.);
    let secondary = tip.detail.map(|label| {
        let size = size_to_fit(font,label,10.5*k,max_width);
        (label,size,measure_text(label,Some(font),size,1.))
    });
    let width = secondary.as_ref().map_or(bounds.width, |(_,_,b)| b.width.max(bounds.width));
    let height = bounds.height + secondary.as_ref().map_or(0., |(_,_,b)|gap+b.height);
    let r = tooltip_rect(tip.anchor,vec2(width+2.*padding,height+2.*padding),screen,k);
    // Solid outer rectangle and opaque, inset fill: all four sides have
    // a genuine whole-pixel minimum width, independently of GL rasterization.
    let border = k.round().max(1.).min(r.w.min(r.h) / 2.);
    draw_rectangle(r.x, r.y, r.w, r.h, Theme::BEVEL_TOP);
    draw_rectangle(r.x+border, r.y+border, r.w-2.*border, r.h-2.*border,
        Color::from_rgba(20, 17, 27, 255));
    let limit=(r.w-2.*padding).max(1.);
    if let Some((label,detail_size,detail_bounds))=secondary {
        center(font,tip.label,vec2(r.center().x,r.y+padding+bounds.height/2.),size as f32,limit,Theme::FG);
        center(font,label,vec2(r.center().x,r.bottom()-padding-detail_bounds.height/2.),detail_size as f32,limit,Theme::MUTED);
    } else {
        center(font,tip.label,r.center(),size as f32,limit,Theme::FG);
    }
    // Return the same rectangle used by the actual draw, not a guessed
    // independently computed automation target.
    r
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
    // Status messages are separate from the actual transient icon tooltip.
    if !note.is_empty() {
        let y = if page == Page::Title { 322. } else { 338. };
        center(
            &fonts.ui,
            note,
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
    let tip=icon_tooltip(rows,layout,mouse_position().into(),state.focus,lang);
    let drawn_rect=tip.as_ref().map(|tip|draw_icon_tooltip(&fonts.ui,layout,tip));
    queue_probe(page,lang,layout,rows,state.focus,tip.as_ref().zip(drawn_rect));
}

// Headings and scroll position are non-interactive: no fake buttons enter
// the hit-test or receipts. Both use exactly the geometry of the visible rows.
pub(super) fn binding_sections(fonts:&Fonts,layout:&Layout,sections:&[super::bindings::Section],offset:usize,count:usize,visible:usize,area:Rect){
    let k=layout.scale;
    for section in sections {
        let p=layout.point(240.,section.y);
        center(&fonts.ui,section.label,p,11.6*k,400.*k,Theme::MUTED);
    }
    let track=layout.rect(Rect::new(441.,area.y,3.,area.h));
    if count>visible {
        draw_rectangle(track.x,track.y,track.w,track.h,Theme::DISABLED);
        let h=track.h*visible as f32/count as f32;
        let y=track.y+(track.h-h)*offset as f32/(count-visible) as f32;
        draw_rectangle(track.x,y,track.w,h,Theme::MUTED);
    }
}

thread_local! {
    static PENDING_PROBE:std::cell::RefCell<Option<String>>=const{std::cell::RefCell::new(None)};
    static LAST_PROBE:std::cell::RefCell<Option<String>>=const{std::cell::RefCell::new(None)};
}
pub(super) fn rendered_snapshot(
    page: Page, lang: Lang, layout: &Layout, rows: &[Row], focus: Option<usize>,
    drawn: Option<(&IconTooltip<'_>,Rect)>,
) -> serde_json::Value {
    let controls:Vec<_>=rows.iter().map(|row|{
        let r=layout.rect(row.place);
        let mut value=serde_json::json!({"id":row.id,"label":row.visible_label(lang),
            "detail":if row.icon.is_some(){""}else{row.visible_status(lang)},
            "presentation":if row.icon.is_some(){"icon"}else{"text"},
            "rect":[r.x,r.y,r.w,r.h],"enabled":row.enabled,"selected":row.selected});
        if let Some((tip,actual))=drawn.filter(|(tip,_)|tip.id==row.id){
            value["tooltip"]=serde_json::json!(tip.label);
            if let Some(detail)=tip.detail { value["tooltip_detail"]=serde_json::json!(detail); }
            value["tooltip_rect"]=serde_json::json!([actual.x,actual.y,actual.w,actual.h]);
            value["tooltip_trigger"]=serde_json::json!(tip.trigger);
        }
        value
    }).collect();
    serde_json::json!({"screen":screen_id(page),"controls":controls,"language":lang.text("ru","en"),
        "focus":focus.and_then(|i|rows.get(i)).filter(|row|row.enabled).map(|row|row.id.as_str())})
}
fn queue_probe(
    page: Page,lang: Lang,layout: &Layout,rows: &[Row],focus: Option<usize>,
    drawn: Option<(&IconTooltip<'_>,Rect)>,
){
    if std::env::var("ATOMIC_GUI_PROBE").as_deref()!=Ok("1"){return}
    // Freeze the observation for this drawn frame. publish_probe emits it
    // only after the caller's matching next_frame/present.
    let snapshot=rendered_snapshot(page,lang,layout,rows,focus,drawn).to_string();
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

#[cfg(feature="candidate-pack-stack264")]
pub(super) fn pack_columns264(fonts:&Fonts,layout:&Layout,l:Lang){
    let k=layout.scale;
    for(x,label) in [(132.,l.text("Доступные","Available")),(348.,l.text("Выбранные","Selected"))]{
        center(&fonts.title,label,layout.point(x,113.),13.*k,185.*k,Theme::FG);
    }
    center(&fonts.ui,l.text("Atomic (встроенный)","Atomic (built-in)"),layout.point(348.,286.),10.*k,200.*k,Theme::MUTED);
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

#[cfg(test)]
mod icon_tooltip_tests {
    use super::*;
    use super::super::model::{self, Options};

    #[test]
    fn icon_tooltips_follow_hover_or_actual_keyboard_focus_in_both_languages() {
        let rows = model::title(&Options::default());
        let friend = rows.iter().position(|r| r.id == "title.friends").unwrap();
        let language = rows.iter().position(|r| r.id == "title.language").unwrap();
        let layout = Layout::new(1000., 680., 100);
        let point = |i: usize| layout.rect(rows[i].place).center();
        let outside = vec2(0., 0.);
        for (lang, friends, note, enabled) in [
            (Lang::Ru, "Друзья", "Недоступно в этой сборке", "Смена языка"),
            (Lang::En, "Friends", "Unavailable in this build", "Language..."),
        ] {
            assert!(icon_tooltip(&rows, &layout, outside, None, lang).is_none());
            assert!(icon_tooltip(&rows, &layout, outside, Some(friend), lang).is_none());
            let hovered = icon_tooltip(&rows, &layout, point(friend), None, lang).unwrap();
            assert_eq!(hovered.anchor,layout.rect(rows[friend].place));
            assert_eq!(hovered.label,friends);
            assert_eq!(hovered.detail,Some(note));
            assert_eq!(hovered.trigger,"hover");
            let focused=icon_tooltip(&rows,&layout,outside,Some(language),lang).unwrap();
            assert_eq!((focused.label,focused.detail,focused.trigger),(enabled,None,"focus"));
            let hover=icon_tooltip(&rows,&layout,point(language),None,lang).unwrap();
            assert_eq!((hover.label,hover.detail,hover.trigger),(enabled,None,"hover"));
            // Pure unit fixture for the serialization contract: actual native
            // rectangles must instead come from draw_icon_tooltip/present.
            let drawn=Rect::new(100.,120.,200.,50.);
            let frame=rendered_snapshot(Page::Title,lang,&layout,&rows,Some(language),Some((&hovered,drawn)));
            assert_eq!(frame["focus"],"title.language");
            let controls=frame["controls"].as_array().unwrap();
            assert_eq!(controls.iter().filter(|r|r.get("tooltip").is_some()).count(),1);
            assert_eq!(controls[friend]["tooltip"],friends);
            assert_eq!(controls[friend]["tooltip_detail"],note);
            assert_eq!(controls[friend]["tooltip_rect"],serde_json::json!([100.,120.,200.,50.]));
            assert_eq!(controls[friend]["tooltip_trigger"],"hover");
            let away=rendered_snapshot(Page::Title,lang,&layout,&rows,None,None);
            assert!(away["controls"].as_array().unwrap().iter().all(|r|r.get("tooltip").is_none()));
            assert!(icon_tooltip(&rows, &layout, point(0), None, lang).is_none());
        }
    }

    #[test]
    fn icon_popup_stays_on_screen_and_off_icon_at_current_menu_sizes() {
        for (w,h) in [(640.,360.),(1000.,680.),(1920.,1080.)] {
            for scale in model::MENU_SCALES {
                let layout = Layout::new(w,h,scale);
                let rows = model::title(&Options::default());
                for icon in rows.iter().filter(|r| r.icon.is_some()) {
                    let anchor = layout.rect(icon.place);
                    let popup = tooltip_rect(anchor,vec2(236.,24.)*layout.scale,vec2(w,h),layout.scale);
                    assert!(popup.x >= 0. && popup.right() <= w && popup.y >= 0. && popup.bottom() <= h);
                    assert!(!popup.overlaps(&anchor));
                    assert!([popup.x,popup.y,popup.right(),popup.bottom()].iter().all(|v| v.fract() == 0.));
                }
                let edge = Rect::new(w-30.,h-30.,25.,25.);
                let popup = tooltip_rect(edge,vec2(236.,24.)*layout.scale,vec2(w,h),layout.scale);
                assert!(popup.x >= 0. && popup.right() <= w && popup.y >= 0. && popup.bottom() <= h);
            }
        }
    }
}
