//! Narrow mineral-item sprites from the pinned jtbirdsell/voxelcraft MIT
//! painter, Copyright (c) 2026 Jordan Birdsell; full notice THIRD-PARTY.txt.
//! Pin 4ac206015d13bf7475ecbd3648a648ca767d7bae, texture.rs SHA-256
//! d24a6e0fa3e1f33142a82128a6c89317824b305436f62ca6b5bcc954b9ffbd7c.
//! Only the 13 original ingot/gem/lump/redstone arms; no item or loot rules.
use crate::ore_visual264::{hashf, shade, to_u8};
use image::{Rgba, RgbaImage};

#[derive(Clone, Copy)]
enum Kind { Ingot, Gem, Lump, Redstone }
struct MineralIcon {
    java: &'static str,
    texture: &'static str,
    kind: Kind,
    color: [f32;3],
}
macro_rules! mineral_icons {
    ($(($leaf:literal,$kind:ident,$color:expr)),+ $(,)?) => {
        const ICONS: [MineralIcon;13] = [$(MineralIcon { java:concat!("minecraft:",$leaf),
            texture:concat!("item/",$leaf,".png"), kind:Kind::$kind, color:$color }),+];
    };
}
// Names map the original donor tile arms to exact stable registry keys.
mineral_icons![
    ("iron_ingot", Ingot, [0.82, 0.82, 0.85]),
    ("gold_ingot", Ingot, [0.97, 0.82, 0.30]),
    ("copper_ingot", Ingot, [0.80, 0.46, 0.30]),
    ("diamond", Gem, [0.46, 0.90, 0.88]),
    ("emerald", Gem, [0.20, 0.80, 0.42]),
    ("lapis_lazuli", Gem, [0.20, 0.34, 0.74]),
    ("amethyst_shard", Gem, [0.64, 0.42, 0.86]),
    ("redstone", Redstone, [0.85, 0.12, 0.10]),
    ("coal", Lump, [0.15, 0.15, 0.17]),
    ("charcoal", Lump, [0.26, 0.21, 0.18]),
    ("raw_iron", Lump, [0.74, 0.60, 0.48]),
    ("raw_gold", Lump, [0.88, 0.72, 0.34]),
    ("raw_copper", Lump, [0.78, 0.48, 0.32]),
];
fn pixels(java_key: &str) -> Option<RgbaImage> {
    let row=ICONS.iter().find(|r| r.java==java_key)?;
    Some(RgbaImage::from_fn(16, 16, |x,y| Rgba(paint_item(row, x,y))))
}
pub(crate) fn texture_pixels(texture_key: &str) -> Option<RgbaImage> {
    pixels(ICONS.iter().find(|r| r.texture==texture_key)?.java)
}

// Original selected paint_item calculations, shared with the donor ore
// numerical helpers. Transparent area and all RGBA channels are preserved.
fn paint_item(row: &MineralIcon, x:u32, y:u32)->[u8;4] {
    const CLEAR: [u8;4]=[0,0,0,0];
    let (xi, yi) = (x as i32, y as i32);
    let fill = |c: [f32; 3]| -> [u8; 4] {
        let n = hashf(x, y, 7);
        let s = shade(c, (n - 0.5) * 0.16);
        [to_u8(s[0]), to_u8(s[1]), to_u8(s[2]), 255]
    };
    let cx = xi - 8;
    let cy = yi - 8;
    let manh = cx.abs() + cy.abs();
    let r2 = cx * cx + cy * cy;
    match row.kind {
        Kind::Ingot => ingot(xi, yi, row.color, &fill),
        Kind::Gem => gem(manh, cx, cy, row.color, &fill),
        Kind::Lump => lump(x, y, r2, row.color, &fill),
        Kind::Redstone => {
            if r2 <= 26 && hashf(x, y, 13) > 0.45 {
                return fill(row.color);
            }
            CLEAR
        }
    }
}

// Unmodified helper bodies from the selected donor painter.
fn ingot(xi: i32, yi: i32, c: [f32; 3], fill: &dyn Fn([f32; 3]) -> [u8; 4]) -> [u8; 4] {
    if (4..=11).contains(&xi) && (6..=10).contains(&yi)
        && !((xi == 4 || xi == 11) && (yi == 6 || yi == 10))
    {
        // A brighter top edge gives the bar a little relief.
        if yi == 6 {
            return fill(shade(c, 0.14));
        }
        return fill(c);
    }
    [0, 0, 0, 0]
}

/// A faceted gem rhombus (shared by diamond/emerald/lapis/amethyst).
fn gem(manh: i32, cx: i32, cy: i32, c: [f32; 3], fill: &dyn Fn([f32; 3]) -> [u8; 4]) -> [u8; 4] {
    if manh <= 5 {
        // The upper-left half catches the light.
        if cx + cy <= 0 {
            return fill(shade(c, 0.18));
        }
        return fill(c);
    }
    [0, 0, 0, 0]
}

/// A lumpy nugget (coal / raw ore), a rough disc with a frayed edge + a couple of dark pits.
fn lump(x: u32, y: u32, r2: i32, c: [f32; 3], fill: &dyn Fn([f32; 3]) -> [u8; 4]) -> [u8; 4] {
    if r2 <= 18 + (hashf(x, y, 31) * 8.0) as i32 {
        if hashf(x, y, 43) > 0.86 {
            return fill(shade(c, -0.28)); // pit
        }
        return fill(c);
    }
    [0, 0, 0, 0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest,Sha256};
    #[test]
    fn original_thirteen_mineral_sprites_match_every_rgba_byte_and_alpha_bbox() {
        let source=include_str!("../../tools/ore-visual264/reference-items.tsv");
        let mut unique=std::collections::BTreeSet::new();
        let mut keys=std::collections::BTreeSet::new();
        for line in source.lines() {
            let fields=line.split('\t').collect::<Vec<_>>();
            assert_eq!(fields.len(),4);
            let key=format!("minecraft:{}",fields[0]);
            let path=format!("item/{}.png",fields[0]);
            assert!(crate::registry264::registry().item(&key).is_some());
            let rgba=pixels(&key).unwrap();
            assert_eq!(rgba,texture_pixels(&path).unwrap());
            assert_eq!(rgba.dimensions(),(16,16));
            let actual=format!("{:x}",Sha256::digest(rgba.as_raw()));
            assert_eq!(actual,fields[1],"{key}");
            assert!(unique.insert(actual) && keys.insert(key.clone()));
            let mut opaque=0;
            let mut bbox=[16,16,0,0];
            for (x,y,p) in rgba.enumerate_pixels() {
                match p.0 {
                    [0,0,0,0]=>{},
                    [_,_,_,255]=>{opaque+=1;bbox=[bbox[0].min(x),bbox[1].min(y),bbox[2].max(x),bbox[3].max(y)];},
                    _=>panic!("non-original alpha at {x},{y}"),
                }
            }
            assert_eq!(opaque,fields[2].parse::<u32>().unwrap(),"{key}");
            assert_eq!(bbox.to_vec(),fields[3].split(',').map(|x|x.parse::<u32>().unwrap()).collect::<Vec<_>>());
            assert!((36..=68).contains(&opaque));
        }
        assert_eq!(keys.len(),13);
        assert!(pixels("minecraft:diamond_sword").is_none());
        assert!(pixels("atomic:coal").is_none());
        assert!(texture_pixels("item/../coal.png").is_none());
        assert!(texture_pixels("block/coal_ore.png").is_none());
    }
}
