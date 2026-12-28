//! Read a single explicitly supported resource pack as data. Never extracts
//! archive paths, looks for a Minecraft installation, or uses the network.
use crate::shared_cubes::{CubeRegistry, Face};
use image::{ImageFormat, RgbaImage, io::Reader};
use std::{
    collections::{BTreeSet, HashMap},
    fs::{self, File, Metadata},
    io::{self, Cursor, Read},
    path::{Path, PathBuf},
    sync::OnceLock,
};
use zip::{CompressionMethod, ZipArchive};

pub const ARCHIVE_NAME: &str = "Faithful 32x - 26.3.zip";
const ARCHIVE_STEM: &str = "Faithful 32x - 26.3";
const MAX_DIRECTORY_ENTRIES: usize = 4096;
const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_CENTRAL_BYTES: usize = 8 * 1024 * 1024;
const MAX_ENTRIES: usize = 16_384;
const MAX_PNG_BYTES: u64 = 256 * 1024;
const MAX_METADATA: u64 = 16 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Key {
    FurnaceTop,
    FurnaceSide,
    FurnaceFront,
    BlastFurnaceTop,
    BlastFurnaceSide,
    BlastFurnaceFront,
    SmokerTop,
    SmokerSide,
    SmokerFront,

    GrassTop,
    GrassSide,
    Dirt,
    Stone,
    OakLog,
    OakLogTop,
    OakPlanks,
    Cobblestone,
    WorkbenchTop,
    WorkbenchFront,
    WorkbenchSide,
    CoalOre,
    IronOre,
    Stick,
    Coal,
    RawIron,
    IronIngot,
    GoldIngot,
    CopperIngot,
    RawGold,
    RawCopper,
    Diamond,
    Emerald,
    LapisLazuli,
    AmethystShard,
    Redstone,
    Charcoal,
    Poppy, Dandelion, ShortGrass, Fern, RedMushroom, BrownMushroom, SugarCane,
    WoodenPickaxe,
    StonePickaxe,
    CoalBlock,
    IronBlock,
    RawIronBlock,
}
impl Key {
    pub const SUPPORTED_FROM_PACK: [Self; 12] = [
        Self::OakPlanks,
        Self::Cobblestone,
        Self::WorkbenchTop,
        Self::WorkbenchFront,
        Self::WorkbenchSide,
        Self::CoalOre,
        Self::IronOre,
        Self::Stick,
        Self::Coal,
        Self::RawIron,
        Self::WoodenPickaxe,
        Self::StonePickaxe,
    ];
    /// These additional cubes must not lower the prior core pack coverage.
    pub const SUPPLEMENTAL_FROM_PACK: [Self; 3] =
        [Self::CoalBlock, Self::IronBlock, Self::RawIronBlock];
    /// Optional mineral icons do not alter the historic 12 core and 3
    /// supplemental-block coverage counters. Existing coal/raw iron are core.
    pub(crate) const ADDITIONAL_ITEM_FROM_PACK: [Self; 11] = [
        Self::IronIngot, Self::GoldIngot, Self::CopperIngot,
        Self::RawGold, Self::RawCopper, Self::Diamond, Self::Emerald,
        Self::LapisLazuli, Self::AmethystShard, Self::Redstone, Self::Charcoal,
    ];

    /// Exact item keys paired to already authored cross-plant block tiles.
    /// Optional overrides do not change established pack counters.
    pub(crate) const NATURE_ITEM_FROM_PACK: [Self; 7] = [
        Self::Poppy, Self::Dandelion, Self::ShortGrass, Self::Fern,
        Self::RedMushroom, Self::BrownMushroom, Self::SugarCane,
    ];

    pub(crate) const fn nature_block_path(self) -> Option<&'static str> {
        Some(match self {
            Self::Poppy => "block/poppy.png",
            Self::Dandelion => "block/dandelion.png",
            Self::ShortGrass => "block/short_grass.png",
            Self::Fern => "block/fern.png",
            Self::RedMushroom => "block/red_mushroom.png",
            Self::BrownMushroom => "block/brown_mushroom.png",
            Self::SugarCane => "block/sugar_cane.png",
            _ => return None,
        })
    }

    pub const fn relative_path(self) -> &'static str {
        match self {
            Self::FurnaceTop => "block/furnace_top.png",
            Self::FurnaceSide => "block/furnace_side.png",
            Self::FurnaceFront => "block/furnace_front.png",
            Self::BlastFurnaceTop => "block/blast_furnace_top.png",
            Self::BlastFurnaceSide => "block/blast_furnace_side.png",
            Self::BlastFurnaceFront => "block/blast_furnace_front.png",
            Self::SmokerTop => "block/smoker_top.png",
            Self::SmokerSide => "block/smoker_side.png",
            Self::SmokerFront => "block/smoker_front.png",
            Self::GrassTop => "block/grass_block_top.png",
            Self::GrassSide => "block/grass_block_side.png",
            Self::Dirt => "block/dirt.png",
            Self::Stone => "block/stone.png",
            Self::OakLog => "block/oak_log.png",
            Self::OakLogTop => "block/oak_log_top.png",
            Self::OakPlanks => "block/oak_planks.png",
            Self::Cobblestone => "block/cobblestone.png",
            Self::WorkbenchTop => "block/crafting_table_top.png",
            Self::WorkbenchFront => "block/crafting_table_front.png",
            Self::WorkbenchSide => "block/crafting_table_side.png",
            Self::CoalOre => "block/coal_ore.png",
            Self::IronOre => "block/iron_ore.png",
            Self::Stick => "item/stick.png",
            Self::Coal => "item/coal.png",
            Self::RawIron => "item/raw_iron.png",
            Self::IronIngot => "item/iron_ingot.png",
            Self::GoldIngot => "item/gold_ingot.png",
            Self::CopperIngot => "item/copper_ingot.png",
            Self::RawGold => "item/raw_gold.png",
            Self::RawCopper => "item/raw_copper.png",
            Self::Diamond => "item/diamond.png",
            Self::Emerald => "item/emerald.png",
            Self::LapisLazuli => "item/lapis_lazuli.png",
            Self::AmethystShard => "item/amethyst_shard.png",
            Self::Redstone => "item/redstone.png",
            Self::Charcoal => "item/charcoal.png",
            Self::Poppy => "item/poppy.png",
            Self::Dandelion => "item/dandelion.png",
            Self::ShortGrass => "item/short_grass.png",
            Self::Fern => "item/fern.png",
            Self::RedMushroom => "item/red_mushroom.png",
            Self::BrownMushroom => "item/brown_mushroom.png",
            Self::SugarCane => "item/sugar_cane.png",
            Self::WoodenPickaxe => "item/wooden_pickaxe.png",
            Self::StonePickaxe => "item/stone_pickaxe.png",
            Self::CoalBlock => "block/coal_block.png",
            Self::IronBlock => "block/iron_block.png",
            Self::RawIronBlock => "block/raw_iron_block.png",
        }
    }
}

/// Only texture paths from the validated, built-in catalog may be opened.
/// A user-provided ZIP or save cannot grow this set or supply arbitrary paths.
pub(crate) fn shared_texture_keys() -> &'static BTreeSet<&'static str> {
    static KEYS: OnceLock<BTreeSet<&'static str>> = OnceLock::new();
    const FACES: [Face; 6] = [
        Face::PositiveX,
        Face::NegativeX,
        Face::PositiveY,
        Face::NegativeY,
        Face::PositiveZ,
        Face::NegativeZ,
    ];
    KEYS.get_or_init(|| {
        CubeRegistry::embedded()
            .entries()
            .flat_map(|entry| FACES.map(|face| entry.texture(face)))
            .chain(crate::ore_visual264::texture_keys())
            .chain(crate::exploration264::OPTIONAL_SURFACES.iter().map(|(_,path)|*path))
            .collect()
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackStatus {
    Missing,
    Invalid,
    Partial,
    Active,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Problem {
    Directory,
    Archive,
    Duplicate,
    Metadata,
}
#[derive(Clone)]
pub struct LocalPack {
    pub status: PackStatus,
    pub name: Option<String>,
    pub rejected: usize,
    pub problem: Option<Problem>,
    images: HashMap<Key, RgbaImage>,
    shared: HashMap<&'static str, RgbaImage>,
}
impl Default for LocalPack {
    fn default() -> Self {
        Self {
            status: PackStatus::Missing,
            name: None,
            rejected: 0,
            problem: None,
            images: HashMap::new(),
            shared: HashMap::new(),
        }
    }
}
impl LocalPack {
    pub fn scan(dir: &Path) -> Self {
        let invalid = |name, problem| Self {
            status: PackStatus::Invalid,
            name,
            problem: Some(problem),
            ..Self::default()
        };
        let path = match choose(dir) {
            Ok(Some(p)) => p,
            Ok(None) => return Self::default(),
            Err(_) => return invalid(None, Problem::Directory),
        };
        let name = path.file_name().and_then(|n| n.to_str()).map(str::to_owned);
        match open(&path) {
            Ok(ScannedImages {
                images,
                shared,
                rejected,
            }) => Self {
                status: if Key::SUPPORTED_FROM_PACK
                    .iter()
                    .all(|key| images.contains_key(key))
                {
                    PackStatus::Active
                } else {
                    PackStatus::Partial
                },
                name,
                images,
                shared,
                rejected,
                problem: None,
            },
            Err(issue) => invalid(name, issue),
        }
    }
    pub fn image(&self, key: Key) -> Option<&RgbaImage> {
        self.images.get(&key)
    }
    pub(crate) fn shared_image(&self, key: &str) -> Option<&RgbaImage> {
        self.shared.get(key)
    }
    pub fn loaded(&self) -> usize {
        Key::SUPPORTED_FROM_PACK
            .iter()
            .filter(|key| self.images.contains_key(key))
            .count()
    }
    pub fn supplemental_loaded(&self) -> usize {
        Key::SUPPLEMENTAL_FROM_PACK
            .iter()
            .filter(|key| self.images.contains_key(key))
            .count()
    }
}

fn is_reparse(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

pub fn ordinary_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_dir() && !is_reparse(&m))
}

fn alternative_rank(name: &str) -> Option<(u8, u32)> {
    if name.eq_ignore_ascii_case(ARCHIVE_NAME) {
        return Some((0, 0));
    }
    let folded = name.to_ascii_lowercase();
    let stem = ARCHIVE_STEM.to_ascii_lowercase();
    let digits = folded
        .strip_prefix(&stem)?
        .strip_prefix(" (")?
        .strip_suffix(").zip")?;
    if digits.is_empty() || digits.len() > 4 || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits
        .parse::<u32>()
        .ok()
        .filter(|n| *n > 0)
        .map(|n| (1, n))
}

fn choose(dir: &Path) -> io::Result<Option<PathBuf>> {
    match fs::symlink_metadata(dir) {
        Ok(m) if !m.file_type().is_dir() || is_reparse(&m) => {
            return Err(io::Error::other("Not an ordinary resource pack directory"));
        }
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    }
    let canonical = dir.join(ARCHIVE_NAME);
    match fs::symlink_metadata(&canonical) {
        Ok(_) => return Ok(Some(canonical)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let mut ranked = None::<((u8, u32), String, PathBuf)>;
    for (i, entry) in fs::read_dir(dir)?.enumerate() {
        if i >= MAX_DIRECTORY_ENTRIES {
            return Err(io::Error::other("Too many resource pack directory records"));
        }
        let entry = entry?;
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        let Some(rank) = alternative_rank(name) else {
            continue;
        };
        if ranked
            .as_ref()
            .is_none_or(|(r, n, _)| (rank, name) < (*r, n.as_str()))
        {
            ranked = Some((rank, name.to_owned(), entry.path()));
        }
    }
    Ok(ranked.map(|(_, _, p)| p))
}

fn ordinary_file(path: &Path, max: u64) -> io::Result<File> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_file() || is_reparse(&metadata) || metadata.len() > max {
        return Err(io::Error::other("Not a regular bounded file"));
    }
    let file = File::open(path)?;
    if !file.metadata()?.is_file() || file.metadata()?.len() > max {
        return Err(io::Error::other("Changed or oversized file"));
    }
    Ok(file)
}

fn read_bounded(source: impl Read, cap: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    source.take(cap + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > cap {
        Err(io::Error::other("Read limit exceeded"))
    } else {
        Ok(bytes)
    }
}

// Standard, single-disk ZIP only. Preflight entry count and central table
// bytes before the ZIP library constructs an index. ZIP64/SFX aren't needed
// for this bounded texture pack; reject them rather than allowing ambiguity.
fn preflight(bytes: &[u8]) -> Option<(usize, usize)> {
    let tail_base = bytes.len().saturating_sub(22 + 65_535);
    let tail = bytes.get(tail_base..)?;
    let (pos, end) = tail.windows(22).enumerate().rev().find(|(pos, h)| {
        h[..4] == *b"PK\x05\x06"
            && *pos + 22 + usize::from(u16::from_le_bytes([h[20], h[21]])) == tail.len()
    })?;
    let u16_at = |i: usize| usize::from(u16::from_le_bytes(end[i..i + 2].try_into().unwrap()));
    let u32_at =
        |i: usize| usize::try_from(u32::from_le_bytes(end[i..i + 4].try_into().unwrap())).ok();
    let (count, central_size, begin) = (u16_at(10), u32_at(12)?, u32_at(16)?);
    let expected_end = tail_base + pos;
    if u16_at(4) != 0
        || u16_at(6) != 0
        || u16_at(8) != count
        || count == 0
        || count > MAX_ENTRIES
        || !(count * 46..=MAX_CENTRAL_BYTES).contains(&central_size)
        || begin.checked_add(central_size)? != expected_end
    {
        return None;
    }
    Some((count, begin))
}

fn read_member(
    zip: &mut ZipArchive<Cursor<&[u8]>>,
    name: &str,
    cap: u64,
) -> io::Result<Option<Vec<u8>>> {
    let Some(index) = zip.index_for_name(name) else {
        return Ok(None);
    };
    let (expanded, compressed) = {
        let raw = zip.by_index_raw(index)?;
        if !raw.is_file()
            || raw.encrypted()
            || !matches!(
                raw.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            )
        {
            return Err(io::Error::other("Unsupported resource entry"));
        }
        (raw.size(), raw.compressed_size())
    };
    if expanded > cap || compressed > cap {
        return Err(io::Error::other("Resource entry exceeds its read budget"));
    }
    let data = read_bounded(zip.by_index(index)?, cap)?;
    if data.len() as u64 != expanded {
        return Err(io::Error::other("Truncated or mismatched resource entry"));
    }
    Ok(Some(data))
}

struct ScannedImages {
    images: HashMap<Key, RgbaImage>,
    shared: HashMap<&'static str, RgbaImage>,
    rejected: usize,
}

fn open(path: &Path) -> Result<ScannedImages, Problem> {
    let file = ordinary_file(path, MAX_ARCHIVE_BYTES).map_err(|_| Problem::Archive)?;
    // Parse the same bytes we preflight even if the user's ZIP is being
    // replaced at the same time. The raw archive buffer is released after scan.
    let bytes = read_bounded(file, MAX_ARCHIVE_BYTES).map_err(|_| Problem::Archive)?;
    let (count, central) = preflight(&bytes).ok_or(Problem::Archive)?;
    let mut zip = ZipArchive::new(Cursor::new(bytes.as_slice())).map_err(|_| Problem::Archive)?;
    if zip.has_duplicate_names() {
        return Err(Problem::Duplicate);
    }
    if zip.len() != count || zip.central_directory_start() != central as u64 || zip.offset() != 0 {
        return Err(Problem::Archive);
    }
    load_texture_members(|name,cap|read_member(&mut zip,name,cap))
}

// Same key allowlist, PNG validation, asset priority and quality decisions
// for ZIP and ordinary user-selected directory. No extraction.
fn load_texture_members(mut member:impl FnMut(&str,u64)->io::Result<Option<Vec<u8>>>) -> Result<ScannedImages,Problem> {
    let descriptor = member( "pack.mcmeta", MAX_METADATA)
        .map_err(|_| Problem::Metadata)?
        .ok_or(Problem::Metadata)?;
    let value: serde_json::Value =
        serde_json::from_slice(&descriptor).map_err(|_| Problem::Metadata)?;
    if !value["pack"].is_object() {
        return Err(Problem::Metadata);
    }
    let mut images =
        HashMap::with_capacity(Key::SUPPORTED_FROM_PACK.len() + Key::SUPPLEMENTAL_FROM_PACK.len() + Key::ADDITIONAL_ITEM_FROM_PACK.len() + Key::NATURE_ITEM_FROM_PACK.len());
    let mut rejected = 0;
    for key in Key::SUPPORTED_FROM_PACK
        .into_iter()
        .chain(Key::SUPPLEMENTAL_FROM_PACK)
    {
        let name = format!("assets/minecraft/textures/{}", key.relative_path());
        match member( &name, MAX_PNG_BYTES) {
            Ok(None) => {}
            Ok(Some(bytes)) => match decode_png(&bytes) {
                Some(loaded) => {
                    images.insert(key, loaded);
                }
                None => rejected += 1,
            },
            Err(_) => rejected += 1,
        }
    }
    // These are optional named icon paths; malformed/missing optional files
    // cannot degrade or inflate the established 12+3 pack accounting.
    for key in Key::ADDITIONAL_ITEM_FROM_PACK.into_iter().chain(Key::NATURE_ITEM_FROM_PACK) {
        let name=format!("assets/minecraft/textures/{}",key.relative_path());
        if let Ok(Some(bytes))=member(&name,MAX_PNG_BYTES)
            && let Some(image)=decode_png(&bytes) {
            images.insert(key,image);
        }
    }
    let mut shared = HashMap::with_capacity(shared_texture_keys().len());
    for &key in shared_texture_keys() {
        let local = key
            .strip_prefix("block/")
            .and_then(|k| k.strip_suffix(".png"))
            .expect("validated cube art key");
        if !crate::ore_visual264::has_texture(key) && CubeRegistry::embedded()
            .by_atomic(&format!("atomic:{local}"))
            .is_some_and(|r| r.creative_version() >= 8)
        {
            continue;
        }
        let name = format!("assets/minecraft/textures/{key}");
        if let Ok(Some(bytes)) = member( &name, MAX_PNG_BYTES)
            && let Some(image) = decode_png(&bytes)
        {
            shared.insert(key, image);
        }
        // Optional cube textures never affect the original coverage or errors.
    }
    Ok(ScannedImages {
        images,
        shared,
        rejected,
    })
}

fn decode_png(data: &[u8]) -> Option<RgbaImage> {
    let header = data.get(..24)?;
    if header[..8] != *b"\x89PNG\r\n\x1a\n" || header[12..16] != *b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(header[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(header[20..24].try_into().ok()?);
    if w != h || ![16, 32, 64, 128].contains(&w) {
        return None;
    }
    let mut reader = Reader::with_format(Cursor::new(data), ImageFormat::Png);
    let mut limits = image::io::Limits::default();
    limits.max_image_width = Some(128);
    limits.max_image_height = Some(128);
    limits.max_alloc = Some(4 * 1024 * 1024);
    reader.limits(limits);
    let png = reader.decode().ok()?.into_rgba8();
    (png.dimensions() == (w, h)).then_some(png)
}

/// Only an intentionally supplied surface for our named, one-material cube
/// model. Do not treat similarly named unverified vanilla surfaces as ours.
/// No recursive scan, archive extraction, network or filesystem writes.
/// Validate each individual directory and the fixed allowlisted filename.
pub(crate) fn read_owned_atomic_surface(root: &Path, key: &str) -> Option<RgbaImage> {
    if !shared_texture_keys().contains(key) {
        return None;
    }
    let leaf = key.strip_prefix("block/")?;
    let id = leaf.strip_suffix(".png")?;
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return None;
    }
    let mut path = root.to_path_buf();
    if !ordinary_directory(&path) {
        return None;
    }
    for component in ["assets", "atomic", "textures", "block"] {
        path.push(component);
        if !ordinary_directory(&path) {
            return None;
        }
    }
    let f = ordinary_file(&path.join(leaf), MAX_PNG_BYTES).ok()?;
    decode_png(&read_bounded(f, MAX_PNG_BYTES).ok()?)
}

pub(crate) fn read_exact_owned(root: &Path, key: Key) -> Option<RgbaImage> {
    read_exact_owned_path(root, key.relative_path())
}

pub(crate) fn read_exact_shared(root: &Path, key: &str) -> Option<RgbaImage> {
    if !shared_texture_keys().contains(key) {
        return None;
    }
    read_exact_owned_path(root, key)
}

fn read_exact_owned_path(root: &Path, key: &str) -> Option<RgbaImage> {
    let textures = root.join("textures");
    let path = textures.join(key);
    if !ordinary_directory(root)
        || !ordinary_directory(&textures)
        || !ordinary_directory(path.parent()?)
    {
        return None;
    }
    let bytes = read_bounded(ordinary_file(&path, MAX_PNG_BYTES).ok()?, MAX_PNG_BYTES).ok()?;
    decode_png(&bytes)
}

/// Optional local originals override only one of the known authored equipment
/// filenames. No discovery, archive extraction, or guessed key is permitted.
pub(crate) fn read_owned_atelier_sprite(root:&Path,path:&str)->Option<RgbaImage> {
    if !crate::atelier264::ICONS.lines().any(|k|k==path) {return None;}
    read_exact_owned_path(root,path)
}

#[cfg(feature="candidate-pack-stack264")]
#[path="resource_pack_selection264.rs"]
pub mod selection264;
