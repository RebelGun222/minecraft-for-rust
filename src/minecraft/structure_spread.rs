//! Potential structure chunk for the verified Java random-spread primitive.
//! A candidate can still fail frequency, exclusion, biome, height and piece checks.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Spread {
    Linear,
    Triangular,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RandomSpread {
    spacing: i32,
    separation: i32,
    salt: i32,
    spread: Spread,
}

impl RandomSpread {
    /// Validated settings accepted by vanilla's placement codec.
    pub fn new(spacing: i32, separation: i32, salt: i32, spread: Spread) -> Option<Self> {
        (separation >= 0 && spacing > separation && spacing <= 4096 && salt >= 0)
            .then_some(Self { spacing, separation, salt, spread })
    }

    /// The one potential position in the spacing grid cell containing [x,z].
    pub fn potential_chunk(self, world_seed: i64, [x, z]: [i32; 2]) -> [i32; 2] {
        let grid = [x.div_euclid(self.spacing), z.div_euclid(self.spacing)];
        let seed = world_seed
            .wrapping_add(i64::from(grid[0]).wrapping_mul(341_873_128_712))
            .wrapping_add(i64::from(grid[1]).wrapping_mul(132_897_987_541))
            .wrapping_add(i64::from(self.salt));
        let mut rng = Legacy48::new(seed);
        grid.map(|i| {
            i.wrapping_mul(self.spacing)
                .wrapping_add(self.spread.draw(&mut rng, (self.spacing - self.separation) as u32) as i32)
        })
    }
}

impl Spread {
    fn draw(self, rng: &mut Legacy48, bound: u32) -> u32 {
        let first = rng.bounded(bound);
        match self {
            Self::Linear => first,
            Self::Triangular => (first + rng.bounded(bound)) / 2,
        }
    }
}

/// A local stream: both axes share the same 48-bit LCG state. This is not
/// the xoroshiro generator used by modern noise and positional worldgen.
struct Legacy48(u64);

impl Legacy48 {
    const MULTIPLIER: u64 = 0x5deece66d;
    const MASK: u64 = (1 << 48) - 1;

    fn new(seed: i64) -> Self {
        Self((seed as u64 ^ Self::MULTIPLIER) & Self::MASK)
    }

    fn bounded(&mut self, bound: u32) -> u32 {
        let cutoff = (1u32 << 31) - ((1u32 << 31) % bound);
        loop {
            self.0 = self.0.wrapping_mul(Self::MULTIPLIER).wrapping_add(11) & Self::MASK;
            let sample = (self.0 >> 17) as u32;
            if bound.is_power_of_two() {
                return ((u64::from(sample) * u64::from(bound)) >> 31) as u32;
            }
            if sample < cutoff {
                return sample % bound;
            }
        }
    }
}

pub fn read_vanilla_spread(path:&std::path::Path)->anyhow::Result<std::collections::BTreeMap<String,RandomSpread>>{
    use anyhow::Context;
    let defs=crate::worldgen::jar_registry(path,"data/minecraft/worldgen/structure_set/")?;
    let mut result=std::collections::BTreeMap::new();
    for (name,v) in defs{
        let p=&v["placement"];
        match p["type"].as_str(){
            Some("minecraft:concentric_rings")=>continue, // separate verified subsystem
            Some("minecraft:random_spread")=>(),
            _=>anyhow::bail!("Unsupported placement in {name}"),
        }
        let spacing=p["spacing"].as_i64().and_then(|n|i32::try_from(n).ok()).context("Invalid placement spacing")?;
        let separation=p["separation"].as_i64().and_then(|n|i32::try_from(n).ok()).context("Invalid placement separation")?;
        let salt=p["salt"].as_i64().and_then(|n|i32::try_from(n).ok()).context("Invalid placement salt")?;
        let spread=match p["spread_type"].as_str(){
            None if p["spread_type"].is_null()=>Spread::Linear,
            Some("linear")=>Spread::Linear,
            Some("triangular")=>Spread::Triangular,
            _=>anyhow::bail!("Invalid spread type in {name}"),
        };
        result.insert(name,RandomSpread::new(spacing,separation,salt,spread).context("Invalid random-spread configuration")?);
    }
    Ok(result)
}

#[cfg(test)]
fn spread(s: &str) -> Spread {
    match s {
        "linear" => Spread::Linear,
        "triangular" => Spread::Triangular,
        _ => panic!("unknown random spread {s}"),
    }
}

#[test]
#[ignore = "uses the original Java random-spread oracle"]
fn vanilla_random_spread_potential_chunks_and_streams() {
    use std::collections::BTreeSet;
    let path = std::env::var_os("MC_STRUCTURE_SPREAD_FIXTURE").expect("Java oracle fixture path");
    let rows = std::fs::read_to_string(path).unwrap();
    let jar=std::env::var_os("MC_JAR").unwrap();
    let definitions=read_vanilla_spread(std::path::Path::new(&jar)).unwrap();
    assert_eq!(definitions.len(),20);
    let mut groups = BTreeSet::new();
    let mut count_chunk = 0;
    let mut count_offset = 0;
    let mut group = None;
    let mut rng = Legacy48::new(0);
    for row in rows.lines() {
        let f = row.split_ascii_whitespace().collect::<Vec<_>>();
        let i32_at = |i: usize| f[i].parse::<i32>().unwrap();
        match f[0] {
            "MC_SPREAD" => {
                assert_eq!(f.len(), 11);
                let expected=RandomSpread::new(i32_at(3), i32_at(4), i32_at(5), spread(f[2])).unwrap();
                let placement=if f[1].starts_with("synthetic_"){expected}else{definitions[&format!("minecraft:{}",f[1])]};
                assert_eq!(placement,expected,"wrong loaded registry definition for {}",f[1]);
                let seed = f[6].parse::<i64>().unwrap();
                assert_eq!(placement.potential_chunk(seed, [i32_at(7), i32_at(8)]), [i32_at(9), i32_at(10)], "{row}");
                groups.insert(f[1]);
                count_chunk += 1;
            }
            "MC_OFFSET" => {
                assert_eq!(f.len(), 5);
                let mode = spread(f[1]);
                let seed = f[2].parse::<i64>().unwrap();
                let bound = f[3].parse::<u32>().unwrap();
                let id = (mode, seed, bound);
                if group != Some(id) {
                    rng = Legacy48::new(seed);
                    group = Some(id);
                }
                assert_eq!(mode.draw(&mut rng, bound), f[4].parse::<u32>().unwrap(), "{row}");
                count_offset += 1;
            }
            _ => panic!("unknown oracle row {row}"),
        }
    }
    assert_eq!(groups.len(), 26);
    assert_eq!(count_chunk, 8190);
    assert_eq!(count_offset, 3060);
}

#[test]
fn rejects_settings_outside_java_codec_and_accepts_smallest_gap() {
    let mode = Spread::Linear;
    for (spacing, separation, salt) in [(0, 0, 0), (32, 32, 0), (32, -1, 0), (4097, 0, 0), (32, 8, -1)] {
        assert!(RandomSpread::new(spacing, separation, salt, mode).is_none());
    }
    let every_chunk = RandomSpread::new(1, 0, 0, mode).unwrap();
    assert_eq!(every_chunk.potential_chunk(i64::MIN, [i32::MIN, i32::MAX]), [i32::MIN, i32::MAX]);
}
