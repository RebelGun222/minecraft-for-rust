//! Bounded first exploration window over the pinned MIT donor. The immutable field and gameplay
//! edits are separate: never serialize a synthetic starter or turn unrecognised blocks into air.
use super::{BlockAt, Cell, Failure, Material};
use atomic_voxelgen::{CHUNK_SIZE, Generator, SEA_LEVEL, WORLD_HEIGHT, block as b};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex, OnceLock},
};
mod stream;
pub(crate) use stream::WindowDelta;
pub(crate) const V2: u8 = stream::V2;
pub(crate) const R: i32 = 64;
pub(crate) const V: u8 = 1;
pub(crate) const CREATIVE: &str = "atomic-exploration-creative-v9";
pub(crate) const SURVIVAL: &str = "atomic-exploration-survival-v17";
const N: usize = (R * 2) as usize;
const MAX_EDITS: usize = 16384;
const DIR: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];
pub(crate) fn within([x, y, z]: Cell) -> bool {
    (-R..R).contains(&x)
        && (-R..R).contains(&z)
        && (-SEA_LEVEL..WORLD_HEIGHT - SEA_LEVEL).contains(&y)
}
/// Bounds for a persisted descriptor. V1 retains the exact old finite geometry.
pub(crate) fn within_version(version: u8, [x, y, z]: Cell) -> bool {
    match version {
        V => within([x, y, z]),
        V2 => {
            (-stream::LIMIT..stream::LIMIT).contains(&x)
                && (-stream::LIMIT..stream::LIMIT).contains(&z)
                && (-SEA_LEVEL..WORLD_HEIGHT - SEA_LEVEL).contains(&y)
        }
        _ => false,
    }
}
fn index([x, y, z]: Cell) -> usize {
    ((y + SEA_LEVEL) as usize * N + (z + R) as usize) * N + (x + R) as usize
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Descriptor {
    pub(crate) version: u8,
    pub(crate) seed: i64,
    pub(crate) removed: Vec<Cell>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) pose: Option<SavedPose>,
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedPose {
    pub(crate) feet: [f32; 3],
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    pub(crate) flying: bool,
}
impl SavedPose {
    fn valid(self, version: u8) -> bool {
        let bound = match version {
            V => R,
            V2 => stream::LIMIT,
            _ => return false,
        } as f32;
        let [x, y, z] = self.feet;
        x.is_finite()
            && z.is_finite()
            && (if version == V {
                x.abs() < bound && z.abs() < bound
            } else {
                (-bound..bound).contains(&x) && (-bound..bound).contains(&z)
            })
            && (-97.99..160.).contains(&y)
            && self.yaw.is_finite()
            && (-1.55..=1.55).contains(&self.pitch)
    }
}
struct Base {
    ids: Vec<u16>,
    states: Vec<u8>,
    visible: Vec<Cell>,
}
impl Base {
    fn voxel(&self, c: Cell) -> (u16, u8) {
        if within(c) {
            let i = index(c);
            (self.ids[i], self.states[i])
        } else {
            (0, 0)
        }
    }
    fn new(seed: i64) -> Self {
        let g = Generator::new(seed);
        let n = N * N * WORLD_HEIGHT as usize;
        let mut out = Self {
            ids: vec![0; n],
            states: vec![0; n],
            visible: vec![],
        };
        for cy in 0..WORLD_HEIGHT / 32 {
            for cz in -R / 32..R / 32 {
                for cx in -R / 32..R / 32 {
                    let t = g.tile([cx, cy, cz]).expect("bounded window");
                    for y in 0..CHUNK_SIZE {
                        for z in 0..CHUNK_SIZE {
                            for x in 0..CHUNK_SIZE {
                                let c = [
                                    cx * 32 + x as i32,
                                    cy * 32 + y as i32 - SEA_LEVEL,
                                    cz * 32 + z as i32,
                                ];
                                let i = index(c);
                                (out.ids[i], out.states[i]) = t.get([x, y, z]).unwrap();
                            }
                        }
                    }
                }
            }
        }
        for y in -SEA_LEVEL..WORLD_HEIGHT - SEA_LEVEL {
            for z in -R..R {
                for x in -R..R {
                    let c = [x, y, z];
                    let id = out.ids[index(c)];
                    if id != b::AIR
                        && DIR.iter().any(|d| {
                            let n = [x + d[0], y + d[1], z + d[2]];
                            // Do not render cut faces on the four edges or underside of this finite window.
                            within(n) && !b::occludes(id, out.ids[index(n)])
                        })
                    {
                        out.visible.push(c);
                    }
                }
            }
        }
        out
    }
}
pub(crate) struct Terrain {
    seed: i64,
    base: Option<Arc<Base>>,
    stream: Option<stream::Stream>,
    removed: BTreeSet<Cell>,
    pub(crate) pose: Option<SavedPose>,
}
impl Terrain {
    pub(crate) fn load(d: Descriptor) -> Result<Self, Failure> {
        if d.pose.is_some_and(|p| !p.valid(d.version))
            || !matches!(d.version, V | V2)
            || d.removed.len() > MAX_EDITS
            || d.removed.iter().any(|&c| !within_version(d.version, c))
        {
            return Err("Unsupported terrain version or edit bounds".into());
        }
        let original = d.removed.len();
        let removed: BTreeSet<_> = d.removed.into_iter().collect();
        if removed.len() != original {
            return Err("Duplicate terrain edit".into());
        }
        if d.version == V2 {
            let s = stream::Stream::new(d.seed, d.pose.map_or([0., 0., 0.], |p| p.feet))?;
            s.raw_validation(removed.iter().copied(), |_, v| {
                if v.0 == b::AIR {
                    Err("Terrain edit removes a nonexistent block".into())
                } else {
                    Ok(())
                }
            })?;
            return Ok(Self {
                seed: d.seed,
                base: None,
                stream: Some(s),
                removed,
                pose: d.pose,
            });
        }
        // save validation and immediate reopen may require the same immutable field several times.
        // Keep precisely one reusable field, not an unbounded cache keyed on arbitrary input seeds.
        static CACHE: OnceLock<Mutex<Option<(i64, Arc<Base>)>>> = OnceLock::new();
        let mut cache = CACHE
            .get_or_init(|| Mutex::new(None))
            .lock()
            .map_err(|_| "Terrain cache unavailable")?;
        let base = match cache.as_ref() {
            Some((s, b)) if *s == d.seed => b.clone(),
            _ => {
                let base = Arc::new(Base::new(d.seed));
                *cache = Some((d.seed, base.clone()));
                base
            }
        };
        drop(cache);
        if removed.iter().any(|&c| base.voxel(c).0 == b::AIR) {
            return Err("Terrain edit removes a nonexistent block".into());
        }
        Ok(Self {
            seed: d.seed,
            base: Some(base),
            stream: None,
            removed,
            pose: d.pose,
        })
    }
    pub(crate) fn new(seed: i64) -> Result<Self, Failure> {
        Self::load(Descriptor {
            version: V,
            seed,
            removed: vec![],
            pose: None,
        })
    }
    pub(crate) fn new_streamed(seed: i64) -> Result<Self, Failure> {
        Self::load(Descriptor {
            version: V2,
            seed,
            removed: vec![],
            pose: None,
        })
    }
    pub(crate) fn version(&self) -> u8 {
        if self.stream.is_some() { V2 } else { V }
    }
    pub(crate) fn contains(&self, c: Cell) -> bool {
        within_version(self.version(), c)
    }
    pub(crate) fn resident_contains(&self, c: Cell) -> bool {
        self.stream
            .as_ref()
            .map_or_else(|| within(c), |s| s.resident(c))
    }
    pub(crate) fn resident_bounds(&self) -> [i32; 4] {
        self.stream.as_ref().map_or([-R, -R, R, R], |s| s.bounds())
    }
    pub(crate) fn stream_columns(&self) -> Vec<[i32; 2]> {
        self.stream.as_ref().map_or_else(
            || {
                (-R / 32..R / 32)
                    .flat_map(|x| (-R / 32..R / 32).map(move |z| [x, z]))
                    .collect()
            },
            |s| s.keys(),
        )
    }
    pub(crate) fn poll_stream_window(&mut self, feet: [f32; 3]) -> Option<WindowDelta> {
        self.stream.as_mut()?.poll(feet)
    }
    pub(crate) fn recenter_for_teleport(&mut self, feet: [f32; 3]) -> Result<(), Failure> {
        if let Some(s) = self.stream.as_mut() {
            s.recenter(feet)?;
        }
        Ok(())
    }
    pub(crate) fn validate_placements(&self, cells: &[Cell]) -> Result<(), Failure> {
        if let Some(s) = self.stream.as_ref() {
            s.raw_validation(cells.iter().copied(), |c, v| {
                if v.0 != b::AIR && !self.removed.contains(&c) {
                    return Err("Placed block overlaps unedited generated terrain".into());
                }
                Ok(())
            })
        } else if cells.iter().any(|&c| self.voxel(c).is_some()) {
            Err("Placed block overlaps unedited generated terrain".into())
        } else {
            Ok(())
        }
    }
    pub(crate) fn seed(&self) -> i64 {
        self.seed
    }
    pub(crate) fn doc(&self) -> Descriptor {
        if let Some(stream) = &self.stream {
            stream.probe_save();
        }
        Descriptor {
            version: self.version(),
            seed: self.seed,
            removed: self.removed.iter().copied().collect(),
            pose: self.pose,
        }
    }
    pub(crate) fn voxel(&self, c: Cell) -> Option<(u16, u8)> {
        let v = if let Some(s) = self.stream.as_ref() {
            s.voxel(c)?
        } else {
            self.base.as_ref()?.voxel(c)
        };
        (v.0 != b::AIR && !self.removed.contains(&c)).then_some(v)
    }
    pub(crate) fn remove(&mut self, c: Cell) -> bool {
        self.removed.len() < MAX_EDITS
            && self.resident_contains(c)
            && self.voxel(c).is_some()
            && self.removed.insert(c)
    }
    pub(crate) fn append_visible(&self, out: &mut Vec<Cell>) {
        if self.stream.is_some() {
            for k in self.stream_columns() {
                self.append_visible_column(k, out);
            }
            return;
        }
        let base = self.base.as_ref().expect("V1 base");
        out.extend(
            base.visible
                .iter()
                .filter(|c| !self.removed.contains(*c))
                .copied(),
        );
        for c in &self.removed {
            for d in DIR {
                let n = std::array::from_fn(|i| c[i] + d[i]);
                if self.voxel(n).is_some() {
                    out.push(n)
                }
            }
        }
    }
    pub(crate) fn append_visible_column(&self, k: [i32; 2], out: &mut Vec<Cell>) {
        if let Some(s) = self.stream.as_ref() {
            let Some(visible) = s.visible(k) else { return };
            out.extend(
                visible
                    .iter()
                    .filter(|c| !self.removed.contains(*c))
                    .copied(),
            );
        } else if let Some(base) = self.base.as_ref() {
            out.extend(
                base.visible
                    .iter()
                    .filter(|c| stream::column_key(**c) == k && !self.removed.contains(*c))
                    .copied(),
            );
        }
        // Removals in neighboring columns can expose this column. They are persisted
        // independently of window residency, so an evicted edit remains authoritative.
        // BTreeSet order is [x,y,z]; narrow by x to avoid scanning the global edit list.
        let x = k[0] * 32;
        let z = k[1] * 32;
        for c in self
            .removed
            .range([x - 1, i32::MIN, i32::MIN]..=[x + 32, i32::MAX, i32::MAX])
        {
            if !(z - 1..=z + 32).contains(&c[2]) {
                continue;
            }
            for d in DIR {
                let n = std::array::from_fn(|i| c[i] + d[i]);
                if stream::column_key(n) == k
                    && self.resident_contains(n)
                    && self.voxel(n).is_some()
                {
                    out.push(n);
                }
            }
        }
    }
}
pub(crate) fn mapped((id, s): (u16, u8)) -> BlockAt {
    // Resolve named data-table entries once, not once per AO sample or colliding cell.
    static CACHE: OnceLock<Vec<BlockAt>> = OnceLock::new();
    if s == 0 && id < 256 {
        CACHE.get_or_init(|| (0..256).map(|v| mapped_uncached(v, 0)).collect())[id as usize]
    } else {
        BlockAt::Native(id, s)
    }
}
fn mapped_uncached(id: u16, s: u8) -> BlockAt {
    if s == 0 {
        let mat = match id {
            b::STONE => Some(Material::Stone),
            b::GRASS => Some(Material::Grass),
            b::DIRT => Some(Material::Dirt),
            b::WOOD => Some(Material::Wood),
            b::COAL_ORE => Some(Material::CoalOre),
            b::IRON_ORE => Some(Material::IronOre),
            _ => None,
        };
        if let Some(m) = mat {
            return BlockAt::Legacy(m);
        }
        let java = match id {
            b::GRANITE => "minecraft:granite",
            b::DIORITE => "minecraft:diorite",
            b::ANDESITE => "minecraft:andesite",
            b::TUFF => "minecraft:tuff",
            b::DEEPSLATE => "minecraft:deepslate",
            b::CALCITE => "minecraft:calcite",
            b::COPPER_ORE => "minecraft:copper_ore",
            b::EMERALD_ORE => "minecraft:emerald_ore",
            b::GOLD_ORE => "minecraft:gold_ore",
            b::DIAMOND_ORE => "minecraft:diamond_ore",
            b::LAPIS_ORE => "minecraft:lapis_ore",
            b::DEEPSLATE_IRON_ORE => "minecraft:deepslate_iron_ore",
            b::DEEPSLATE_COAL_ORE => "minecraft:deepslate_coal_ore",
            b::DEEPSLATE_COPPER_ORE => "minecraft:deepslate_copper_ore",
            b::DEEPSLATE_EMERALD_ORE => "minecraft:deepslate_emerald_ore",
            b::DEEPSLATE_GOLD_ORE => "minecraft:deepslate_gold_ore",
            b::DEEPSLATE_DIAMOND_ORE => "minecraft:deepslate_diamond_ore",
            b::DEEPSLATE_LAPIS_ORE => "minecraft:deepslate_lapis_ore",
            _ => "",
        };
        if !java.is_empty() {
            if let Some(c) = crate::ordinary_shared264::cube(java)
                .or_else(|| crate::ordinary_ores264::cube(java))
                .or_else(|| crate::ordinary_stochastic_ore264::cube(java))
            {
                return BlockAt::Shared(c);
            }
        }
    }
    BlockAt::Native(id, s)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;
    #[test]
    fn ordinary_creative_seeded_field_and_removed_voxel_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("world.json");
        let mut w = World::for_exploration(42).unwrap();
        let find = |w: &World| {
            w.cells()
                .find(|&p| w.material(p) == Some(Material::Wood))
                .expect("real generated tree")
        };
        let log = find(&w);
        assert!(w.set(log, false));
        assert!(!w.solid(log));
        w.save_creative(&path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.len() < 2048);
        let loaded = World::open_creative(&path).unwrap();
        assert!(!loaded.solid(log));
        assert!(loaded.terrain.is_some());
        let other = World::for_exploration(43).unwrap();
        assert!(other.save_creative(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
    #[test]
    fn default_legacy_is_never_reseeded() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("old.json");
        World::starter().save_creative(&p).unwrap();
        let before = std::fs::read(&p).unwrap();
        assert!(World::open_creative(&p).unwrap().terrain.is_none());
        assert!(
            World::for_exploration(42)
                .unwrap()
                .save_creative(&p)
                .is_err()
        );
        assert_eq!(before, std::fs::read(&p).unwrap());
    }
    #[test]
    fn native_window_actual_content_changes_with_seed_and_contains_air_wood_foliage_water() {
        let t = Terrain::new(42).unwrap();
        let z = Terrain::new(43).unwrap();
        assert!(
            t.base.as_ref().unwrap().ids != z.base.as_ref().unwrap().ids,
            "two seeds produced an identical field"
        );
        for id in [
            b::WOOD,
            b::LEAVES,
            b::WATER,
            b::DIRT,
            b::GRASS,
            b::STONE,
            b::COAL_ORE,
        ] {
            assert!(t.base.as_ref().unwrap().ids.contains(&id), "missing {id}")
        }
        let below = t
            .base
            .as_ref()
            .unwrap()
            .ids
            .chunks_exact(N * N)
            .nth(30)
            .unwrap();
        assert!(below.contains(&b::AIR));
        assert!(
            t.base
                .as_ref()
                .unwrap()
                .visible
                .iter()
                .map(|c| c[1])
                .max()
                .unwrap()
                >= 9
        );
    }
}

#[cfg(test)]
mod gameplay {
    use super::*;
    use crate::{
        catalog::{Item, Station},
        survival::{Mining, Survival},
    };
    #[test]
    fn generated_tree_survival_mine_pick_up_craft_and_reopen() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("world.json");
        crate::survival_app::write_exploration_world(&path, -2026).unwrap();
        let (mut w, mut s) = Survival::open(&path).unwrap();
        let pos = w
            .cells()
            .find(|&c| w.material(c) == Some(Material::Wood))
            .expect("natural trunk");
        let acted = s.mine(&mut w, Some(pos), true, 0, 1000);
        assert!(matches!(acted, Mining::Broken));
        assert_eq!(s.pickup(pos.map(|p| p as f32 + 0.5), 100), 1);
        let i = crate::catalog::catalog()
            .recipes
            .iter()
            .position(|r| r.output == Item::Planks)
            .expect("registered planks");
        s.craft(i, Station::Hands).unwrap();
        assert_eq!(s.count(Item::Planks), 4);
        s.save(&w, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let j: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(j["version"], 17);
        assert_eq!(j["world"]["version"], 14);
        assert_eq!(j["world"]["terrain"]["seed"], -2026);
        let (w2, s2) = Survival::open(&path).unwrap();
        assert!(!w2.solid(pos));
        assert_eq!(s2.count(Item::Planks), 4);
    }
}

/// Observational frames only. No inputs, injected inventory or edits. Hard cap per world session.
pub(crate) struct FrameProbe {
    seed: Option<i64>,
    start: Option<[f32; 3]>,
    walked: bool,
}
impl FrameProbe {
    pub(crate) fn new(w: &crate::World) -> Self {
        Self {
            seed: if std::env::var("ATOMIC_GUI_PROBE").as_deref() == Ok("1") {
                w.terrain.as_ref().map(Terrain::seed)
            } else {
                None
            },
            start: None,
            walked: false,
        }
    }
    pub(crate) fn observe(&mut self, pos: [f32; 3]) {
        let Some(seed) = self.seed else { return };
        if let Some(s) = self.start {
            if !self.walked && (pos[0] - s[0]).hypot(pos[2] - s[2]) >= 0.25 {
                self.walked = true;
                eprintln!(
                    "Atomic seeded walk: {seed} {:.4} {:.4} {:.4}",
                    pos[0], pos[1], pos[2]
                )
            }
        } else {
            self.start = Some(pos);
            eprintln!(
                "Atomic seeded first frame: {seed} {:.4} {:.4} {:.4}",
                pos[0], pos[1], pos[2]
            );
        }
    }
}

/// Select a reproducible initial facing from the actual local landscape, not a spawn prop.
/// Prefer recognisable terrain in the first viewport over a leaf immediately against the
/// lens or an uninterrupted water plane. Ordinary input controls yaw from the next frame.
pub(crate) fn opening_angles(w: &crate::World, eye: macroquad::math::Vec3) -> (f32, f32) {
    use macroquad::math::vec3;
    if w.terrain.is_none() {
        return (0., -0.55);
    }
    if let Some(p) = w.terrain.as_ref().and_then(|t| t.pose) {
        return (p.yaw, p.pitch);
    }
    let mut best = (i32::MIN, 0f32, 0f32);
    for k in 0..24 {
        let yaw = k as f32 * std::f32::consts::TAU / 24.;
        let flat = vec3(yaw.sin(), 0., -yaw.cos());
        let right = vec3(yaw.cos(), 0., yaw.sin());
        for pitch in [-0.17f32, -0.29] {
            let forward = flat * pitch.cos() + vec3(0., pitch.sin(), 0.);
            let up = right.cross(forward);
            let mut score = 0i32;
            for dy in [-0.47f32, -0.19, 0.08, 0.38] {
                for dx in [-0.65f32, -0.32, 0., 0.32, 0.65] {
                    let dir = (forward + right * dx + up * dy).normalize();
                    let hit = (1..=112).find_map(|i| {
                        let t = i as f32 * 0.5;
                        let c = (eye + dir * t).floor().as_ivec3().to_array();
                        w.block_at(c).map(|b| (t, b))
                    });
                    let weight = if dx == 0. && dy.abs() < 0.2 { 3 } else { 1 };
                    let value = match hit {
                        Some((t, _)) if t < 2.5 => -35,
                        Some((_, BlockAt::Native(b::WATER | b::LAVA, _))) => -10,
                        Some((
                            _,
                            BlockAt::Legacy(
                                Material::Grass | Material::Wood | Material::Dirt | Material::Stone,
                            ),
                        )) => {
                            if dy < 0.2 {
                                12
                            } else {
                                6
                            }
                        }
                        Some((t, BlockAt::Native(b::LEAVES, _))) => {
                            if t >= 7. {
                                4
                            } else {
                                -5
                            }
                        }
                        Some((_, _)) => 3,
                        None if dy > 0. => 4,
                        None => -4,
                    };
                    score += weight * value;
                }
            }
            if score > best.0 {
                best = (score, yaw, pitch)
            }
        }
    }
    (best.1, best.2)
}
#[cfg(test)]
mod spawn_contract {
    use super::*;
    #[test]
    fn new_spawns_have_dry_ground_and_repeatable_facing() {
        for seed in [42, 43, -2026, 2] {
            let w = crate::World::for_exploration(seed).unwrap();
            let p = crate::movement::Player::spawn(&w);
            let [x, y, z] = p.position().to_array().map(|v| v.floor() as i32);
            assert!(!p.flying && y >= 0);
            assert!(
                w.collision_boxes([x, y, z])
                    .into_iter()
                    .all(|b| b.is_none())
            );
            assert!(
                w.collision_boxes([x, y - 1, z])
                    .into_iter()
                    .any(|b| b.is_some())
            );
            let angles = opening_angles(&w, p.eye());
            assert_eq!(angles, opening_angles(&w, p.eye()));
            println!("normal seeded spawn {seed} at [{x},{y},{z}] yaw/pitch {angles:?}");
        }
    }
}

pub(crate) fn native_collision(
    id: u16,
    state: u8,
    cell: Cell,
) -> [Option<crate::geometry::Aabb>; 4] {
    let mut out = [None; 4];
    for (dest, b) in out
        .iter_mut()
        .zip(atomic_voxelgen::block::solid_boxes(id, state))
    {
        *dest = crate::geometry::Aabb::new(
            [b[0], b[1], b[2]].map(f64::from),
            [b[3], b[4], b[5]].map(f64::from),
        )
        .map(|s| s.at(cell))
    }
    out
}
#[cfg(test)]
mod state_contracts {
    use super::*;
    #[test]
    fn backed_native_geometry_keeps_partial_and_passable_states() {
        let c = [2, 3, 4];
        for &(id, st) in &[
            (b::STONE_SLAB, b::SLAB_BOTTOM),
            (b::STONE_SLAB, b::SLAB_TOP),
            (b::STONE_SLAB, b::SLAB_DOUBLE),
            (b::STONE_STAIRS, 3),
            (b::WATER, 0),
            (b::POPPY, 0),
        ] {
            let want = b::solid_boxes(id, st);
            assert!(want.len() <= 4);
            let got: Vec<_> = native_collision(id, st, c).into_iter().flatten().collect();
            assert_eq!(want.len(), got.len());
            for (raw, actual) in want.iter().zip(got) {
                let corners = actual.endpoints();
                for side in 0..2 {
                    for axis in 0..3 {
                        assert_eq!(
                            corners[side][axis],
                            f64::from(raw[side * 3 + axis]) + f64::from(c[axis])
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn pose_and_angle_roundtrip_without_touching_invalid_file() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("world.json");
        let mut w = crate::World::for_exploration(42).unwrap();
        let p = crate::movement::Player::spawn(&w);
        p.remember(&mut w, 1.2, -0.15);
        w.save_creative(&path).unwrap();
        let reopened = crate::World::open_creative(&path).unwrap();
        assert_eq!(
            crate::movement::Player::for_opened_world(&reopened).position(),
            p.position()
        );
        assert_eq!(opening_angles(&reopened, p.eye()), (1.2, -0.15));
        let mut j: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        j["terrain"]["pose"]["feet"][0] = serde_json::Value::from(9999.);
        let corrupt = serde_json::to_vec(&j).unwrap();
        std::fs::write(&path, &corrupt).unwrap();
        assert!(crate::World::open_creative(&path).is_err());
        assert!(w.save_creative(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), corrupt);
    }
}

/// Optional authored/explicitly supplied local materials; no implicit game installation lookup.
/// Missing, corrupt and animated-strip PNGs stay visibly temporary rather than using stone.
pub(crate) const OPTIONAL_SURFACES: &[(u16, &str)] = &[
    (b::LEAVES, "block/oak_leaves.png"),
    (b::SAND, "block/sand.png"),
    (b::WATER, "block/water_still.png"),
    (b::SNOW, "block/snow.png"),
    (b::GRAVEL, "block/gravel.png"),
    (b::POPPY, "block/poppy.png"),
    (b::DANDELION, "block/dandelion.png"),
    (b::TALL_GRASS, "block/short_grass.png"),
    (b::FERN, "block/fern.png"),
    (b::RED_MUSHROOM, "block/red_mushroom.png"),
    (b::BROWN_MUSHROOM, "block/brown_mushroom.png"),
    (b::SUGAR_CANE, "block/sugar_cane.png"),
    (b::ICE, "block/ice.png"),
    (b::LAVA, "block/lava_still.png"),
];
pub(crate) fn surface_key(id: u16) -> Option<&'static str> {
    OPTIONAL_SURFACES.iter().find(|e| e.0 == id).map(|e| e.1)
}

// An ordinary testable route: no injected hill, damage, acceleration, teleports or inventory.
#[cfg(test)]
#[test]
fn ordinary_seed_42_sideways_route_reaches_a_real_dry_landing() {
    use macroquad::prelude::{Vec3, vec3};
    let world = crate::World::for_exploration(42).unwrap();
    for dt in [1. / 60., 1. / 30., 1. / 20.] {
        let mut player = crate::movement::Player::spawn(&world);
        let (yaw, _) = opening_angles(&world, player.eye());
        let direction = vec3(yaw.sin(), 0., -yaw.cos()).cross(Vec3::Y);
        let mut drop = 0.;
        let mut immersed = false;
        let mut landed = false;
        for _ in 0..(3. / dt) as usize {
            let before = player.position();
            player.tick_ordinary(&world, direction, false, dt);
            let now = player.position();
            drop += (before.y - now.y).max(0.);
            for offset in [0.1, 1.1] {
                let c = (now + Vec3::Y * offset).floor().as_ivec3().to_array();
                if matches!(
                    world.block_at(c),
                    Some(crate::BlockAt::Native(atomic_voxelgen::block::WATER, _))
                ) {
                    immersed = true;
                }
            }
            if crate::survival_app::dry_grounded(&player, &world) {
                if drop > 7. {
                    assert!(!immersed, "fixture enters water");
                    landed = true;
                    break;
                }
                drop = 0.;
                immersed = false;
            }
        }
        assert!(
            landed,
            "seed 42 no longer has the dry physical fall at dt={dt}"
        );
    }
}

#[cfg(test)]
mod stream_contract {
    use super::*;
    use std::time::{Duration, Instant};
    fn shift(t: &mut Terrain, feet: [f32; 3]) -> WindowDelta {
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            if let Some(d) = t.poll_stream_window(feet) {
                return d;
            }
            assert!(Instant::now() < deadline, "worker timed out");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    #[test]
    fn v2_evicted_edit_and_placement_validation_after_save_reopen() {
        let mut t = Terrain::new_streamed(2).unwrap();
        let mut v = Vec::new();
        t.append_visible_column([-2, -1], &mut v);
        let c = v
            .into_iter()
            .find(|&c| {
                t.voxel(c)
                    .is_some_and(|v| v.0 == b::DIRT || v.0 == b::STONE)
            })
            .unwrap();
        assert!(t.remove(c));
        assert!(t.voxel(c).is_none());
        assert!(t.validate_placements(&[c]).is_ok());
        let unedited = [c[0], -95, c[2]];
        assert!(t.voxel(unedited).is_some());
        let feet = [64., 15., 0.];
        let d = shift(&mut t, feet);
        assert!(d.removed.contains(&[-2, -1]));
        assert!(!t.resident_contains(c));
        assert!(t.contains(c));
        assert!(t.validate_placements(&[c]).is_ok());
        assert!(
            t.validate_placements(&[unedited]).is_err(),
            "evicted solid cannot become AIR on save validation"
        );
        t.pose = Some(SavedPose {
            feet,
            yaw: 0.,
            pitch: 0.,
            flying: true,
        });
        let bytes = serde_json::to_vec(&t.doc()).unwrap();
        let mut r = Terrain::load(serde_json::from_slice(&bytes).unwrap()).unwrap();
        assert_eq!(r.resident_bounds(), [0, -64, 128, 64]);
        assert_eq!(serde_json::to_vec(&r.doc()).unwrap(), bytes);
        assert!(r.validate_placements(&[c]).is_ok());
        let d = shift(&mut r, [0., 0., 0.]);
        assert!(d.added.contains(&[-2, -1]));
        assert!(r.resident_contains(c));
        assert!(r.voxel(c).is_none());
        assert!(r.voxel(unedited).is_some());
        let mut corrupt = r.doc();
        corrupt.removed.push([stream::LIMIT, 0, 0]);
        assert!(Terrain::load(corrupt).is_err());
    }
    #[test]
    fn v1_descriptor_bytes_and_pure_bounds_unchanged() {
        let bytes = br#"{"version":1,"seed":42,"removed":[]}"#;
        let mut t = Terrain::load(serde_json::from_slice(bytes).unwrap()).unwrap();
        assert_eq!(serde_json::to_vec(&t.doc()).unwrap(), bytes);
        assert_eq!(t.version(), V);
        assert!(t.contains([-64, 0, -64]));
        assert!(!t.contains([64, 0, 0]));
        assert!(t.poll_stream_window([0., 0., 0.]).is_none());
        assert_eq!(t.resident_bounds(), [-64, -64, 64, 64]);
        assert!(within_version(V2, [-8192, 0, -8192]));
        assert!(!within_version(V2, [8192, 0, 0]));
        assert!(!within_version(3, [0, 0, 0]));
    }
}
