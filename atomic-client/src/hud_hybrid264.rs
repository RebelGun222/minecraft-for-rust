//! Original Atomic B2 frames + B3 details. Optional vitals are **not** fabricated.
use macroquad::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;
#[derive(Deserialize)]
struct Map {
    tiles: HashMap<String, Tile>,
}
#[derive(Deserialize)]
struct Tile {
    rect: [u32; 4],
}
const IMG: &[u8] = include_bytes!("../assets/hud/hybrid/atlas.png");
const INDEX: &str = include_str!("../assets/hud/hybrid/index.json");
pub(crate) struct Hud {
    atlas: Texture2D,
    map: Map,
}
impl Hud {
    pub fn load() -> Self {
        let png = image::load_from_memory(IMG)
            .expect("Atomic B2/B3 atlas")
            .into_rgba8();
        let atlas = crate::app::upload(&png);
        let map: Map = serde_json::from_str(INDEX).expect("Atomic B2/B3 UV map");
        if std::env::var("ATOMIC_GUI_PROBE").as_deref() == Ok("1") {
            eprintln!(
                "Atomic native HUD: B2/B3 | 6 original frame tiles + 61 original details; vitals not simulated"
            );
        }
        Self { atlas, map }
    }
    fn stamp(&self, k: &str, r: Rect) {
        if r.w <= 0. || r.h <= 0. {
            return;
        }
        let [x, y, w, h] = self.map.tiles[k].rect.map(|v| v as f32);
        draw_texture_ex(
            &self.atlas,
            r.x,
            r.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(r.w, r.h)),
                source: Some(Rect::new(x, y, w, h)),
                ..Default::default()
            },
        );
    }
    pub fn crosshair(&self, p: Vec2, s: f32) {
        let w = 15. * s;
        self.stamp(
            "crosshair",
            Rect::new((p.x - w / 2.).floor(), (p.y - w / 2.).floor(), w, w),
        )
    }
    pub fn bar(
        &self,
        body: Rect,
        slots: &[Rect; 9],
        selected: usize,
        hover: Option<usize>,
        s: f32,
        total: Option<u64>,
    ) {
        self.stamp("hotbar_frame", body);
        for (i, slot) in slots.iter().copied().enumerate() {
            self.stamp(
                if selected == i {
                    "slot_active"
                } else if hover == Some(i) {
                    "slot_hover"
                } else {
                    "slot_idle"
                },
                slot,
            )
        }
        let r = slots[selected];
        self.stamp(
            "selection",
            Rect::new(r.x - s, r.y - s, r.w + 2. * s, r.h + 2. * s),
        );
        if let Some((level, pts, capacity)) = total.and_then(xp_view) {
            self.stamp(
                "xp_track",
                Rect::new(body.x, body.y - 5. * s, body.w, 3. * s),
            );
            let filled = ((body.w - 2. * s) * pts as f32 / capacity as f32).floor();
            if filled > 0. {
                self.stamp(
                    "xp_fill",
                    Rect::new(body.x + s, body.y - 4. * s, filled, s * 1.5),
                );
            }
            if level > 0 {
                let text = level.to_string();
                self.digits(
                    "level",
                    &text,
                    body.center().x + 2. * s * text.len() as f32,
                    body.y - 13. * s,
                    s,
                );
            }
        }
    }
    /// Display existing survival state. No assumed armor/air/timed status effects.
    pub fn survival_meters(&self, screen: Vec2, s: f32, health: f32, food: i32) {
        let bar_x = ((screen.x - 182. * s) / 2.).floor();
        let bar_y = (screen.y - 23. * s).floor().max(0.);
        let side = 9. * s;
        let row_y = bar_y - 15. * s;
        for i in 0..10 {
            let h = pip(health, i);
            let f = pip(food as f32, i);
            self.stamp(
                [
                    "heart_normal_empty",
                    "heart_normal_half",
                    "heart_normal_full",
                ][h],
                Rect::new(bar_x + 8. * s * i as f32, row_y, side, side),
            );
            self.stamp(
                ["food_empty", "food_half", "food_full"][f],
                Rect::new(
                    bar_x + 182. * s - side - 8. * s * i as f32,
                    row_y,
                    side,
                    side,
                ),
            );
        }
    }
    /// B3 armor row, never inferred from inventory contents or held items.
    pub fn armor_meter(&self, screen:Vec2, s:f32, points:u8) {
        if points==0 {return}
        let x=((screen.x-182.*s)/2.).floor();
        let y=(screen.y-23.*s).floor().max(0.)-25.*s;
        for i in 0..10 {
            self.stamp(["armor_empty","armor_half","armor_full"][pip(f32::from(points),i)],
                Rect::new(x+8.*s*f32::from(i),y,9.*s,9.*s));
        }
    }
    /// Actual 0..300 breath shown in the approved B3 air row above food.
    /// The caller supplies it only when the head is underwater.
    pub fn air_meter(&self,screen:Vec2,s:f32,air:i32){
        let right=((screen.x+182.*s)/2.).floor();
        let bar_y=(screen.y-23.*s).floor().max(0.);
        let side=9.*s;
        let row_y=bar_y-25.*s;
        for i in 0..10{
            self.stamp(["air_empty","air_half","air_full"][air_pip(air,i)],
                Rect::new(right-side-8.*s*i as f32,row_y,side,side));
        }
    }
    fn digits(&self, kind: &str, text: &str, right: f32, y: f32, s: f32) {
        let d = 4. * s;
        let x = right - text.len() as f32 * d;
        for (i, c) in text.chars().enumerate() {
            self.stamp(
                &format!("{kind}_{c}"),
                Rect::new((x + i as f32 * d).floor(), y.floor(), d, 6. * s),
            )
        }
    }
    pub fn stack(&self, count: u8, wear: u16, total: u16, p: Vec2, side: f32) {
        let s = side / 14.;
        if count > 1 {
            self.digits("count", &count.to_string(), p.x + 8. * s, p.y + 3. * s, s);
        }
        if let Some(n) = wear_step(wear, total) {
            self.stamp(
                &format!("wear_{n:02}"),
                Rect::new(p.x - 6.5 * s, p.y + 6. * s, 13. * s, 2. * s),
            )
        }
    }
}
// Only actual messages appear transiently in an ordinary world. No permanent training banner.
#[derive(Default)]
pub(crate) struct Notice {
    previous: String,
    until: f64,
}
impl Notice {
    pub fn draw(&mut self, message: &str, font: Option<&Font>) {
        if self.previous != message {
            self.previous.clear();
            self.previous.push_str(message);
            self.until = get_time() + 3.0;
        }
        if self.previous.is_empty() || get_time() >= self.until {
            return;
        }
        let w = measure_text(message, font, 16, 1.0).width;
        let s = ((screen_width() - 36.) / w.max(1.)).clamp(0.25, 1.);
        let x = ((screen_width() - w * s) * 0.5).floor();
        let y = (screen_height() - 100.).max(20.);
        for (delta, ink) in [(1., BLACK), (0., WHITE)] {
            draw_text_ex(
                message,
                x + delta,
                y + delta,
                TextParams {
                    font,
                    font_size: 16,
                    font_scale: s,
                    color: ink,
                    ..Default::default()
                },
            );
        }
    }
}
/// Health is tracked as points, so a surviving fraction remains visible as the last half-heart.
fn pip(points: f32, position: u8) -> usize {
    let whole = points.clamp(0., 20.).ceil() as i32;
    (whole - 2 * i32::from(position)).clamp(0, 2) as usize
}
// Map 300 integer air ticks to ten two-state B3 bubbles; no invented fill.
fn air_pip(air:i32,position:i32)->usize{
    ((air.clamp(0,300)+14)/15-2*position).clamp(0,2) as usize
}
#[test]
fn air_pips_track_integer_supply(){
    assert_eq!((0..10).map(|i|air_pip(300,i)).sum::<usize>(),20);
    assert_eq!(air_pip(15,0),1);assert_eq!(air_pip(16,0),2);
    assert_eq!(air_pip(0,0),0);assert_eq!(air_pip(-19,0),0);
}
fn wear_step(wear: u16, total: u16) -> Option<u16> {
    if total == 0 || wear == 0 {
        return None;
    }
    Some(
        ((u32::from(total.saturating_sub(wear)) * 13 + u32::from(total) / 2) / u32::from(total))
            as u16,
    )
}
// Data thresholds cross-checked against Pumpkin, blob 62674a074ea375e4a2acc2a8ee774f8a36b51c7b.
// Sum the three arithmetic progressions with integer arithmetic. No mutation of XP or save files.
fn threshold(l: u64) -> u64 {
    let a = l.min(15);
    let b = l.saturating_sub(15).min(15);
    let c = l.saturating_sub(30);
    a * (a + 6)
        + 37 * b
        + 5 * b * b.saturating_sub(1) / 2
        + 112 * c
        + 9 * c * c.saturating_sub(1) / 2
}
pub(crate) fn xp_view(x: u64) -> Option<(u64, u64, u64)> {
    // Atomic stores u64 total; don't make a compatibility claim for out-of-domain totals.
    if x > i32::MAX as u64 {
        return None;
    }
    let (mut lo, mut hi) = (0, 21864);
    while lo + 1 < hi {
        let m = (lo + hi) / 2;
        if threshold(m) <= x { lo = m } else { hi = m }
    }
    Some((lo, x - threshold(lo), threshold(lo + 1) - threshold(lo)))
}
#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    #[test]
    fn every_source_sprite_survives_the_repack_without_changing_one_pixel() {
        let json: serde_json::Value = serde_json::from_str(INDEX).unwrap();
        let rgba = image::load_from_memory(IMG).unwrap().into_rgba8();
        assert_eq!(
            format!("{:x}", Sha256::digest(rgba.as_raw())),
            json["atlas_rgba_sha256"]
        );
        let t = json["tiles"].as_object().unwrap();
        assert_eq!(t.len(), 67);
        let mut b2 = 0;
        for (name, entry) in t {
            let rect: [u32; 4] = serde_json::from_value(entry["rect"].clone()).unwrap();
            let [x, y, w, h] = rect;
            let img = image::imageops::crop_imm(&rgba, x, y, w, h).to_image();
            assert_eq!(
                format!("{:x}", Sha256::digest(img.as_raw())),
                entry["sha256_rgba"]
            );
            let frame = matches!(
                name.as_str(),
                "hotbar_frame"
                    | "slot_idle"
                    | "slot_active"
                    | "slot_hover"
                    | "selection"
                    | "offhand"
            );
            assert_eq!(entry["source"], if frame { "B2" } else { "B3" });
            b2 += usize::from(frame);
        }
        assert_eq!(b2, 6);
    }
    #[test]
    fn only_real_xp_and_real_wear_enter_the_hud() {
        for (total, l, pts, cost) in [
            (0, 0, 0, 7),
            (6, 0, 6, 7),
            (7, 1, 0, 9),
            (315, 15, 0, 37),
            (351, 15, 36, 37),
            (352, 16, 0, 42),
            (1395, 30, 0, 112),
            (1507, 31, 0, 121),
            (2147483647, 21863, 75704, 196609),
        ] {
            assert_eq!(xp_view(total), Some((l, pts, cost)))
        }
        assert_eq!(xp_view(u64::MAX), None);
        for (points, expected) in [
            (20., [2, 2, 2, 2, 2, 2, 2, 2, 2, 2]),
            (19., [2, 2, 2, 2, 2, 2, 2, 2, 2, 1]),
            (16.1, [2, 2, 2, 2, 2, 2, 2, 2, 1, 0]),
            (0.2, [1, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
            (0., [0; 10]),
        ] {
            assert_eq!(std::array::from_fn(|i| pip(points, i as u8)), expected);
        }
        assert_eq!(wear_step(0, 59), None);
        assert_eq!(wear_step(0, 0), None);
        assert_eq!(wear_step(59, 59), Some(0));
        assert_eq!(wear_step(1, 59), Some(13));
    }
}
