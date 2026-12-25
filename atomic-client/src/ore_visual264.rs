//! Exact scoped ore painter from jtbirdsell/voxelcraft (MIT).
//! Copyright (c) 2026 Jordan Birdsell. Full permission/warranty notice in
//! THIRD-PARTY.txt. Pin 4ac206015d13bf7475ecbd3648a648ca767d7bae,
//! src/gfx/texture.rs SHA-256 d24a6e0fa3e1f33142a82128a6c89317824b305436f62ca6b5bcc954b9ffbd7c.
//! One host-parameterized painter, 16 names; no Mojang textures, world IDs,
//! mining logic, state conversion or new placements. All pixels are computed
//! from the licensed code; none are imported assets.
use image::{Rgba, RgbaImage};

const STONE: [f32; 3] = [0.49, 0.49, 0.52];
const DEEPSLATE: [f32; 3] = [0.22, 0.22, 0.25];

struct OreFace {
    java: &'static str,
    texture: &'static str,
    host: [f32; 3],
    fleck: [f32; 3],
    salt: u32,
}
macro_rules! ore_faces {
    ($(($leaf:literal,$host:ident,$fleck:expr,$salt:literal)),+ $(,)?) => {
        const FACES: [OreFace;16] = [
            $(OreFace {java: concat!("minecraft:",$leaf), texture: concat!("block/",$leaf,".png"),
                        host:$host, fleck:$fleck, salt:$salt}),+
        ];
    };
}
// Same palette colors and salts as each original paint() match arm.
ore_faces![
    ("coal_ore", STONE, [0.10, 0.10, 0.11], 0),
    ("iron_ore", STONE, [0.78, 0.62, 0.45], 9),
    ("copper_ore", STONE, [0.85, 0.45, 0.30], 33),
    ("gold_ore", STONE, [0.95, 0.78, 0.25], 3),
    ("redstone_ore", STONE, [0.85, 0.12, 0.12], 21),
    ("lapis_ore", STONE, [0.15, 0.28, 0.85], 28),
    ("diamond_ore", STONE, [0.45, 0.92, 0.90], 14),
    ("emerald_ore", STONE, [0.20, 0.80, 0.40], 37),
    ("deepslate_coal_ore", DEEPSLATE, [0.10, 0.10, 0.11], 40),
    ("deepslate_iron_ore", DEEPSLATE, [0.78, 0.62, 0.45], 49),
    ("deepslate_copper_ore", DEEPSLATE, [0.85, 0.45, 0.30], 73),
    ("deepslate_gold_ore", DEEPSLATE, [0.95, 0.78, 0.25], 43),
    ("deepslate_redstone_ore", DEEPSLATE, [0.85, 0.12, 0.12], 61),
    ("deepslate_lapis_ore", DEEPSLATE, [0.15, 0.28, 0.85], 68),
    ("deepslate_diamond_ore", DEEPSLATE, [0.45, 0.92, 0.90], 54),
    ("deepslate_emerald_ore", DEEPSLATE, [0.20, 0.80, 0.40], 77),
];

pub(crate) fn texture_keys() -> impl Iterator<Item = &'static str> {
    FACES.iter().map(|row| row.texture)
}

pub(crate) fn has_surface(java_key: &str) -> bool {
    FACES.iter().any(|row| row.java == java_key)
}

pub(crate) fn has_texture(texture_key: &str) -> bool {
    FACES.iter().any(|row| row.texture == texture_key)
}

pub(crate) fn pixels(java_key: &str) -> Option<RgbaImage> {
    let row = FACES.iter().find(|r| r.java == java_key)?;
    Some(RgbaImage::from_fn(16, 16, |x, y| {
        let c = ore_on(row.host, row.fleck, x, y, row.salt);
        Rgba([to_u8(c[0]), to_u8(c[1]), to_u8(c[2]), 255])
    }))
}

pub(crate) fn texture_pixels(texture_key: &str) -> Option<RgbaImage> {
    pixels(FACES.iter().find(|r| r.texture == texture_key)?.java)
}

// Unmodified numeric bodies of the original shared ore helpers.

fn ore_on(host: [f32; 3], fleck: [f32; 3], x: u32, y: u32, salt: u32) -> [f32; 3] {
    let n = hashf(x, y, 77);
    match ore_lump(x, y, salt) {
        2 => shade(fleck, 0.12 + (n - 0.5) * 0.10), // bright core
        1 => shade(fleck, -0.22),                   // darker rim, for depth
        _ => shade(host, (n - 0.5) * 0.14),
    }
}

fn ore_lump(x: u32, y: u32, salt: u32) -> u8 {
    let mut best = 0u8;
    for i in 0..5u32 {
        let cx = (hashf(i, 0, salt + 1) * 11.0) as i32 + 2;
        let cy = (hashf(i, 1, salt + 5) * 11.0) as i32 + 2;
        let dx = x as i32 - cx;
        let dy = y as i32 - cy;
        let d2 = dx * dx + dy * dy;
        if d2 <= 2 {
            return 2; // core
        } else if d2 <= 5 {
            best = best.max(1); // rim
        }
    }
    best
}

pub(super) fn shade(c: [f32; 3], delta: f32) -> [f32; 3] {
    [
        c[0] * (1.0 + delta),
        c[1] * (1.0 + delta),
        c[2] * (1.0 + delta),
    ]
}

pub(super) fn to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

pub(super) fn hashf(x: u32, y: u32, salt: u32) -> f32 {
    let mut h = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(salt.wrapping_mul(2246822519));
    h ^= h >> 13;
    h = h.wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    #[test]
    fn all_sixteen_faces_match_original_donor_pixel_for_pixel() {
        let orig = include_str!("../../tools/ore-visual264/reference.tsv");
        let mut unique = std::collections::BTreeSet::new();
        let mut keys = std::collections::BTreeSet::new();
        for line in orig.lines() {
            let (leaf, digest) = line.split_once('\t').unwrap();
            let java = format!("minecraft:{leaf}");
            let key = format!("block/{leaf}.png");
            assert!(crate::registry264::registry().block_id(&java).is_some());
            assert!(crate::registry264::registry().item(&java).is_some());
            assert!(has_surface(&java) && has_texture(&key));
            let rgba = pixels(&java).unwrap();
            assert_eq!(rgba.dimensions(), (16, 16));
            assert_eq!(rgba, texture_pixels(&key).unwrap());
            assert!(rgba.pixels().all(|p| p[3] == 255));
            let actual = format!("{:x}", Sha256::digest(rgba.as_raw()));
            assert_eq!(actual, digest, "{java}");
            assert!(unique.insert(actual) && keys.insert(key));
        }
        assert_eq!(keys.len(), 16);
        assert!(texture_keys().all(|key| keys.contains(key)));
        for bad in [
            "minecraft:nether_quartz_ore",
            "minecraft:ancient_debris",
            "atomic:coal_ore",
            "coal_ore",
            "minecraft:../coal_ore",
        ] {
            assert!(!has_surface(bad));
            assert!(pixels(bad).is_none());
        }
        assert!(texture_pixels("block/../coal_ore.png").is_none());
    }
}
