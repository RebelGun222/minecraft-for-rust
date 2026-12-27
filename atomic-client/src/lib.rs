use image::{ImageFormat, RgbaImage, io::Reader};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, BufReader, Read, Write},
    path::Path,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    #[default]
    Y,
    Z,
}
impl Axis {
    pub fn from_hit(block: Cell, previous: Cell) -> Option<Self> {
        let d = std::array::from_fn(|i| (i64::from(previous[i]) - i64::from(block[i])).abs());
        match d {
            [1, 0, 0] => Some(Self::X),
            [0, 1, 0] => Some(Self::Y),
            [0, 0, 1] => Some(Self::Z),
            _ => None,
        }
    }

    pub(crate) fn component(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    pub(crate) fn state_id(self) -> &'static str {
        match self {
            Self::X => "axis=x",
            Self::Y => "axis=y",
            Self::Z => "axis=z",
        }
    }
}

pub type Cell = [i32; 3];
pub type Target = (Cell, Option<Cell>);
type Failure = Box<dyn std::error::Error>;

pub fn allowed([x, y, z]: Cell) -> bool {
    (-16..16).contains(&x) && (-8..32).contains(&y) && (-16..16).contains(&z)
}

pub mod controls264;
mod exploration264;
mod seeded_visual264;
mod hud_hybrid264;
mod hotbar_save264;
pub mod bulk_catalog;
mod catalog;
pub mod catalog_inventory;
mod client_nav;
mod crafting_grid;
pub mod crate_app;
pub mod crate_practice;
mod creative_palette;
mod container_probe264;
pub mod diagnostics;
mod ordinary_cube_replay264;
mod ordinary_hud264;
pub mod registry264;
pub mod thermal264;
pub mod loot264;
mod loot_program264;
// Separate reviewed candidate: no live Survival/container caller yet.
#[allow(dead_code)]
mod loot_uniform264;
mod loot_fingerprint264;
#[cfg(test)]
mod loot_reference264_tests;
pub mod harvest264;
mod ordinary_loot264;
mod ordinary_stations264;
mod ordinary_shared264;
mod ordinary_geology264;
mod ordinary_surface264;
mod ore_visual264;
mod mineral_icon264;
mod ordinary_ores264;
mod ore_geology264;
mod ore_rng264;
mod ordinary_stochastic_ore264;
pub mod offsets264;
pub mod shapes264;
pub mod recipe_index264;
mod furnace;
mod gate;
pub mod geometry;
pub use client_nav::{ClientView, ReturnChoice};
mod hotbar;
mod materials;
mod movement;
mod motion;
#[cfg(feature="motion-evidence")]
pub use motion::capture as capture_motion_evidence;
mod player_profile264;
mod armor264;
mod normal_crafting;
mod normal_inventory_view;
mod atelier264;
pub mod render_assets;
pub mod resource_packs;
pub mod rules;
mod sections;
pub mod shared_cubes;
mod slab_practice;
mod slab_practice_view;
mod stair_practice;
mod stair_practice_view;
pub use slab_practice_view::play_slab_practice;
pub use stair_practice_view::play_stair_practice;
mod survival;
use gate::{Gate, MAX_GATES};
use geometry::{Aabb, SlabKind, thin::Channel};
pub use materials::{Material, Tile};
use shared_cubes::{Channel as SharedChannel, CubeEntry, CubeRegistry};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorldDoc {
    #[serde(default,skip_serializing_if="Option::is_none")] terrain: Option<exploration264::Descriptor>,
    version: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    creative_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    survival_format: Option<String>,
    #[serde(default, skip_serializing_if="Option::is_none", deserialize_with="hotbar_save264::nonnull_optional")]
    creative_hotbar: Option<hotbar_save264::CreativeHotbar>,
    blocks: Vec<Cell>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    materials: Vec<(Cell, Material)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    wood_axes: Vec<(Cell, Axis)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    gates: Vec<(Cell, Gate)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    shared_cubes: Vec<(Cell, String)>,
}

const MAX_SHARED_CUBES: usize = 8192;

#[derive(Clone, Copy, PartialEq, Eq)]
enum WorldFormat {
    ExplorationSurvival,
    Ordinary,
    OrdinaryStations,
    OrdinaryShared,
    OrdinarySharedV13,
    OrdinaryGeologyV14,
    OrdinaryOreGeologyV15,
    OrdinaryStochasticOreV16,
    Creative,
    Mine,
}

#[derive(Clone, Copy)]
pub(crate) enum BlockAt {
    Native(u16,u8),
    Legacy(Material),
    Shared(&'static CubeEntry),
}

pub struct World {
    terrain:Option<exploration264::Terrain>,
    creative_hotbar:Option<hotbar_save264::CreativeHotbar>,
    deep_geology: bool,
    ore_geology: bool,
    stochastic_ore_geology: bool,
    blocks: sections::Sections,
    wood_axes: BTreeMap<Cell, Axis>,
    slabs: BTreeMap<Cell, SlabKind>,
    stairs: BTreeMap<Cell, stair_practice::State>,
    gates: BTreeMap<Cell, Gate>,
}

impl World {
    pub fn starter() -> Self {
        let mut blocks = sections::Sections::default();
        for x in -16..16 {
            for z in -16..16 {
                blocks.insert([x, 0, z], None);
            }
        }
        Self {
            terrain:None, creative_hotbar:None, deep_geology: false,
            ore_geology: false,
            stochastic_ore_geology: false,
            gates: BTreeMap::new(),
            blocks,
            wood_axes: BTreeMap::new(),
            slabs: BTreeMap::new(),
            stairs: BTreeMap::new(),
        }
    }

    pub fn for_exploration(seed:i64)->Result<Self,Failure>{
        let mut w=World::starter();w.blocks=sections::Sections::default();w.terrain=Some(exploration264::Terrain::new_streamed(seed)?);Ok(w)
    }
    pub fn create_exploration(path:&Path, seed:i64)->Result<(),Failure>{
        if path.try_exists()?{return Err("World already exists".into())}
        Self::for_exploration(seed)?.save_creative(path)
    }
    /// Read-only source descriptor for the Re-create World action. Unlike
    /// ordinary open, never create a starter when the selected file is absent.
    /// Both branches go through the exact existing production save validator.
    pub fn verified_recreate_seed(path:&Path,survival:bool)->Result<i64,Failure>{
        if !std::fs::symlink_metadata(path)?.file_type().is_file(){
            return Err("Not an ordinary named seed save".into());
        }
        if survival{return survival::Survival::verified_recreate_seed(path)}
        let bytes=read_existing_save(path,WORLD_SAVE_LIMIT)?.ok_or("Missing creative world")?;
        let doc:WorldDoc=serde_json::from_slice(&bytes)?;
        if doc.version!=9||doc.creative_format.as_deref()!=Some(exploration264::CREATIVE){
            return Err("Re-create requires a supported seeded creative save".into());
        }
        let world=Self::from_creative_document(doc)?;
        world.terrain.as_ref().map(exploration264::Terrain::seed).ok_or_else(||"Not a seeded creative save".into())
    }

    pub fn open(path: &Path) -> Result<Self, Failure> {
        match read_existing_save(path, WORLD_SAVE_LIMIT)? {
            Some(bytes) => {
                let doc: WorldDoc = serde_json::from_slice(&bytes)?;
                if doc.creative_format.as_deref() == Some(exploration264::CREATIVE) {
                    Self::from_creative_document(doc)
                } else {
                    Self::from_document(doc)
                }
            },
            None => Ok(Self::starter()),
        }
    }

    pub(crate) fn open_creative(path: &Path) -> Result<Self, Failure> {
        match read_existing_save(path, WORLD_SAVE_LIMIT)? {
            Some(bytes) => Self::from_creative_document(serde_json::from_slice(&bytes)?),
            None => Ok(Self::starter()),
        }
    }

    fn from_document(doc: WorldDoc) -> Result<Self, Failure> {
        Self::decode_document(doc, WorldFormat::Ordinary)
    }

    fn from_station_document(doc: WorldDoc) -> Result<Self, Failure> {
        Self::decode_document(doc, WorldFormat::OrdinaryStations)
    }
    fn from_shared_survival_document(doc: WorldDoc,extended:bool,geology:bool,ore_geology:bool,stochastic_ore_geology:bool) -> Result<Self, Failure> {
        Self::decode_document(doc,if stochastic_ore_geology{WorldFormat::OrdinaryStochasticOreV16}else if ore_geology{WorldFormat::OrdinaryOreGeologyV15}else if geology{WorldFormat::OrdinaryGeologyV14}else if extended{WorldFormat::OrdinarySharedV13}else{WorldFormat::OrdinaryShared})
    }
    fn from_creative_document(doc: WorldDoc) -> Result<Self, Failure> {
        Self::decode_document(doc, WorldFormat::Creative)
    }

    fn from_mine_document(doc: WorldDoc) -> Result<Self, Failure> {
        Self::decode_document(doc, WorldFormat::Mine)
    }

    fn decode_document(doc: WorldDoc, format: WorldFormat) -> Result<Self, Failure> {
        let exp_c=format==WorldFormat::Creative && doc.version==9 && doc.creative_format.as_deref()==Some(exploration264::CREATIVE) && doc.survival_format.is_none();
        let exp_s=format==WorldFormat::ExplorationSurvival && doc.version==14 && doc.survival_format.as_deref()==Some(exploration264::SURVIVAL) && doc.creative_format.is_none();
        let exp=exp_c||exp_s;
        if let Some(h)=&doc.creative_hotbar {
            if !exp_c || !doc.terrain.as_ref().is_some_and(|t|t.version==2) {
                return Err("Creative hotbar is only valid in V2 Creative saves".into())
            }
            h.restore()?;
        }
        if exp!=doc.terrain.is_some() || (format==WorldFormat::ExplorationSurvival&&!exp_s){return Err("Invalid exploration save identity".into())}
        let mineral = format == WorldFormat::Mine && doc.version == 5;
        let shared_v12 = format == WorldFormat::OrdinaryShared && doc.version == 9;
        let shared_v13 = format == WorldFormat::OrdinarySharedV13 && doc.version == 10;
        let stochastic_ore_geology=(format==WorldFormat::OrdinaryStochasticOreV16&&doc.version==13)||exp_s;
        let ore_geology=(format==WorldFormat::OrdinaryOreGeologyV15&&doc.version==12)||stochastic_ore_geology||exp_s;
        let geology = (format == WorldFormat::OrdinaryGeologyV14 && doc.version == 11)||ore_geology;
        let ordinary_shared=shared_v12||shared_v13||geology;
        let shared =
            (format == WorldFormat::Creative && matches!(doc.version, 6..=8)) || ordinary_shared;
        let supported = if matches!(format,WorldFormat::OrdinaryShared|WorldFormat::OrdinarySharedV13|WorldFormat::OrdinaryGeologyV14|WorldFormat::OrdinaryOreGeologyV15|WorldFormat::OrdinaryStochasticOreV16) {
            ordinary_shared
        } else {
            matches!(doc.version, 1..=4) || mineral || shared
        };
        if (!supported&&!exp)
            || (shared_v12 && doc.survival_format.as_deref() != Some("atomic-survival-shared-v12"))
            || (shared_v13 && doc.survival_format.as_deref() != Some("atomic-survival-shared-v13"))
            || (geology && !ore_geology && doc.survival_format.as_deref() != Some(ordinary_geology264::MARKER))
            || (ore_geology && !stochastic_ore_geology && doc.survival_format.as_deref()!=Some(ore_geology264::MARKER))
            || (!exp_s&&stochastic_ore_geology&&doc.survival_format.as_deref()!=Some(ore_geology264::STOCHASTIC_MARKER))
            || (!exp && !ordinary_shared && doc.survival_format.is_some())
            || (ordinary_shared && !doc.gates.is_empty())
            || (doc.version == 8 && doc.creative_format.as_deref() != Some("atomic-creative-v8"))
            || (!exp_c && doc.version != 8 && doc.creative_format.is_some())
            || (doc.version < 3 && !doc.wood_axes.is_empty())
            || doc.gates.len() > MAX_GATES
            || (doc.version < 4 && !doc.gates.is_empty())
            || (doc.version == 1 && !doc.materials.is_empty())
            || (!exp && !shared && !doc.shared_cubes.is_empty())
            || doc.shared_cubes.len() > MAX_SHARED_CUBES
            || doc.blocks.iter().any(|&cell| if exp {!doc.terrain.as_ref().is_some_and(|t|exploration264::within_version(t.version,cell))}else{!Self::allowed_for(cell,geology,ore_geology)})
        {
            return Err("Unsupported save version or coordinates".into());
        }
        let terrain=doc.terrain.map(exploration264::Terrain::load).transpose()?;
        if let Some(t)=&terrain { t.validate_placements(&doc.blocks)?; }
        let raw_block_count = doc.blocks.len();
        let blocks: BTreeSet<_> = doc.blocks.into_iter().collect();
        if raw_block_count != blocks.len() {
            return Err("Duplicate world occupancy".into());
        }
        let mut materials = BTreeMap::new();
        for (cell, kind) in doc.materials {
            if !blocks.contains(&cell)
                || (ore_geology&&cell[1]<0&&kind==Material::Stone)
                || (!mineral && kind.is_mineral_cube())
                || (kind.fast_station()
                    && !matches!(
                        format,
                        WorldFormat::ExplorationSurvival | WorldFormat::OrdinaryStations | WorldFormat::OrdinaryShared | WorldFormat::OrdinarySharedV13 | WorldFormat::OrdinaryGeologyV14 | WorldFormat::OrdinaryOreGeologyV15 | WorldFormat::OrdinaryStochasticOreV16
                    ))
                || materials.insert(cell, kind).is_some()
            {
                return Err("Invalid material in world save".into());
            }
        }
        let mut wood_axes = BTreeMap::new();
        for (cell, axis) in doc.wood_axes {
            if materials.get(&cell) != Some(&Material::Wood)
                || axis == Axis::Y
                || wood_axes.insert(cell, axis).is_some()
            {
                return Err("Invalid or duplicate log axis in world save".into());
            }
        }
        let mut gates = BTreeMap::new();
        for (c, g) in doc.gates {
            if c[1] < 1
                || materials.get(&c) != Some(&Material::OakFenceGate)
                || gates.insert(c, g).is_some()
            {
                return Err("Invalid or duplicate gate state in world save".into());
            }
        }
        if materials
            .iter()
            .any(|(c, m)| *m == Material::OakFenceGate && !gates.contains_key(c))
        {
            return Err("Missing gate state in world save".into());
        }
        let mut shared_cubes = BTreeMap::new();
        for (at, id) in doc.shared_cubes {
            let entry = CubeRegistry::embedded().by_atomic(&id).or_else(|| {
                if !ore_geology {return None;}
                let java=format!("minecraft:{}",id.strip_prefix("atomic:")?);
                crate::ordinary_ores264::cube(&java).or_else(|| stochastic_ore_geology.then(||crate::ordinary_stochastic_ore264::cube(&java)).flatten()).filter(|c|c.atomic_key()==id)
            }).ok_or("Unknown shared Creative block; original save was not changed")?;
            if !blocks.contains(&at)
                || (ordinary_shared && ordinary_shared264::cube(entry.java_key()).is_none() && !(ore_geology && crate::ordinary_ores264::admitted(entry.java_key())) && !(stochastic_ore_geology&&crate::ordinary_stochastic_ore264::admitted(entry.java_key())))
                || (shared_v12 && !ordinary_shared264::legacy(entry.java_key()))
                || (doc.version < entry.creative_version())
                || materials.contains_key(&at)
                || shared_cubes.insert(at, entry).is_some()
            {
                return Err(
                    "Invalid or duplicated shared Creative block; original save was not changed"
                        .into(),
                );
            }
        }
        let mut sections = sections::Sections::default();
        for cell in blocks {
            let block = materials
                .get(&cell)
                .copied()
                .map(BlockAt::Legacy)
                .or_else(|| shared_cubes.get(&cell).copied().map(BlockAt::Shared))
                .or_else(|| (ore_geology&&cell[1]<0).then_some(BlockAt::Legacy(Material::Stone)));
            sections.insert(cell, block);
        }
        if ore_geology&&sections.encoded_charge()>ore_geology264::WORLD_CHARGE_LIMIT{return Err("Ore world exceeds future save budget".into());}
        Ok(Self {
            terrain, creative_hotbar:doc.creative_hotbar, deep_geology: geology,
            ore_geology,
            stochastic_ore_geology,
            gates,
            blocks: sections,
            wood_axes,
            slabs: BTreeMap::new(),
            stairs: BTreeMap::new(),
        })
    }

    fn has_minerals(&self) -> bool {
        self.blocks.has_minerals()
    }

    fn document(&self) -> WorldDoc {
        let mut blocks = Vec::new();
        let mut materials = Vec::new();
        let mut shared_cubes = Vec::new();
        let mut shared_version = 0;
        for (cell, block) in self.blocks.snapshot() {
            blocks.push(cell);
            match block {
                None if self.ore_geology&&cell[1]<0=>materials.push((cell,Material::Grass)),
                None => {}
                Some(BlockAt::Legacy(Material::Stone)) if self.ore_geology&&cell[1]<0=>{}
                Some(BlockAt::Native(..))=>unreachable!("generated terrain is stored as a seed and edits"),
                Some(BlockAt::Legacy(kind)) => materials.push((cell, kind)),
                Some(BlockAt::Shared(entry)) => {
                    shared_version = shared_version.max(entry.creative_version());
                    shared_cubes.push((cell, entry.atomic_key().to_owned()))
                }
            }
        }
        WorldDoc {
            terrain:self.terrain.as_ref().map(|t|t.doc()),
            version: if self.terrain.is_some(){9}else if shared_version >= 6 {
                shared_version
            } else if self.has_minerals() {
                5
            } else if !self.gates.is_empty() {
                4
            } else if !self.wood_axes.is_empty() {
                3
            } else if materials.is_empty() {
                1
            } else {
                2
            },
            creative_format: if self.terrain.is_some(){Some(exploration264::CREATIVE.into())}else{(shared_version == 8).then(|| "atomic-creative-v8".into())},
            survival_format: None,
            creative_hotbar:self.creative_hotbar.clone(),
            wood_axes: self
                .wood_axes
                .iter()
                .map(|(&cell, &axis)| (cell, axis))
                .collect(),
            gates: self.gates.iter().map(|(&c, &g)| (c, g)).collect(),
            blocks,
            shared_cubes,
            materials,
        }
    }

    fn document_shared_survival(&self,extended:bool) -> WorldDoc {
        let mut d = self.document();
        if self.terrain.is_some(){d.version=14;d.creative_format=None;d.survival_format=Some(exploration264::SURVIVAL.into());return d}
        d.version = if self.stochastic_ore_geology{13}else if self.ore_geology{12}else if self.deep_geology{11}else if extended{10}else{9};
        d.creative_format = None;
        d.survival_format = Some(if self.stochastic_ore_geology{ore_geology264::STOCHASTIC_MARKER}else if self.ore_geology{ore_geology264::MARKER}else if self.deep_geology{ordinary_geology264::MARKER}else if extended{"atomic-survival-shared-v13"}else{"atomic-survival-shared-v12"}.into());
        d
    }
    pub fn save(&self, path: &Path) -> Result<(), Failure> {
        self.save_checked(path, if self.terrain.is_some() && !self.deep_geology { WorldFormat::Creative } else { WorldFormat::Ordinary })
    }

    pub(crate) fn restored_creative_hotbar(&self)->Option<([Option<creative_palette::Selection>;9],usize)> {
        self.creative_hotbar.as_ref().map(|h|h.restore().expect("validated on world open"))
    }
    pub(crate) fn remember_creative_hotbar(&mut self,slots:&[Option<creative_palette::Selection>;9],selected:usize)->Result<(),Failure> {
        if !self.is_streaming() || self.deep_geology { return Ok(()) }
        let snapshot=hotbar_save264::CreativeHotbar::capture(slots,selected)?;
        if self.creative_hotbar.is_some() || snapshot!=hotbar_save264::CreativeHotbar::defaults() {
            self.creative_hotbar=Some(snapshot);
        }
        Ok(())
    }
    pub(crate) fn save_creative(&self, path: &Path) -> Result<(), Failure> {
        self.save_checked(path, WorldFormat::Creative)
    }

    fn save_checked(&self, path: &Path, format: WorldFormat) -> Result<(), Failure> {
        if self.has_minerals() {
            return Err("use the Ore practice save for mineral cubes".into());
        }
        if !self.slabs.is_empty() || !self.stairs.is_empty() {
            return Err("use the dedicated practice save for shape states".into());
        }
        let mut next = self.document();
        // Validate writer and reader together before any backup or replacement.
        Self::decode_document(next.clone(), format)?;
        let mut creative_backup = None;
        if let Some(bytes) = read_existing_save(path, WORLD_SAVE_LIMIT)? {
            let previous: WorldDoc = serde_json::from_slice(&bytes)?;
            if previous.terrain.as_ref().map(|t|(t.version,t.seed))!=next.terrain.as_ref().map(|t|(t.version,t.seed)){return Err("Cannot replace world with another terrain identity".into())}
            let version = previous.version;
            Self::decode_document(previous, format)?;
            if next.terrain.is_some(){ /* same independent exploration identity */ }else if version == 8 {
                next.version = 8;
                next.creative_format = Some("atomic-creative-v8".into());
            } else if next.version == 8 {
                creative_backup = Some((bytes, "pre-creative-v8"));
            } else if version == 7 {
                next.version = 7; // A v7 world need not shrink when its last expansion block is removed.
            } else if next.version == 7 {
                creative_backup = Some((bytes, "pre-creative-v7"));
            } else if version == 6 {
                next.version = 6;
            } else if next.version == 6 {
                creative_backup = Some((bytes, "pre-shared-v6"));
            } else {
                preserve_before_state_upgrade(path, &bytes, version, &mut next)?;
            }
        }
        Self::decode_document(next.clone(), format)?;
        if serde_json::to_vec(&next)?.len() as u64 > WORLD_SAVE_LIMIT {
            return Err("The world would exceed the save reader's file limit".into());
        }
        if let Some((bytes, tag)) = creative_backup {
            preserve_save_copy(path, &bytes, tag)?;
        }
        write_save(path, &next)
    }

    fn allowed_for(cell: Cell, deep: bool,ore:bool) -> bool {
        allowed(cell) || (deep && (-16..16).contains(&cell[0]) && (ordinary_geology264::BOTTOM..-8).contains(&cell[1]) && (-16..16).contains(&cell[2]))
        ||(ore&&(-16..16).contains(&cell[0])&&(-16..16).contains(&cell[2])&&(ore_geology264::MIDDLE_BOTTOM..ordinary_geology264::BOTTOM).contains(&cell[1]))
        ||(ore&&(-16..0).contains(&cell[0])&&(-16..0).contains(&cell[2])&&(ore_geology264::BOTTOM..ore_geology264::MIDDLE_BOTTOM).contains(&cell[1]))
    }
    pub(crate) fn allowed(&self, cell: Cell) -> bool { if let Some(t)=&self.terrain {t.contains(cell)} else {Self::allowed_for(cell,self.deep_geology,self.ore_geology)} }
    // Save bounds describe the whole world. An unloaded column must never be mistaken for empty
    // space by a gameplay edit; the immutable one-cell rim is for read-only meshing/collision.
    fn editable(&self, cell: Cell) -> bool {
        self.allowed(cell) && self.terrain.as_ref().is_none_or(|t| t.resident_contains(cell))
    }
    pub(crate) fn is_streaming(&self) -> bool { self.terrain.as_ref().is_some_and(|t|t.version()==2) }
    /// Shared origin validation for both ordinary outline and Creative voxel rays.
    /// The V2 origin must be inside the committed signed horizontal window; the
    /// immutable one-cell seam is collision/mesh data, never actionable space.
    pub(crate) fn ray_origin_valid(&self, origin:[f64;3])->bool {
        if !origin.iter().all(|x|x.is_finite()) { return false; }
        if self.is_streaming() {
            let [xmin,zmin,xmax,zmax]=self.terrain.as_ref().expect("streaming terrain").resident_bounds();
            origin[1].abs()<1024. && (f64::from(xmin)..f64::from(xmax)).contains(&origin[0])
                && (f64::from(zmin)..f64::from(zmax)).contains(&origin[2])
        } else {origin.iter().all(|x|x.abs()<1024.)}
    }
    /// V1 and isolated practice keep their original selection rules; V2 action
    /// targets/anchors must be resident and valid, not merely visible in a halo
    /// or present in the persistent placed-block map after eviction.
    pub(crate) fn resident_action_cell(&self, cell:Cell)->bool {
        !self.is_streaming() || self.editable(cell)
    }
    pub(crate) fn poll_stream_window(&mut self, feet:[f32;3]) -> Option<exploration264::WindowDelta> {
        self.terrain.as_mut()?.poll_stream_window(feet)
    }
    pub(crate) fn stream_columns(&self) -> Vec<[i32;2]> {
        self.terrain.as_ref().map_or_else(Vec::new, |t|t.stream_columns())
    }
    pub(crate) fn render_cells_in_column(&self, column:[i32;2]) -> Vec<Cell> {
        let mut cells=Vec::new();
        self.blocks.append_column(column,&mut cells);
        if let Some(t)=&self.terrain { t.append_visible_column(column,&mut cells); }
        cells.sort_unstable(); cells.dedup(); cells
    }
    pub(crate) fn void_y(&self)->f32 { if self.terrain.is_some(){-100.}else if self.ore_geology{(ore_geology264::BOTTOM-4) as f32}else if self.deep_geology { (ordinary_geology264::BOTTOM-4) as f32 } else { -12. } }

    fn budget_can_insert(&self,cell:Cell,block:Option<BlockAt>)->bool{
        !self.ore_geology || self.blocks.encoded_charge()+sections::Sections::charge_for(cell,block)<=ore_geology264::WORLD_CHARGE_LIMIT
    }
    pub fn solid(&self, cell: Cell) -> bool {
        self.blocks.occupied(cell)||self.terrain.as_ref().and_then(|t|t.voxel(cell)).is_some()
    }

    pub fn set(&mut self, cell: Cell, solid: bool) -> bool {
        if !self.editable(cell) { return false; }
        if solid {
            return self.place(cell, Material::Grass);
        }
        self.slabs.remove(&cell);
        self.stairs.remove(&cell);
        self.gates.remove(&cell);
        self.wood_axes.remove(&cell);
        self.blocks.remove(cell)||self.terrain.as_mut().is_some_and(|t|t.remove(cell))
    }

    pub(crate) fn block_at(&self, cell: Cell) -> Option<BlockAt> {
        self.blocks.get(cell).or_else(||self.terrain.as_ref()?.voxel(cell).map(exploration264::mapped))
    }

    pub fn material(&self, cell: Cell) -> Option<Material> {
        match self.block_at(cell) {
            Some(BlockAt::Legacy(material)) => Some(material),
            _ => None,
        }
    }

    pub(crate) fn place_shared_against(
        &mut self,
        cell: Cell,
        against: Cell,
        cube: &'static CubeEntry,
    ) -> bool {
        if !self.editable(cell) || self.solid(cell)
            || !self.editable(against)
            || !self.solid(against)
            || Axis::from_hit(against, cell).is_none()
            || (crate::ordinary_stochastic_ore264::admitted(cube.java_key())&&!self.stochastic_ore_geology)
            || self.blocks.shared_count() >= MAX_SHARED_CUBES
            || !self.budget_can_insert(cell,Some(BlockAt::Shared(cube)))
            || !self.blocks.insert(cell, Some(BlockAt::Shared(cube)))
        {
            return false;
        }
        true
    }

    pub fn place(&mut self, cell: Cell, kind: Material) -> bool {
        if kind == Material::OakFenceGate || kind.is_mineral_cube() || kind.fast_station() {
            return false;
        }
        self.place_base(cell, kind)
    }

    fn place_base(&mut self, cell: Cell, kind: Material) -> bool {
        let block=(kind != Material::Grass).then_some(BlockAt::Legacy(kind));
        self.editable(cell)&&!self.solid(cell)&&self.budget_can_insert(cell,block)&&self.blocks.insert(cell,block)
    }

    fn place_mineral_against(&mut self, cell: Cell, against: Cell, kind: Material) -> bool {
        kind.is_mineral_cube()
            && self.resident_action_cell(against)
            && self.resident_action_cell(cell)
            && Axis::from_hit(against, cell).is_some()
            && self.solid(against)
            && self.place_base(cell, kind)
    }

    fn place_station_against(&mut self, cell: Cell, against: Cell, kind: Material) -> bool {
        kind.fast_station()
            && self.resident_action_cell(against)
            && self.resident_action_cell(cell)
            && Axis::from_hit(against, cell).is_some()
            && self.solid(against)
            && self.place_base(cell, kind)
    }
    pub fn place_against(&mut self, cell: Cell, against: Cell, kind: Material) -> bool {
        if !self.resident_action_cell(cell) || !self.resident_action_cell(against) { return false; }
        let Some(axis) = Axis::from_hit(against, cell) else {
            return false;
        };
        if !self.solid(against) || !self.place(cell, kind) {
            return false;
        }
        if kind == Material::Wood && axis != Axis::Y {
            self.wood_axes.insert(cell, axis);
        }
        true
    }
    pub(crate) fn gate(&self, cell: Cell) -> Option<Gate> {
        self.gates.get(&cell).copied()
    }

    pub(crate) fn gates(&self) -> impl Iterator<Item = (Cell, Gate)> + '_ {
        self.gates.iter().map(|(&c, &g)| (c, g))
    }

    pub(crate) fn has_gates(&self) -> bool {
        !self.gates.is_empty()
    }

    pub(crate) fn put_gate(&mut self, cell: Cell, gate: Gate) -> bool {
        if cell[1] < 1
            || self.gates.len() >= MAX_GATES
            || !self.place_base(cell, Material::OakFenceGate)
        {
            return false;
        }
        self.gates.insert(cell, gate);
        true
    }

    pub(crate) fn use_gate(&mut self, cell: Cell, actor: Option<Aabb>) -> Option<bool> {
        if !self.resident_action_cell(cell) { return None; }
        let new = self.gate(cell)?.toggled(cell, actor)?;
        self.gates.insert(cell, new);
        Some(new.open)
    }

    pub(crate) fn slab(&self, cell: Cell) -> Option<SlabKind> {
        self.slabs.get(&cell).copied()
    }

    pub(crate) fn shape(&self, cell: Cell) -> Option<Aabb> {
        if let Some(BlockAt::Native(id,_))=self.block_at(cell){return atomic_voxelgen::block::is_targetable(id).then(||Aabb::FULL.at(cell))}

        if let Some(BlockAt::Shared(cube)) = self.block_at(cell) {
            return cube.bounds(SharedChannel::Selection).map(|b| b.at(cell));
        }
        if let Some(gate) = self.gate(cell) {
            return gate
                .shape()
                .boxes(Channel::Selection)
                .next()
                .map(|b| b.at(cell));
        }
        self.solid(cell).then(|| {
            self.slab(cell)
                .map(|s|shapes264::cobble_slab(s,shapes264::Channel::Outline))
                .unwrap_or(Aabb::FULL)
                .at(cell)
        })
    }

    pub(crate) fn put_cobblestone_slab(&mut self, cell: Cell, form: SlabKind) -> bool {
        self.put_slab_with_material(cell, form, Material::Cobblestone)
    }

    pub(crate) fn put_slab(&mut self, cell: Cell, form: SlabKind) -> bool {
        self.put_slab_with_material(cell, form, Material::Stone)
    }

    fn put_slab_with_material(&mut self, cell: Cell, form: SlabKind, base: Material) -> bool {
        if !self.editable(cell)
            || (self.terrain.is_none() && cell[1] < 1)
            || self.slab(cell) == Some(form)
            || (self.slab(cell).is_none() && !self.place(cell, base))
            || self.material(cell) != Some(base)
        {
            return false;
        }
        self.slabs.insert(cell, form);
        true
    }

    pub(crate) fn stair(&self, cell: Cell) -> Option<stair_practice::State> {
        self.stairs.get(&cell).copied()
    }

    pub(crate) fn put_stair(&mut self, cell: Cell, state: stair_practice::State) -> bool {
        if !self.editable(cell)
            || (self.terrain.is_none() && cell[1] < 1)
            || self.stair(cell) == Some(state)
            || (self.stair(cell).is_none() && !self.place(cell, Material::Stone))
        {
            return false;
        }
        self.stairs.insert(cell, state);
        true
    }

    pub(crate) fn quarter_mask(&self, cell: Cell) -> u8 {
        if let Some(s) = self.stair(cell) {
            return s.mask();
        }
        if !self.solid(cell) {
            return 0;
        }
        match self.slab(cell) {
            Some(SlabKind::Bottom) => 0x0f,
            Some(SlabKind::Top) => 0xf0,
            _ => 0xff,
        }
    }

    pub(crate) fn collision_boxes(&self, cell: Cell) -> [Option<Aabb>; 4] {
        let mut a = [None; 4];
        if let Some(BlockAt::Native(id,state))=self.block_at(cell){return exploration264::native_collision(id,state,cell)}
        if let Some(BlockAt::Shared(cube)) = self.block_at(cell) {
            a[0] = cube.bounds(SharedChannel::Collision).map(|b| b.at(cell));
        } else if let Some(gate) = self.gate(cell) {
            a[0] = gate
                .shape()
                .boxes(Channel::Collision)
                .next()
                .map(|b| b.at(cell));
        } else if let Some(s) = self.stair(cell) {
            for (dest, shape) in a.iter_mut().zip(s.pieces()) {
                *dest = Some(shape.at(cell));
            }
        } else if let Some(s)=self.slab(cell) {
            a[0]=Some(shapes264::cobble_slab(s,shapes264::Channel::Collision).at(cell));
        } else {
            a[0] = self.shape(cell);
        }
        a
    }

    pub fn wood_axis(&self, cell: Cell) -> Option<Axis> {
        (self.material(cell) == Some(Material::Wood))
            .then(|| self.wood_axes.get(&cell).copied().unwrap_or_default())
    }
    pub(crate) fn state_id(&self, cell: Cell) -> &'static str {
        self.wood_axis(cell)
            .map(Axis::state_id)
            .unwrap_or("default")
    }

    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        let mut cells:Vec<_>=self.blocks.snapshot().into_iter().map(|(cell,_)|cell).filter(|&c|self.terrain.as_ref().is_none_or(|t|t.resident_contains(c))).collect();
        if let Some(t)=&self.terrain{t.append_visible(&mut cells);cells.sort_unstable();cells.dedup()} cells.into_iter()
    }
}

const WORLD_SAVE_LIMIT: u64 = 2 * 1024 * 1024;

fn read_existing_save(path: &Path, limit: u64) -> Result<Option<Vec<u8>>, Failure> {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if !file.metadata()?.is_file() || file.metadata()?.len() > limit {
        return Err("Not a regular save file, or size limit exceeded".into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err("Save size limit exceeded".into());
    }
    Ok(Some(bytes))
}

fn preserve_before_state_upgrade(
    path: &Path,
    original: &[u8],
    old_version: u8,
    next: &mut WorldDoc,
) -> Result<(), Failure> {
    if old_version == 4 {
        next.version = 4;
        return Ok(());
    }
    if next.version == 4 {
        return preserve_save_copy(path, original, "pre-gates-v4");
    }
    if old_version == 3 {
        next.version = 3;
        return Ok(());
    }
    if next.version != 3 {
        return Ok(());
    }
    preserve_save_copy(path, original, "pre-v3")
}

fn preserve_save_copy(path: &Path, original: &[u8], suffix: &str) -> Result<(), Failure> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("world");
    for i in 0..1000 {
        let key = if i == 0 {
            format!("{stem}.{suffix}.json")
        } else {
            format!("{stem}.{suffix}.{i}.json")
        };
        let destination = dir.join(key);
        match fs::symlink_metadata(&destination) {
            Ok(meta) => {
                if meta.is_file()
                    && meta.len() == original.len() as u64
                    && read_existing_save(&destination, original.len() as u64)?.as_deref()
                        == Some(original)
                {
                    return Ok(());
                }
                continue;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(original)?;
        file.flush()?;
        file.as_file().sync_all()?;
        match file.persist_noclobber(&destination) {
            Ok(_) => return Ok(()),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    }
    Err(format!("No free filename for the {suffix} backup; original save unchanged").into())
}

fn write_save(path: &Path, doc: &impl Serialize) -> Result<(), Failure> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut file, doc)?;
    file.flush()?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

fn write_save_bytes(path:&Path,bytes:&[u8])->Result<(),Failure>{
    let dir=path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut file=tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;file.flush()?;file.as_file().sync_all()?;file.persist(path)?;
    Ok(())
}

pub fn hit(world: &World, origin: [f32; 3], direction: [f32; 3], reach: f32) -> Option<Target> {
    let magnitude = direction.iter().map(|d| d * d).sum::<f32>().sqrt();
    if !world.ray_origin_valid(origin.map(f64::from))
        || !magnitude.is_finite()
        || magnitude <= 0.
        || !reach.is_finite()
        || reach < 0.
    {
        return None;
    }
    let mut cell = origin.map(|x| x.floor() as i32);
    let mut previous = None;
    let (mut steps, mut next, mut delta) = ([0; 3], [f32::INFINITY; 3], [f32::INFINITY; 3]);
    for i in 0..3 {
        let d = direction[i] / magnitude;
        if d == 0. {
            continue;
        }
        steps[i] = if d > 0. { 1 } else { -1 };
        let face = cell[i] as f32 + if d > 0. { 1. } else { 0. };
        next[i] = (face - origin[i]) / d;
        delta[i] = d.abs().recip();
    }
    for _ in 0..4096 {
        if world.resident_action_cell(cell) {
            if let Some(gate) = world.gate(cell) {
                // Select a thin gate in its local coordinate system in V2. Only the face,
                // not the local intersection point, is used below to return a world cell.
                let (shape_cell,shape_origin)=if world.is_streaming() {
                    ([0;3],std::array::from_fn(|i| f64::from(origin[i])-f64::from(cell[i])))
                }else{(cell,origin.map(f64::from))};
                if let Some(hit) = gate.shape().select(
                    shape_cell,
                    shape_origin,
                    direction.map(f64::from),
                    f64::from(reach),
                ) {
                    let neighbor = hit.face.map(|f| {
                        let mut b = cell;
                        b[f.axis] += if f.positive { 1 } else { -1 };
                        b
                    });
                    return Some((cell, neighbor.filter(|&c|world.resident_action_cell(c))));
                }
            } else if world.solid(cell) {
                return Some((cell, previous.filter(|&c|world.resident_action_cell(c))));
            }
        }
        let axis = (0..3).min_by(|&a, &b| next[a].total_cmp(&next[b]))?;
        if next[axis] > reach || !next[axis].is_finite() {
            break;
        }
        previous = Some(cell);
        cell[axis] += steps[axis];
        next[axis] += delta[axis];
    }
    None
}

pub fn read_texture(path: &Path) -> Result<RgbaImage, Failure> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() || file.metadata()?.len() > 8 * 1024 * 1024 {
        return Err("Texture file must be at most 8 MiB".into());
    }
    let mut decoder = Reader::with_format(BufReader::new(file), ImageFormat::Png);
    let mut limits = image::io::Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(16 * 1024 * 1024);
    decoder.limits(limits);
    Ok(decoder.decode()?.into_rgba8())
}

pub mod app;
pub mod survival_app;

#[cfg(test)]
mod orientation_tests {
    use super::*;
    #[test]
    fn both_sides_of_each_axis_map_to_one_state_and_two_endcaps() {
        let cases = [
            ([1, 0, 0], Axis::X),
            ([-1, 0, 0], Axis::X),
            ([0, 1, 0], Axis::Y),
            ([0, -1, 0], Axis::Y),
            ([0, 0, 1], Axis::Z),
            ([0, 0, -1], Axis::Z),
        ];
        for (face, axis) in cases {
            assert_eq!(
                Axis::from_hit([-6, 1, -2], [-6 + face[0], 1 + face[1], -2 + face[2]]),
                Some(axis)
            );
            let ends = cases
                .iter()
                .filter(|(normal, _)| Material::Wood.face_tile(*normal, axis) == Tile::WoodEnd)
                .count();
            assert_eq!(ends, 2);
            for (normal, expected_axis) in cases {
                assert_eq!(
                    Material::Wood.face_tile(normal, axis),
                    if axis == expected_axis {
                        Tile::WoodEnd
                    } else {
                        Tile::Bark
                    }
                );
                for kind in Material::CATALOG
                    .into_iter()
                    .filter(|k| *k != Material::Wood)
                {
                    assert_eq!(kind.face_tile(normal, axis), kind.tile(normal[1]));
                }
            }
        }
        assert_eq!(Axis::from_hit([0, 0, 0], [1, 1, 0]), None);
        assert_eq!(Axis::from_hit([0, 0, 0], [0, 0, 0]), None);
        assert_eq!(Axis::from_hit([i32::MIN, 0, 0], [i32::MAX, 0, 0]), None);
    }

    #[test]
    fn boundary_hit_places_horizontal_log_without_affecting_neighbors() {
        let mut world = World::starter();
        let against = [-1, 1, -2];
        assert!(world.place(against, Material::Wood));
        let (hit_cell, Some(available)) = hit(&world, [-1., 1.5, -4.], [0., 0., 1.], 4.).unwrap()
        else {
            panic!()
        };
        assert_eq!(hit_cell, against);
        assert_eq!(available, [-1, 1, -3]);
        assert!(world.place_against(available, against, Material::Wood));
        assert_eq!(world.wood_axis(available), Some(Axis::Z));
        assert_eq!(world.wood_axis(against), Some(Axis::Y));
        assert!(world.place_against([-2, 1, -2], against, Material::Dirt));
        assert_eq!(world.wood_axis([-2, 1, -2]), None);
        assert!(!world.place_against([-3, 1, -3], against, Material::Wood));
        assert!(world.set(available, false));
        assert_eq!(world.wood_axis(available), None);
    }

    #[test]
    fn v2_to_v3_preserves_original_bytes_and_round_trips_all_axes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("default.json");
        let before = br#"{ "version":2, "blocks":[[0,0,0]], "materials":[[[0,0,0],"wood"]] }"#;
        fs::write(&path, before).unwrap();
        let mut w = World::open(&path).unwrap();
        assert_eq!(w.wood_axis([0, 0, 0]), Some(Axis::Y));
        assert!(w.place_against([1, 0, 0], [0, 0, 0], Material::Wood));
        assert!(w.place_against([0, 0, -1], [0, 0, 0], Material::Wood));
        assert!(w.place_against([0, 1, 0], [0, 0, 0], Material::Wood));
        w.save(&path).unwrap();
        assert_eq!(
            fs::read(dir.path().join("default.pre-v3.json")).unwrap(),
            before
        );
        let doc: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(doc["version"], 3);
        let mut next = World::open(&path).unwrap();
        assert_eq!(next.wood_axis([1, 0, 0]), Some(Axis::X));
        assert_eq!(next.wood_axis([0, 0, -1]), Some(Axis::Z));
        assert_eq!(next.wood_axis([0, 1, 0]), Some(Axis::Y));
        assert!(next.set([1, 0, 0], false));
        assert!(next.set([0, 0, -1], false));
        next.save(&path).unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(doc["version"], 3);
        assert_eq!(
            fs::read(dir.path().join("default.pre-v3.json")).unwrap(),
            before
        );
    }

    #[test]
    fn rejects_unknown_duplicate_or_wrong_block_states_without_overwriting() {
        let tmp = tempfile::tempdir().unwrap();
        let bad = [
            r#"{"version":6,"blocks":[]}"#,
            r#"{"version":3,"blocks":[[1,0,1]],"materials":[[[1,0,1],"wood"]],"wood_axes":[[[1,0,1],"w"]]}"#,
            r#"{"version":3,"blocks":[[1,0,1]],"materials":[[[1,0,1],"wood"]],"wood_axes":[[[1,0,1],"x"],[[1,0,1],"z"]]}"#,
            r#"{"version":3,"blocks":[[1,0,1]],"materials":[[[1,0,1],"stone"]],"wood_axes":[[[1,0,1],"z"]]}"#,
            r#"{"version":2,"blocks":[[1,0,1]],"materials":[[[1,0,1],"wood"]],"wood_axes":[[[1,0,1],"z"]]}"#,
        ];
        for data in bad {
            let path = tmp.path().join("default.json");
            fs::write(&path, data).unwrap();
            assert!(World::open(&path).is_err(), "{data}");
            assert!(World::starter().save(&path).is_err());
            assert_eq!(fs::read_to_string(path).unwrap(), data);
        }
    }

    #[test]
    fn migration_preserves_existing_backup_and_saves_new_copy_without_clobbering() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("default.json");
        let backup = dir.path().join("default.pre-v3.json");
        fs::write(&backup, b"older backup stays").unwrap();
        let source = br#"{"version":1,"blocks":[[0,0,0]]}"#;
        fs::write(&path, source).unwrap();
        let mut w = World::open(&path).unwrap();
        assert!(w.place_against([1, 0, 0], [0, 0, 0], Material::Wood));
        w.save(&path).unwrap();
        assert_eq!(fs::read(backup).unwrap(), b"older backup stays");
        assert_eq!(
            fs::read(dir.path().join("default.pre-v3.1.json")).unwrap(),
            source
        );
    }
}

pub mod window_workarea;
mod gameplay_pointer;

#[cfg(test)]
mod creative_cubes_tests;

/// Developer-only capture of this engine's landscape: no UI, user profile,
/// networking, downloaded art, world editing, or inclusion in ordinary binaries.
#[cfg(feature="motion-evidence")]
pub async fn capture_title_landscape(out:&std::path::Path) -> Result<(), Failure> {
    use macroquad::prelude::*;
    std::fs::create_dir_all(out)?;
    assert_eq!(screen_width(),screen_height(),"square cube faces required");
    let pixels=render_assets::GpuArt::new_with_ordinary_shared(&render_assets::ArtInput::default(),None);
    let material=seeded_visual264::terrain_material();
    for (seed,rise) in [(42_i64,4.0_f32),(2792,6.0),(-2026,7.0)] {
        let world=World::for_exploration(seed)?;
        let pos=movement::Player::spawn(&world).eye()+Vec3::Y*rise;
        let chunks=app::mesh(&world,&pixels);
        std::fs::write(out.join(format!("seed-{seed}.txt")),format!("seed={seed} camera={} {} {} FOV=90 aspect=1 source=Atomic ordinary renderer\n",pos.x,pos.y,pos.z))?;
        for (key,direction) in [("north",-Vec3::Z),("east",Vec3::X),("south",Vec3::Z),("west",-Vec3::X)] {
            let cam=Camera3D{position:pos,target:pos+direction,up:Vec3::Y,aspect:Some(1.0),fovy:std::f32::consts::FRAC_PI_2,..Default::default()};
            for n in 0..2 {
                clear_background(Color::from_rgba(110,150,178,255));
                seeded_visual264::between(&cam,&chunks,Some(&material));
                app::draw_gates(&world,&pixels);
                seeded_visual264::water_after_entities(&cam,&chunks,Some(&material));
                set_default_camera();
                if n==1 {
                    get_screen_data().export_png(out.join(format!("{seed}-{key}.png")).to_str().ok_or("invalid output path")?);
                }
                next_frame().await;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod hotbar_save264_tests;
