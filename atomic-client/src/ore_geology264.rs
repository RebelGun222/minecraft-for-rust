//! Complete approved dry U5/U6 standard ore passes from the pinned MIT
//! jtbirdsell/voxelcraft worldgen at 4ac206015d13bf7475ecbd3648a648ca767d7bae.
//! Only known Atomic pure stone host; no donor world conversion, no cave,
//! fluid, gravel, unsupported ore or raw-block vein stages.
use crate::{
    BlockAt, Cell, Material, World,
    ordinary_geology264::{self as u5, Rock},
};
use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType};
pub(crate) const MARKER: &str = "atomic-survival-geology-v15-u5-u6-seed42";
pub(crate) const STOCHASTIC_MARKER: &str =
    "atomic-survival-geology-v16-u5-u6-copper-lapis-seed42-ore-rng-v1";
pub(crate) const BOTTOM: i32 = -96;
pub(crate) const MIDDLE_BOTTOM: i32 = -64;
pub(crate) const WORLD_CHARGE_LIMIT: usize = 5 * 1024 * 1024 / 2; // reserve 1.5MiB of 4MiB for all non-world state.
const SIDE: i32 = 32;

struct Threshold(FastNoiseLite);
impl Threshold {
    fn new(seed: u64) -> Self {
        // Source Worldgen::new mk(9,NoiseType::OpenSimplex2,0.010,2).
        let mut n = FastNoiseLite::new();
        n.set_seed(Some(seed.wrapping_add(9) as i32));
        n.set_noise_type(Some(NoiseType::OpenSimplex2));
        n.set_frequency(Some(0.010));
        n.set_fractal_type(Some(FractalType::FBm));
        n.set_fractal_octaves(Some(2));
        Self(n)
    }
    fn top(&self, x: i32, z: i32) -> i32 {
        10 + (self.0.get_noise_2d(x as f32, z as f32) * 5.).round() as i32
    }
}
#[derive(Clone, Copy)]
struct Pass {
    salt: u64,
    cs: i32,
    reach: i32,
    normal: Rock,
    deep: Rock,
    lo: i32,
    peak: i32,
    hi: i32,
    pm: i32,
    extra: i32,
}
const PASSES: [Pass; 4] = [
    Pass {
        salt: 0xC0A1,
        cs: 10,
        reach: 4,
        normal: Rock::Coal,
        deep: Rock::DeepCoal,
        lo: 40,
        peak: 96,
        hi: 140,
        pm: 130,
        extra: 3,
    },
    Pass {
        salt: 0x1207,
        cs: 10,
        reach: 4,
        normal: Rock::Iron,
        deep: Rock::DeepIron,
        lo: 3,
        peak: 20,
        hi: 56,
        pm: 115,
        extra: 2,
    },
    Pass {
        salt: 0x901D,
        cs: 14,
        reach: 4,
        normal: Rock::Gold,
        deep: Rock::DeepGold,
        lo: 3,
        peak: 12,
        hi: 44,
        pm: 55,
        extra: 2,
    },
    Pass {
        salt: 0xD1A3,
        cs: 16,
        reach: 4,
        normal: Rock::Diamond,
        deep: Rock::DeepDiamond,
        lo: 3,
        peak: 7,
        hi: 22,
        pm: 42,
        extra: 2,
    },
];
// New passes use the identical source settings and original relative order.
// Preserve all old v15 classifications in its own constructor.
const COPPER: Pass = Pass {
    salt: 0xC0FF,
    cs: 12,
    reach: 5,
    normal: Rock::Copper,
    deep: Rock::DeepCopper,
    lo: 0,
    peak: 48,
    hi: 96,
    pm: 95,
    extra: 3,
};
const LAPIS: Pass = Pass {
    salt: 0x1A21,
    cs: 14,
    reach: 4,
    normal: Rock::Lapis,
    deep: Rock::DeepLapis,
    lo: 3,
    peak: 14,
    hi: 44,
    pm: 62,
    extra: 2,
};
// Emerald source pass is mountain-gated and its lower activation bound y96
// (wy<=96 rejects; radius is always one), hence no cell at source y<=95
// can be written even if a mountain candidate exists. No climate inferred.
fn tri(wy: i32, lo: i32, peak: i32, hi: i32) -> f32 {
    if wy <= lo || wy >= hi {
        return 0.;
    }
    if wy <= peak {
        (wy - lo) as f32 / (peak - lo).max(1) as f32
    } else {
        (hi - wy) as f32 / (hi - peak).max(1) as f32
    }
}
fn ore_gate(wy: i32, p: Pass, h: u32) -> Option<i32> {
    let w = tri(wy, p.lo, p.peak, p.hi);
    if w <= 0. || (h % 1000) as f32 >= w * p.pm as f32 {
        return None;
    }
    Some(1 + (h >> 11) as i32 % p.extra.max(1))
}
// Explicit Atomic host policy: preserve every geological variant position.
fn host(b: Rock) -> bool {
    b == Rock::Stone
}
fn stamp_ore(
    rocks: &mut [Rock],
    origin: Cell,
    center: Cell,
    r: i32,
    h: u32,
    p: Pass,
    boundary: &Threshold,
) {
    let [ox, oy, oz] = origin;
    let [ex, ey, ez] = center;
    let r = r.max(1);
    for dz in -r..=r {
        for dy in -r..=r {
            for dx in -r..=r {
                let v = (dx * dx + dy * dy + dz * dz) as f32 / (r * r) as f32;
                let jitter =
                    (u5::hash3(h as u64 ^ 0xABE, ex + dx, ey + dy, ez + dz) & 0xff) as f32 / 255.;
                if v > 1. + (jitter - 0.5) * 0.4 {
                    continue;
                }
                let (lx, ly, lz) = (ex + dx - ox, ey + dy - oy, ez + dz - oz);
                if !(0..SIDE).contains(&lx) || !(0..SIDE).contains(&ly) || !(0..SIDE).contains(&lz)
                {
                    continue;
                }
                let at = u5::index(lx, ly, lz);
                if host(rocks[at]) {
                    rocks[at] = if ey + dy < boundary.top(ex + dx, ez + dz) {
                        p.deep
                    } else {
                        p.normal
                    };
                }
            }
        }
    }
}
fn selected_pass(rocks: &mut [Rock], seed: u64, origin: Cell, p: Pass, boundary: &Threshold) {
    let [ox, oy, oz] = origin;
    let (cs, reach) = (p.cs, p.reach);
    for cz in (oz - reach).div_euclid(cs)..=(oz + SIDE + reach).div_euclid(cs) {
        for cy in (oy - reach).div_euclid(cs)..=(oy + SIDE + reach).div_euclid(cs) {
            for cx in (ox - reach).div_euclid(cs)..=(ox + SIDE + reach).div_euclid(cs) {
                let (ex, ey, ez, h) = u5::cell_feature(seed, p.salt, cx, cy, cz, cs);
                if let Some(r) = ore_gate(ey, p, h) {
                    stamp_ore(rocks, origin, [ex, ey, ez], r, h, p, boundary);
                }
            }
        }
    }
}
fn chunk_variant(seed: u64, origin: Cell, stochastic: bool) -> Vec<Rock> {
    let boundary = Threshold::new(seed);
    let mut rock = u5::variant_mask(seed, origin, |ex, ey, ez, h| {
        if ey < boundary.top(ex, ez) + 4 {
            Rock::Tuff
        } else {
            match (h >> 9) % 3 {
                0 => Rock::Granite,
                1 => Rock::Diorite,
                _ => Rock::Andesite,
            }
        }
    });
    for (i, p) in PASSES.into_iter().enumerate() {
        if stochastic && i == 2 {
            selected_pass(&mut rock, seed, origin, COPPER, &boundary);
        }
        if stochastic && i == 3 {
            selected_pass(&mut rock, seed, origin, LAPIS, &boundary);
        }
        selected_pass(&mut rock, seed, origin, p, &boundary);
    }
    rock
}
#[cfg(test)]
fn layer(seed: u64, y: i32, width: i32) -> Vec<Rock> {
    layer_variant(seed, y, width, false)
}
fn layer_variant(seed: u64, y: i32, width: i32, stochastic: bool) -> Vec<Rock> {
    let raw = chunk_variant(seed, [0, y, 0], stochastic);
    let mut out = Vec::with_capacity((width * width * SIDE) as usize);
    for z in 0..width {
        for ly in 0..SIDE {
            for x in 0..width {
                out.push(raw[u5::index(x, ly, z)]);
            }
        }
    }
    out
}
pub(crate) fn populate(world: &mut World) -> Result<(), crate::Failure> {
    populate_variant(world, false)
}
pub(crate) fn populate_stochastic(world: &mut World) -> Result<(), crate::Failure> {
    populate_variant(world, true)
}
fn populate_variant(world: &mut World, stochastic: bool) -> Result<(), crate::Failure> {
    // Exact vetted key→cube/static state binding. No "unknown=>stone" fallback.
    let shared = |key| u5::shared_entry(key);
    let ore = |key: &str| {
        if !crate::ordinary_ores264::admitted(key) {
            return Err("Missing declared ordinary ore mechanic");
        }
        crate::ordinary_ores264::cube(key)
            .map(BlockAt::Shared)
            .ok_or("Missing declared ordinary ore cube")
    };
    for key in ["minecraft:coal_ore", "minecraft:iron_ore"] {
        if !crate::ordinary_ores264::admitted(key) {
            return Err("Missing declared legacy ore mechanic".into());
        }
    }
    let mut mapped = vec![
        BlockAt::Legacy(Material::Stone),
        shared("minecraft:granite")?,
        shared("minecraft:diorite")?,
        shared("minecraft:andesite")?,
        shared("minecraft:tuff")?,
        BlockAt::Legacy(Material::CoalOre),
        BlockAt::Legacy(Material::IronOre),
        ore("minecraft:gold_ore")?,
        ore("minecraft:diamond_ore")?,
        ore("minecraft:emerald_ore")?,
        ore("minecraft:deepslate_coal_ore")?,
        ore("minecraft:deepslate_iron_ore")?,
        ore("minecraft:deepslate_gold_ore")?,
        ore("minecraft:deepslate_diamond_ore")?,
        ore("minecraft:deepslate_emerald_ore")?,
    ];
    if stochastic {
        for key in [
            "minecraft:copper_ore",
            "minecraft:deepslate_copper_ore",
            "minecraft:lapis_ore",
            "minecraft:deepslate_lapis_ore",
        ] {
            mapped.push(BlockAt::Shared(
                crate::ordinary_stochastic_ore264::cube(key)
                    .ok_or("missing verified stochastic ore cube")?,
            ));
        }
    }
    // Existing upper U5 is untouched. Exact dimensions selected before data.
    let layers = [
        (32, 32, layer_variant(u5::SEED, 32, 32, stochastic)),
        (0, 16, layer_variant(u5::SEED, 0, 16, stochastic)),
    ];
    for (oy, width, _) in &layers {
        for z in 0..*width {
            for y in 0..SIDE {
                for x in 0..*width {
                    if world.solid([x - 16, oy + y - 96, z - 16]) {
                        return Err("Unexpected occupied ore-geology input".into());
                    }
                }
            }
        }
    }
    // Exact original upper U5 remains underlying classification. Only
    // confirmed stone-host ore writes may replace legacy stone; never the
    // authored old starter stone. The fixed seed source does not hit it.
    let upper = layer_variant(u5::SEED, 64, 32, stochastic);
    let mut upper_edits = Vec::new();
    let mut n = 0;
    for z in 0..SIDE {
        for y in 0..SIDE {
            for x in 0..SIDE {
                let cell = [x - 16, y - 32, z - 16];
                let r = upper[n];
                n += 1;
                if r as u8 >= Rock::Coal as u8 {
                    if cell == [4, -1, 3] || world.material(cell) != Some(Material::Stone) {
                        return Err("Upper ore conflicts with protected prior stone/variant".into());
                    }
                    upper_edits.push((cell, mapped[r as usize]));
                }
            }
        }
    }
    world.ore_geology = true;
    world.stochastic_ore_geology = stochastic;
    for (cell, block) in upper_edits {
        if !world.set(cell, false) || !world.blocks.insert(cell, Some(block)) {
            return Err("Invalid upper ore write".into());
        }
    }
    for (oy, width, rocks) in layers {
        let mut n = 0;
        for z in 0..width {
            for y in 0..SIDE {
                for x in 0..width {
                    let cell = [x - 16, oy + y - 96, z - 16];
                    if !world.allowed(cell)
                        || !world.blocks.insert(cell, Some(mapped[rocks[n] as usize]))
                    {
                        return Err("Invalid ore-geology insertion".into());
                    }
                    n += 1;
                }
            }
        }
    }
    if world.blocks.encoded_charge() > WORLD_CHARGE_LIMIT {
        return Err("Ore world exceeds future save budget".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    #[test]
    fn stochastic_mask_matches_all_six_original_donor_extents_and_exact_world(){
        let expected:serde_json::Value=serde_json::from_str(include_str!("../../tools/worldgen-probe264/u6_stochastic_expected.json")).unwrap();
        let (w,s)=crate::survival::Survival::new_ordinary_v16().unwrap();
        assert!(w.ore_geology&&w.stochastic_ore_geology);
        assert!(s.slots.iter().chain(s.storage.iter()).all(Option::is_none));
        assert_eq!(w.cells().count(),74762);
        let mut copper=0;
        for seed in [42,43]{
            for (oy,width) in [(64,32),(32,32),(0,16)]{
                let digest=expected["seeds"][seed.to_string()][format!("{oy}/{width}")]["admitted_sha256"].as_str().unwrap();
                let raw=layer_variant(seed,oy,width,true);
                assert_eq!(format!("{:x}",Sha256::digest(raw.iter().map(|r|*r as u8).collect::<Vec<_>>())),digest);
                if seed!=42{continue}
                let mut actual=vec![];
                for z in 0..width{for y in 0..32{for x in 0..width{
                    let c=[x-16,oy+y-96,z-16];
                    let code=match w.block_at(c).unwrap(){
                        BlockAt::Legacy(Material::Stone)=>Rock::Stone as u8,
                        BlockAt::Legacy(Material::CoalOre)=>Rock::Coal as u8,
                        BlockAt::Legacy(Material::IronOre)=>Rock::Iron as u8,
                        BlockAt::Shared(c)=>match c.java_key(){
                            "minecraft:granite"=>Rock::Granite as u8,
                            "minecraft:diorite"=>Rock::Diorite as u8,
                            "minecraft:andesite"=>Rock::Andesite as u8,
                            "minecraft:tuff"=>Rock::Tuff as u8,
                            "minecraft:gold_ore"=>Rock::Gold as u8,
                            "minecraft:diamond_ore"=>Rock::Diamond as u8,
                            "minecraft:emerald_ore"=>Rock::Emerald as u8,
                            "minecraft:deepslate_coal_ore"=>Rock::DeepCoal as u8,
                            "minecraft:deepslate_iron_ore"=>Rock::DeepIron as u8,
                            "minecraft:deepslate_gold_ore"=>Rock::DeepGold as u8,
                            "minecraft:deepslate_diamond_ore"=>Rock::DeepDiamond as u8,
                            "minecraft:deepslate_emerald_ore"=>Rock::DeepEmerald as u8,
                            "minecraft:copper_ore"=>{copper+=1;Rock::Copper as u8},
                            "minecraft:deepslate_copper_ore"=>Rock::DeepCopper as u8,
                            "minecraft:lapis_ore"=>Rock::Lapis as u8,
                            "minecraft:deepslate_lapis_ore"=>Rock::DeepLapis as u8,
                            k=>panic!("unverified generated {k}"),
                        },
                        _=>panic!("unverified underlying cell {c:?}"),
                    };
                    actual.push(code);
                }}}
                assert_eq!(format!("{:x}",Sha256::digest(actual)),digest);
            }
        }
        assert_eq!(copper,71);
        assert_eq!(w.cells().filter(|&c|matches!(w.block_at(c),Some(BlockAt::Shared(x)) if matches!(x.java_key(),"minecraft:lapis_ore"|"minecraft:deepslate_lapis_ore"|"minecraft:deepslate_copper_ore"))).count(),0);
    }
    #[test]
    fn exact_independent_middle_and_lower_masks_and_seed_change() {
        for (seed, y, width, sha) in [
            (
                42,
                64,
                32,
                "944b7cc126976cf777ea2bca92be657bf7dc3499994e09cbccd9cf64c8a57983",
            ),
            (
                43,
                64,
                32,
                "ea4a541298a651ba0d6fe6eabfe2d8f4fc99d6b3400b1db4df6aed275dbe365a",
            ),
            (
                42,
                32,
                32,
                "7c5fd87ab07934ecfaa756f40097030635fbc6be2d17127e0bd3e720f11c4252",
            ),
            (
                42,
                0,
                16,
                "5b1e1cc99af1ea9ec9ce4242492c948b8aaf1655625553e53544e95a0a974e5f",
            ),
            (
                43,
                32,
                32,
                "d4bbb70332bb53ea0e6c864673f6961dfdc2f1a345fd2457fc00175235c7411c",
            ),
            (
                43,
                0,
                16,
                "2d948d03f54a4e10ab1af73f519e582ca0bb5a9a355ea7fa6fdc00484db1511d",
            ),
        ] {
            let actual = layer(seed, y, width);
            assert_eq!(
                format!(
                    "{:x}",
                    Sha256::digest(actual.iter().map(|&r| r as u8).collect::<Vec<_>>())
                ),
                sha
            );
        }
    }
    #[test]
    fn actual_v15_writer_matches_all_three_source_layers_and_is_compact_reloadable() {
        use crate::survival::Survival;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("v15.json");
        let start = std::time::Instant::now();
        let (frozen,legacy)=Survival::new_ordinary_v15().unwrap();
        legacy.save(&frozen,&p).unwrap();
        let created = start.elapsed();
        let source = std::fs::read(&p).unwrap();
        assert!(source.len() <= 4 * 1024 * 1024);
        if let Some(path) = std::env::var_os("ATOMIC_TEST_EXPORT_GEOLOGY_V15") {
            use std::io::Write;
            std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(path)
                .unwrap()
                .write_all(&source)
                .unwrap();
        }
        let doc: serde_json::Value = serde_json::from_slice(&source).unwrap();
        assert_eq!(doc["version"], 15);
        assert_eq!(doc["world"]["version"], 12);
        assert_eq!(doc["world"]["survival_format"], MARKER);
        assert!(
            !doc["world"]["materials"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r[0][1].as_i64().unwrap() < 0 && r[1] == "stone")
        );
        let start = std::time::Instant::now();
        let (mut w, s) = Survival::open(&p).unwrap();
        let opened = start.elapsed();
        assert!(s.slots.iter().chain(s.storage.iter()).all(Option::is_none));
        assert!(s.drops.is_empty());
        assert_eq!(w.cells().count(), 74762);
        assert!(w.ore_geology && w.deep_geology);
        assert_eq!(w.void_y(), -100.);
        assert!(w.allowed([-1, -96, -1]) && !w.allowed([0, -65, 0]) && !w.allowed([-1, -97, -1]));
        assert_eq!(w.material([4, -1, 3]), Some(Material::Stone));
        assert_eq!(w.material([0, -1, 5]), Some(Material::Stone));
        for (oy, width, digest) in [
            (
                64,
                32,
                "944b7cc126976cf777ea2bca92be657bf7dc3499994e09cbccd9cf64c8a57983",
            ),
            (
                32,
                32,
                "7c5fd87ab07934ecfaa756f40097030635fbc6be2d17127e0bd3e720f11c4252",
            ),
            (
                0,
                16,
                "5b1e1cc99af1ea9ec9ce4242492c948b8aaf1655625553e53544e95a0a974e5f",
            ),
        ] {
            let mut raw = Vec::new();
            for z in 0..width {
                for y in 0..32 {
                    for x in 0..width {
                        let r = match w.block_at([x - 16, oy + y - 96, z - 16]).unwrap() {
                            BlockAt::Legacy(Material::Stone) => Rock::Stone,
                            BlockAt::Legacy(Material::CoalOre) => Rock::Coal,
                            BlockAt::Legacy(Material::IronOre) => Rock::Iron,
                            BlockAt::Shared(c) => match c.java_key() {
                                "minecraft:granite" => Rock::Granite,
                                "minecraft:diorite" => Rock::Diorite,
                                "minecraft:andesite" => Rock::Andesite,
                                "minecraft:tuff" => Rock::Tuff,
                                "minecraft:gold_ore" => Rock::Gold,
                                "minecraft:diamond_ore" => Rock::Diamond,
                                "minecraft:emerald_ore" => Rock::Emerald,
                                "minecraft:deepslate_coal_ore" => Rock::DeepCoal,
                                "minecraft:deepslate_iron_ore" => Rock::DeepIron,
                                "minecraft:deepslate_gold_ore" => Rock::DeepGold,
                                "minecraft:deepslate_diamond_ore" => Rock::DeepDiamond,
                                "minecraft:deepslate_emerald_ore" => Rock::DeepEmerald,
                                _ => panic!("unexpected source cube"),
                            },
                            _ => panic!("unexpected source material"),
                        };
                        raw.push(r as u8);
                    }
                }
            }
            assert_eq!(format!("{:x}", Sha256::digest(&raw)), digest);
            if oy == 64 {
                for b in &mut raw {
                    if *b >= Rock::Coal as u8 {
                        *b = Rock::Stone as u8;
                    }
                }
                assert_eq!(
                    format!("{:x}", Sha256::digest(&raw)),
                    "db445d019b6b20d30aef356da0367cd0928fd56a367ad6001add7e2bd03e8a13"
                );
            }
        }
        let start = std::time::Instant::now();
        s.save(&w, &p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), source);
        eprintln!(
            "Atomic v15 save {} bytes charge={} create={created:?} reopen={opened:?} save={:?}",
            source.len(),
            w.blocks.encoded_charge(),
            start.elapsed()
        );
        // Mine/replace are tested in the ordinary controller suite; removal
        // here proves source geometry is materialized, not regenerated.
        assert!(w.set([-5, -2, 11], false));
        assert!(w.set([11, -60, 5], false));
        s.save(&w, &p).unwrap();
        let edited = std::fs::read(&p).unwrap();
        for _ in 0..2 {
            let (w, s) = Survival::open(&p).unwrap();
            assert!(!w.solid([-5, -2, 11]) && !w.solid([11, -60, 5]));
            s.save(&w, &p).unwrap();
            assert_eq!(std::fs::read(&p).unwrap(), edited);
        }
        let frozen = dir.path().join("v14.json");
        let (old, os) = Survival::new_ordinary_v14().unwrap();
        os.save(&old, &frozen).unwrap();
        let oldbytes = std::fs::read(&frozen).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&oldbytes)),
            "a3cecd472b08728398877b250d874a68a02c28e64c130deba373ab56d0f90b8d"
        );
        let (old, os) = Survival::open(&frozen).unwrap();
        os.save(&old, &frozen).unwrap();
        assert_eq!(std::fs::read(&frozen).unwrap(), oldbytes);
        assert!(!old.ore_geology && !old.allowed([-1, -33, -1]));
        assert!(s.save(&w, &frozen).is_err());
        assert!(os.save(&old, &p).is_err());
        assert_eq!(std::fs::read(&frozen).unwrap(), oldbytes);
        assert_eq!(std::fs::read(&p).unwrap(), edited);
        for bad in 0..5 {
            let mut forged = doc.clone();
            match bad {
                0 => forged["version"] = 14.into(),
                1 => forged["world"]["version"] = 11.into(),
                2 => forged["world"]["survival_format"] = u5::MARKER.into(),
                3 => forged["world"]["blocks"][0] = serde_json::json!([0, -65, 0]),
                _ => forged["world"]["blocks"][0] = serde_json::json!([-1, -97, -1]),
            }
            let q = dir.path().join(format!("bad-{bad}.json"));
            let b = serde_json::to_vec(&forged).unwrap();
            std::fs::write(&q, &b).unwrap();
            assert!(Survival::open(&q).is_err());
            assert!(s.save(&w, &q).is_err());
            assert_eq!(std::fs::read(&q).unwrap(), b);
        }
    }
    #[test]
    fn v15_budget_refuses_unsaveable_placement_and_fits_maximum_bounded_nonworld_state() {
        use crate::{
            catalog::{Item, catalog},
            survival::{Stack, Survival},
        };
        // Independent maximum overhead accounting from actual pinned key/set
        // bounds. All ASCII canonical keys, signed coordinate tokens <=3.
        let registry = crate::registry264::registry();
        assert!(registry.item_keys().all(|k| k.is_ascii() && k.len() <= 48));
        let index: serde_json::Value =
            serde_json::from_slice(include_bytes!("../assets/recipe-index-26.4.json")).unwrap();
        let recipes = index["all"].as_object().unwrap();
        let smelting: Vec<_> = recipes
            .iter()
            .filter(|(_, v)| *v == "smelting")
            .map(|(k, _)| k.clone())
            .collect();
        assert_eq!(smelting.len(), 73);
        assert!(
            recipes
                .iter()
                .filter(|(_, v)| matches!(v.as_str(), Some("smelting" | "blasting" | "smoking")))
                .all(|(k, _)| k.is_ascii() && k.len() <= 57)
        );
        // Per drop <=128; per thermal station <=640 header/three slots +
        // 73 recipes *96; remaining inventory 36*128 and JSON keys 4096.
        let nonworld_max = 8192 * 128 + 64 * (640 + 73 * 96) + 36 * 128 + 4096;
        assert!(WORLD_CHARGE_LIMIT + nonworld_max < 4 * 1024 * 1024);
        let (mut w, mut s) = Survival::new_ordinary_v15().unwrap();
        // Prepared stress fixture, not a fresh-world or acquisition grant.
        for z in -16..-8 {
            for x in -16..-8 {
                s.slots[0] = Some(Stack {
                    item: Item::Furnace,
                    count: 1,
                    wear: 0,
                });
                assert!(s.place_against(&mut w, [x, 1, z], [x, 0, z], 0));
            }
        }
        assert_eq!(s.thermal.len(), 64);
        let cells = w
            .cells()
            .filter(|c| c[1] < 0 && w.material(*c) == Some(Material::Stone))
            .collect::<Vec<_>>();
        let mut denied = None;
        for c in cells {
            let anchor = [if c[0] == -16 { c[0] + 1 } else { c[0] - 1 }, c[1], c[2]];
            assert!(w.solid(anchor));
            assert!(w.set(c, false));
            if !w.place_against(c, anchor, Material::Wood) {
                denied = Some((c, anchor));
                break;
            }
        }
        let (target, anchor) = denied.expect("budget must refuse before exceeding cap");
        assert!(w.blocks.encoded_charge() <= WORLD_CHARGE_LIMIT);
        assert!(!w.solid(target));
        s.slots[0] = Some(Stack {
            item: Item::Log,
            count: 1,
            wear: 0,
        });
        assert!(!s.place_against(&mut w, target, anchor, 0));
        assert_eq!(s.slots[0].unwrap().count, 1);
        assert!(!w.solid(target));
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("budget.json");
        s.save(&w, &p).unwrap();
        let initial = std::fs::read(&p).unwrap();
        let mut doc: serde_json::Value = serde_json::from_slice(&initial).unwrap();
        let longest = registry.item_keys().max_by_key(|k| k.len()).unwrap();
        assert!(catalog().item_from_java(longest).is_some());
        // All 8192 allowed loose drops, 64 thermal companion states with
        // every distinct valid furnace recipe tally at max u32, 36 slots.
        let drop = serde_json::json!({"cell":[-16,-96,-16],"item":longest,"age":10});
        doc["drops"] = serde_json::Value::Array(vec![drop; 8192]);
        let tally = smelting
            .iter()
            .map(|k| serde_json::json!({"recipe":k,"count":u32::MAX}))
            .collect::<Vec<_>>();
        for station in doc["thermal"].as_array_mut().unwrap() {
            station[1]["used"] = serde_json::Value::Array(tally.clone());
        }
        let stock = serde_json::json!({"item":longest,"count":1,"wear":0});
        doc["slots"] = serde_json::Value::Array(vec![stock.clone(); 9]);
        doc["storage"] = serde_json::Value::Array(vec![stock; 27]);
        let bytes = serde_json::to_vec(&doc).unwrap();
        assert!(bytes.len() < 4 * 1024 * 1024);
        std::fs::write(&p, &bytes).unwrap();
        let (w, s) = Survival::open(&p).unwrap();
        assert!(w.blocks.encoded_charge() <= WORLD_CHARGE_LIMIT);
        assert_eq!(s.drops.len(), 8192);
        assert_eq!(s.thermal.len(), 64);
        s.save(&w, &p).unwrap();
        let after = std::fs::read(&p).unwrap();
        assert!(after.len() < 4 * 1024 * 1024);
        let (w, s) = Survival::open(&p).unwrap();
        s.save(&w, &p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), after);
        eprintln!(
            "Atomic v15 near-charge-limit stress {} bytes, world charge {}, overhead bound {nonworld_max}",
            after.len(),
            w.blocks.encoded_charge()
        );
    }
}
