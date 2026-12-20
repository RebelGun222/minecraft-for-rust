use image::{ImageFormat, RgbaImage, io::Reader};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, BufReader, Write},
    path::Path,
};

pub type Cell = [i32; 3];
pub type Target = (Cell, Option<Cell>);
type Failure = Box<dyn std::error::Error>;

pub fn allowed([x, y, z]: Cell) -> bool {
    (-16..16).contains(&x) && (-8..32).contains(&y) && (-16..16).contains(&z)
}

mod catalog;
mod hotbar;
mod materials;
mod movement;
mod survival;
pub use materials::{Material, Tile};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorldDoc {
    version: u8,
    blocks: BTreeSet<Cell>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    materials: Vec<(Cell, Material)>,
}

pub struct World {
    blocks: BTreeSet<Cell>,
    materials: BTreeMap<Cell, Material>,
}

impl World {
    pub fn starter() -> Self {
        Self {
            blocks: (-16..16)
                .flat_map(|x| (-16..16).map(move |z| [x, 0, z]))
                .collect(),
            materials: BTreeMap::new(),
        }
    }

    pub fn open(path: &Path) -> Result<Self, Failure> {
        let file = match File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::starter()),
            Err(e) => return Err(e.into()),
        };
        if file.metadata()?.len() > 2 * 1024 * 1024 {
            return Err("Invalid save size".into());
        }
        Self::from_document(serde_json::from_reader(BufReader::new(file))?)
    }

    fn from_document(doc: WorldDoc) -> Result<Self, Failure> {
        if !matches!(doc.version, 1 | 2)
            || (doc.version == 1 && !doc.materials.is_empty())
            || doc.blocks.iter().any(|&cell| !allowed(cell))
        {
            return Err("Unsupported save version or coordinates".into());
        }
        let mut materials = BTreeMap::new();
        for (cell, kind) in doc.materials {
            if !doc.blocks.contains(&cell) || materials.insert(cell, kind).is_some() {
                return Err("Invalid material in world save".into());
            }
        }
        Ok(Self {
            blocks: doc.blocks,
            materials,
        })
    }

    fn document(&self) -> WorldDoc {
        WorldDoc {
            version: if self.materials.is_empty() { 1 } else { 2 },
            blocks: self.blocks.clone(),
            materials: self
                .materials
                .iter()
                .map(|(&cell, &kind)| (cell, kind))
                .collect(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), Failure> {
        write_save(path, &self.document())
    }

    pub fn solid(&self, cell: Cell) -> bool {
        self.blocks.contains(&cell)
    }

    pub fn set(&mut self, cell: Cell, solid: bool) -> bool {
        if solid {
            return self.place(cell, Material::Grass);
        }
        self.materials.remove(&cell);
        self.blocks.remove(&cell)
    }

    pub fn material(&self, cell: Cell) -> Option<Material> {
        self.solid(cell).then(|| {
            self.materials
                .get(&cell)
                .copied()
                .unwrap_or(Material::Grass)
        })
    }

    pub fn place(&mut self, cell: Cell, kind: Material) -> bool {
        if !allowed(cell) || !self.blocks.insert(cell) {
            return false;
        }
        if kind != Material::Grass {
            self.materials.insert(cell, kind);
        }
        true
    }

    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        self.blocks.iter().copied()
    }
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

pub fn hit(world: &World, origin: [f32; 3], direction: [f32; 3], reach: f32) -> Option<Target> {
    let magnitude = direction.iter().map(|d| d * d).sum::<f32>().sqrt();
    if !origin.iter().all(|x| x.is_finite() && x.abs() < 1024.)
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
        if world.solid(cell) {
            return Some((cell, previous));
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
