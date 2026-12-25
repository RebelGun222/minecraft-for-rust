//! Atomic temporary dry bedrock-free geology. Adapted from the first U5
//! stone-variant blob pass of jtbirdsell/voxelcraft worldgen.rs, MIT.
//! Source revision 4ac206015d13bf7475ecbd3648a648ca767d7bae.
//! Copyright (c) 2026 Jordan Birdsell; full notice in THIRD-PARTY.txt.
//! No donor terrain, caves, ores, water, plants, entities or game assets.
use crate::{BlockAt, Cell, Material, World, ordinary_shared264};

pub(crate) const SEED: u64 = 42;
pub(crate) const BOTTOM: i32 = -32;
pub(crate) const MARKER: &str = "atomic-survival-geology-v14-u5-seed42";
const SIDE: i32 = 32;
const ORIGIN: Cell = [0, 64, 0];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub(super) enum Rock {
    Stone,
    Granite,
    Diorite,
    Andesite,
    Tuff,
    Coal,
    Iron,
    Gold,
    Diamond,
    Emerald,
    DeepCoal,
    DeepIron,
    DeepGold,
    DeepDiamond,
    DeepEmerald,
    Copper,
    DeepCopper,
    Lapis,
    DeepLapis,
}

fn mix64(mut h: u64) -> u64 {
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58476D1CE4E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D049BB133111EB);
    h ^= h >> 31;
    h
}
pub(super) fn hash3(seed: u64, x: i32, y: i32, z: i32) -> u32 {
    let h = seed
        ^ (x as i64 as u64).wrapping_mul(0x9E3779B97F4A7C15)
        ^ (y as i64 as u64).wrapping_mul(0x85EB_CA6B_C2B2_AE35)
        ^ (z as i64 as u64).wrapping_mul(0xC2B2AE3D27D4EB4F);
    mix64(h) as u32
}
pub(super) fn cell_feature(
    seed: u64,
    salt: u64,
    cx: i32,
    cy: i32,
    cz: i32,
    cs: i32,
) -> (i32, i32, i32, u32) {
    let h = hash3(seed ^ salt, cx, cy, cz);
    let jx = (h & 0x3ff) as i32 % cs;
    let jy = ((h >> 10) & 0x3ff) as i32 % cs;
    let jz = ((h >> 20) & 0x3ff) as i32 % cs;
    (cx * cs + jx, cy * cs + jy, cz * cs + jz, h)
}
pub(super) fn index(x: i32, y: i32, z: i32) -> usize {
    (x + SIDE * y + SIDE * SIDE * z) as usize
}
fn stamp_ellipsoid(
    rocks: &mut [Rock],
    origin: Cell,
    ex: i32,
    ey: i32,
    ez: i32,
    radius: i32,
    h: u32,
    rock: Rock,
) {
    let [ox, oy, oz] = origin;
    let rx = radius.max(1);
    let ry = (radius * 3 / 4).max(1);
    let rz = radius.max(1);
    for dz in -rz..=rz {
        for dy in -ry..=ry {
            for dx in -rx..=rx {
                let v = (dx * dx) as f32 / (rx * rx) as f32
                    + (dy * dy) as f32 / (ry * ry) as f32
                    + (dz * dz) as f32 / (rz * rz) as f32;
                let jitter = (hash3(h as u64, ex + dx, ey + dy, ez + dz) & 0xff) as f32 / 255.0;
                if v > 1.0 + (jitter - 0.5) * 0.35 {
                    continue;
                }
                let lx = ex + dx - ox;
                let ly = ey + dy - oy;
                let lz = ez + dz - oz;
                if !(0..SIDE).contains(&lx) || !(0..SIDE).contains(&ly) || !(0..SIDE).contains(&lz)
                {
                    continue;
                }
                let at = index(lx, ly, lz);
                if rocks[at] == Rock::Stone {
                    rocks[at] = rock;
                }
            }
        }
    }
}
/// Full fixed previously-probed donor chunk (0,2,0), but a pure host-stone
/// input to the U5 first pass. All candidate origins are above the donor's
/// deepslate threshold (10 ±5 plus 4): no tuff branch is reachable here.
fn mask(seed: u64) -> Vec<Rock> {
    variant_mask(seed, ORIGIN, |_, _, _, h| match (h >> 9) % 3 {
        0 => Rock::Granite,
        1 => Rock::Diorite,
        _ => Rock::Andesite,
    })
}
pub(super) fn variant_mask(
    seed: u64,
    origin: Cell,
    classify: impl Fn(i32, i32, i32, u32) -> Rock,
) -> Vec<Rock> {
    let mut rocks = vec![Rock::Stone; (SIDE * SIDE * SIDE) as usize];
    let [ox, oy, oz] = origin;
    let cs = 14;
    let reach = 7;
    for cz in (oz - reach).div_euclid(cs)..=(oz + SIDE + reach).div_euclid(cs) {
        for cy in (oy - reach).div_euclid(cs)..=(oy + SIDE + reach).div_euclid(cs) {
            for cx in (ox - reach).div_euclid(cs)..=(ox + SIDE + reach).div_euclid(cs) {
                let (ex, ey, ez, h) = cell_feature(seed, 0x57A1E_B10B, cx, cy, cz, cs);
                if h % 100 >= 55 {
                    continue;
                }
                let radius = 3 + (h >> 7) as i32 % 4;
                let rock = classify(ex, ey, ez, h);
                stamp_ellipsoid(&mut rocks, origin, ex, ey, ez, radius, h, rock);
            }
        }
    }
    rocks
}
pub(super) fn shared_entry(key: &str) -> Result<BlockAt, crate::Failure> {
    Ok(BlockAt::Shared(
        ordinary_shared264::cube(key).ok_or("Missing admitted dry rock")?,
    ))
}
/// Only called on newly constructed ordinary terrain, never when reopening.
/// Every cell is a known source-stage classification; no unknown is replaced
/// with stone/air. Preserve the earlier starter's existing subsurface stone.
pub(crate) fn populate(world: &mut World) -> Result<(), crate::Failure> {
    let rocks = mask(SEED);
    let stone = BlockAt::Legacy(Material::Stone);
    let mapped = [
        stone,
        BlockAt::Shared(
            ordinary_shared264::cube("minecraft:granite").ok_or("Missing granite admission")?,
        ),
        BlockAt::Shared(
            ordinary_shared264::cube("minecraft:diorite").ok_or("Missing diorite admission")?,
        ),
        BlockAt::Shared(
            ordinary_shared264::cube("minecraft:andesite").ok_or("Missing andesite admission")?,
        ),
    ];
    // Preflight exact existing starter shape and closed whitelist before mutation.
    for z in -16..16 {
        for y in BOTTOM..0 {
            for x in -16..16 {
                let c = [x, y, z];
                if world.solid(c)
                    && !(c == [4, -1, 3] && world.material(c) == Some(Material::Stone))
                {
                    return Err("Unexpected occupied geology input".into());
                }
            }
        }
    }
    world.deep_geology = true;
    for z in 0..SIDE {
        for y in 0..SIDE {
            for x in 0..SIDE {
                let c = [x - 16, y + BOTTOM, z - 16];
                if c == [4, -1, 3] {
                    continue;
                }
                if !world.allowed(c)
                    || !world
                        .blocks
                        .insert(c, Some(mapped[rocks[index(x, y, z)] as usize]))
                {
                    return Err("Invalid geology insertion".into());
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    #[test]
    fn exact_mask_and_seed_change() {
        let a = mask(SEED);
        assert_eq!(a, mask(SEED));
        assert_ne!(a, mask(SEED + 1));
        let counts = [Rock::Stone, Rock::Granite, Rock::Diorite, Rock::Andesite]
            .map(|r| a.iter().filter(|&&b| b == r).count());
        assert_eq!(counts, [30893, 828, 667, 380]);
        let hash = format!(
            "{:x}",
            Sha256::digest(a.iter().map(|&r| r as u8).collect::<Vec<_>>())
        );
        assert_eq!(
            hash,
            "db445d019b6b20d30aef356da0367cd0928fd56a367ad6001add7e2bd03e8a13"
        );
        let alt = mask(43);
        assert_eq!(
            format!(
                "{:x}",
                Sha256::digest(alt.iter().map(|&r| r as u8).collect::<Vec<_>>())
            ),
            "97b80aeea41a40cfc709a3feed279f80e83ce911ead7af9e135247ab7f212ad5"
        );
    }
    #[test]
    fn actual_fresh_save_is_exact_bounded_no_grants_and_never_regenerated() {
        use crate::survival::Survival;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fresh.json");
        let start = std::time::Instant::now();
        let (frozen, legacy_state) = Survival::new_ordinary_v14().unwrap();
        legacy_state.save(&frozen, &path).unwrap();
        let created = start.elapsed();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.len() < 2 * 1024 * 1024);
        if let Some(path) = std::env::var_os("ATOMIC_TEST_EXPORT_GEOLOGY_V14") {
            use std::io::Write;
            std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(path)
                .unwrap()
                .write_all(&bytes)
                .unwrap();
        }
        let doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(doc["version"], 14);
        assert_eq!(doc["world"]["version"], 11);
        assert_eq!(doc["world"]["survival_format"], MARKER);
        assert_eq!(doc["world"]["shared_cubes"].as_array().unwrap().len(), 1875);
        let start = std::time::Instant::now();
        let (mut w, s) = Survival::open(&path).unwrap();
        let reopened = start.elapsed();
        assert!(s.slots.iter().chain(s.storage.iter()).all(Option::is_none));
        assert!(s.drops.is_empty());
        assert_eq!(s.experience_total, 0);
        let (old, _) = Survival::new_ordinary_legacy();
        assert_eq!(
            w.cells().filter(|c| c[1] >= 0).collect::<Vec<_>>(),
            old.cells().filter(|c| c[1] >= 0).collect::<Vec<_>>()
        );
        for c in old.cells() {
            assert_eq!(w.material(c), old.material(c));
            assert_eq!(w.wood_axis(c), old.wood_axis(c));
        }
        let mut raw = Vec::new();
        for z in -16..16 {
            for y in BOTTOM..0 {
                for x in -16..16 {
                    let code = match w.block_at([x, y, z]) {
                        Some(BlockAt::Legacy(Material::Stone)) => 0,
                        Some(BlockAt::Shared(c)) => match c.java_key() {
                            "minecraft:granite" => 1,
                            "minecraft:diorite" => 2,
                            "minecraft:andesite" => 3,
                            _ => panic!("wrong geology block"),
                        },
                        _ => panic!("missing geological cell"),
                    };
                    raw.push(code);
                }
            }
        }
        assert_eq!(
            format!("{:x}", Sha256::digest(&raw)),
            "db445d019b6b20d30aef356da0367cd0928fd56a367ad6001add7e2bd03e8a13"
        );
        let player = crate::movement::Player::spawn(&w);
        assert_eq!(player.position().to_array(), [0.5, 1.0, 5.5]);
        assert!(w.allowed([0, BOTTOM, 0]) && !w.allowed([0, BOTTOM - 1, 0]));
        assert_eq!(w.void_y(), -36.);
        assert!(!w.place([0, BOTTOM - 1, 0], Material::Stone));
        let c = [-3, -8, 13];
        assert!(w.set(c, false));
        let start = std::time::Instant::now();
        s.save(&w, &path).unwrap();
        let saved = start.elapsed();
        let after = std::fs::read(&path).unwrap();
        assert_ne!(bytes, after);
        for _ in 0..2 {
            let (loaded, loaded_s) = Survival::open(&path).unwrap();
            assert!(!loaded.solid(c));
            assert_eq!(loaded.void_y(), -36.);
            loaded_s.save(&loaded, &path).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), after);
        }
        eprintln!(
            "Atomic geology fresh {} bytes create={created:?} reopen={reopened:?} save={saved:?}",
            bytes.len()
        );
        // Original pre-geology save remains exact, including on rejected cross-format writes.
        let legacy = dir.path().join("legacy.json");
        let (old, os) = Survival::new_ordinary_legacy();
        os.save(&old, &legacy).unwrap();
        let before = std::fs::read(&legacy).unwrap();
        let (ow, os) = Survival::open(&legacy).unwrap();
        assert!(!ow.allowed([0, -9, 0]));
        assert_eq!(ow.void_y(), -12.);
        assert!(!ow.solid([0, -1, 0]));
        os.save(&ow, &legacy).unwrap();
        assert_eq!(std::fs::read(&legacy).unwrap(), before);
        assert!(s.save(&w, &legacy).is_err());
        assert_eq!(std::fs::read(&legacy).unwrap(), before);
        assert!(os.save(&ow, &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), after);
        // No marker/header/legacy bounds promotion, unknown IDs, duplicate occupancy or future reading.
        for bad in 0..7 {
            let mut d = doc.clone();
            match bad {
                0 => d["version"] = 13.into(),
                1 => {
                    d["world"]["version"] = 10.into();
                }
                2 => d["world"]["survival_format"] = "atomic-survival-shared-v13".into(),
                3 => d["world"]["shared_cubes"][0][1] = "atomic:unknown".into(),
                4 => d["world"]["blocks"][0][1] = (-33).into(),
                5 => d["version"] = 15.into(),
                _ => {
                    d["version"] = 13.into();
                    d["world"]["version"] = 10.into();
                    d["world"]["survival_format"] = "atomic-survival-shared-v13".into();
                }
            }
            let p = dir.path().join(format!("bad-{bad}.json"));
            let b = serde_json::to_vec(&d).unwrap();
            std::fs::write(&p, &b).unwrap();
            assert!(Survival::open(&p).is_err(), "{bad}");
            assert!(s.save(&w, &p).is_err());
            assert_eq!(std::fs::read(&p).unwrap(), b);
        }
    }
    #[test]
    fn prepared_deep_placement_keeps_identity_and_rejects_unadmitted_shapes_without_spending() {
        use crate::{
            Axis,
            catalog::{Item, catalog},
            survival::{Stack, Survival},
        };
        let (mut w, mut s) = Survival::new_ordinary_v14().unwrap();
        // Deliberately prepared boundary fixture; real fresh acquisition is
        // separately tested by the ordinary mining/crafting controller replay.
        let keys = [
            ("minecraft:granite", [-4, -20, 0], [-4, -21, 0]),
            ("minecraft:stone", [-2, -32, 0], [-2, -31, 0]),
            ("minecraft:oak_log", [0, -20, 0], [1, -20, 0]),
            ("minecraft:crafting_table", [2, -20, 0], [2, -21, 0]),
            ("minecraft:furnace", [4, -20, 0], [4, -21, 0]),
        ];
        for (i, (key, cell, anchor)) in keys.into_iter().enumerate() {
            assert!(w.set(cell, false));
            let item = catalog().item_from_java(key).unwrap();
            s.slots[i] = Some(Stack {
                item,
                count: 1,
                wear: 0,
            });
            assert!(s.place_against(&mut w, cell, anchor, i), "{key}");
            assert!(s.slots[i].is_none());
        }
        let dest = [6, -20, 0];
        assert!(w.set(dest, false));
        let target =
            crate::slab_practice::select(&w, [6.5, -19.5, 0.5], [0., -1., 0.], 5.).unwrap();
        assert_eq!(target.cell, [6, -21, 0]);
        s.slots[5] = Some(Stack {
            item: Item::CobblestoneSlab,
            count: 1,
            wear: 0,
        });
        assert!(!s.place_slab(&mut w, target, 5, None));
        assert_eq!(s.slots[5].unwrap().count, 1);
        assert!(!w.solid(dest));
        s.slots[6] = Some(Stack {
            item: Item::OakFenceGate,
            count: 1,
            wear: 0,
        });
        assert!(!s.place_gate(&mut w, dest, [6, -21, 0], 6, [0., 0., -1.], None));
        assert_eq!(s.slots[6].unwrap().count, 1);
        assert!(!w.solid(dest));
        // Gates are not an ordinary inventory item. Remove this prepared
        // forbidden probe stack before validating the real ordinary writer.
        s.slots[6] = None;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("deep.json");
        s.save(&w, &p).unwrap();
        let saved = std::fs::read(&p).unwrap();
        for _ in 0..2 {
            let (w, s) = Survival::open(&p).unwrap();
            assert!(
                matches!(w.block_at([-4,-20,0]),Some(BlockAt::Shared(c))if c.java_key()=="minecraft:granite")
            );
            assert_eq!(w.material([-2, -32, 0]), Some(Material::Stone));
            assert_eq!(w.material([0, -20, 0]), Some(Material::Wood));
            assert_eq!(w.wood_axis([0, -20, 0]), Some(Axis::X));
            assert_eq!(w.material([2, -20, 0]), Some(Material::CraftingTable));
            assert_eq!(w.material([4, -20, 0]), Some(Material::Furnace));
            assert!(s.thermal.contains_key(&[4, -20, 0]));
            assert!(!w.solid(dest));
            assert_eq!(s.count(Item::CobblestoneSlab), 1);
            s.save(&w, &p).unwrap();
            assert_eq!(std::fs::read(&p).unwrap(), saved);
        }
    }
}
