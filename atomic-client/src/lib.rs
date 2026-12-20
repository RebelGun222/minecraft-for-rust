use image::{ImageFormat, RgbaImage, io::Reader};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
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

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct World {
    version: u8,
    blocks: BTreeSet<Cell>,
}

impl World {
    pub fn starter() -> Self {
        Self {
            version: 1,
            blocks: (-16..16)
                .flat_map(|x| (-16..16).map(move |z| [x, 0, z]))
                .collect(),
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
        let world: Self = serde_json::from_reader(BufReader::new(file))?;
        if world.version != 1 || world.blocks.iter().any(|&cell| !allowed(cell)) {
            return Err("Unsupported save version or coordinates".into());
        }
        Ok(world)
    }

    pub fn save(&self, path: &Path) -> Result<(), Failure> {
        let folder = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(folder)?;
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        serde_json::to_writer(&mut file, self)?;
        file.flush()?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }

    pub fn solid(&self, cell: Cell) -> bool {
        self.blocks.contains(&cell)
    }

    pub fn set(&mut self, cell: Cell, solid: bool) -> bool {
        allowed(cell)
            && if solid {
                self.blocks.insert(cell)
            } else {
                self.blocks.remove(&cell)
            }
    }

    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        self.blocks.iter().copied()
    }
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
