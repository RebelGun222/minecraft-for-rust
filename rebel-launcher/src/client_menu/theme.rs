use super::model::{Lang, Layout, Page, Row, Symbol, heading};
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
fn background() {
    let (w, h) = (screen_width(), screen_height());
    clear_background(Theme::BG_BASE);
    gradient(Rect::new(0., 0., w, h), Theme::BG_TOP, Theme::BG_BASE, 48);
    // Own static geometry, not an external panorama. Keep the centre quiet
    // and leave all of the sharper detail outside the controls.
    for i in 0..5 {
        let d = i as f32 * 0.058;
        let c = Color::new(0.39, 0.34, 0.47, 0.095 - i as f32 * 0.013);
        draw_triangle(
            vec2(0., h * (0.66 + d)),
            vec2(w * (0.56 - d), h),
            vec2(0., h),
            c,
        );
        draw_triangle(
            vec2(w, h * (0.46 + d)),
            vec2(w * (0.63 + d * 0.8), 0.),
            vec2(w, 0.),
            c,
        );
        draw_line(
            0.,
            h * (0.60 + d),
            w * (0.62 - d),
            h,
            1.,
            Color::new(0.66, 0.60, 0.74, 0.075),
        );
        draw_line(
            w,
            h * (0.48 + d),
            w * (0.60 + d * 0.75),
            0.,
            1.,
            Color::new(0.66, 0.60, 0.74, 0.075),
        );
    }
    let b = (h / 200.).clamp(2., 6.);
    draw_rectangle(0., 0., w, b, Color::from_hex(0x191521));
    draw_rectangle(0., h - b, w, b, Color::from_hex(0x15121d));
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
    center(
        &fonts.mono,
        "R U S T   E D I T I O N",
        layout.point(240., 126.),
        14. * k,
        305. * k,
        Theme::MUTED,
    );
    for (a, b) in [(102., 160.), (320., 378.)] {
        let (p, q) = (layout.point(a, 126.), layout.point(b, 126.));
        draw_line(p.x, p.y, q.x, q.y, k, Color::from_hex(0x666072));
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
    let usable_glow = row.enabled && glow;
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
    let c = face.center() + vec2(0., if pressed { 1.5 * k } else { 0. });
    let fg = if row.enabled { Theme::FG } else { Theme::MUTED };
    if let Some(icon) = row.icon {
        symbol(icon, c, k, fg);
        return;
    }
    let label = row.label.get(l);
    let detail = row.visible_status(l);
    if detail.is_empty() {
        center(&fonts.title, label, c, 13.4 * k, r.w - 10. * k, fg);
    } else {
        center(
            &fonts.title,
            label,
            c - vec2(0., 5.4 * k),
            13. * k,
            r.w - 10. * k,
            fg,
        );
        center(
            &fonts.ui,
            detail,
            c + vec2(0., 7.0 * k),
            9.2 * k,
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
            "A T O M I C   /   R U S T   E D I T I O N",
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
    let tooltip = (!note.is_empty()).then_some(note).or_else(|| {
        state
            .hover
            .or(state.focus)
            .and_then(|i| rows.get(i))
            .filter(|r| r.icon.is_some())
            .map(|r| r.label.get(lang))
    });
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
        let p = layout.point(403., 333.);
        center(
            &fonts.mono,
            "STANDALONE",
            p,
            10. * k,
            113. * k,
            Theme::MUTED,
        );
    }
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
