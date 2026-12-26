//! Runtime visual keys are intentionally independent of world/material and
//! inventory IDs. Source selection changes pixels, never mechanics/save data.
use crate::{
    Axis, Cell, Material, Tile, app,
    catalog::{Item, catalog},
    resource_packs::{Key, LocalPack, read_exact_owned, read_exact_shared, shared_texture_keys},
};
use image::RgbaImage;
use macroquad::prelude::*;
use std::{collections::HashMap, path::PathBuf, sync::Arc};

const SURFACES: [Key; 25] = [
    Key::GrassTop,
    Key::GrassSide,
    Key::Dirt,
    Key::Stone,
    Key::OakLog,
    Key::OakLogTop,
    Key::OakPlanks,
    Key::Cobblestone,
    Key::WorkbenchTop,
    Key::WorkbenchFront,
    Key::WorkbenchSide,
    Key::CoalOre,
    Key::IronOre,
    Key::CoalBlock,
    Key::IronBlock,
    Key::RawIronBlock,
    Key::FurnaceTop, Key::FurnaceSide, Key::FurnaceFront, Key::BlastFurnaceTop, Key::BlastFurnaceSide, Key::BlastFurnaceFront, Key::SmokerTop, Key::SmokerSide, Key::SmokerFront,
];
const ICONS: [Key; 5] = [
    Key::Stick,
    Key::Coal,
    Key::RawIron,
    Key::WoodenPickaxe,
    Key::StonePickaxe,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Own,
    LocalPack,
    /// Original licensed procedural source (not a user pack or an Atomic-authored swatch).
    LicensedDonor,
    Placeholder,
}
#[derive(Clone, Default)]
pub struct ArtInput {
    pub root: Option<PathBuf>,
    pub pack: Arc<LocalPack>,
}
pub struct Pixels {
    pub rgba: RgbaImage,
    pub source: Source,
}

pub fn face_key(material: Material, normal: Cell, axis: Axis) -> Key {
    use Key::*;
    match material {
        Material::Grass => match normal[1] {
            1 => GrassTop,
            -1 => Dirt,
            _ => GrassSide,
        },
        Material::Dirt => Dirt,
        Material::Stone => Stone,
        Material::Wood => {
            if normal[axis.component()] != 0 {
                OakLogTop
            } else {
                OakLog
            }
        }
        Material::Planks | Material::OakFenceGate => OakPlanks,
        Material::Cobblestone => Cobblestone,
        // Existing save has no facing for these stations. One -Z front for every
        // new and old station; no claim that placement rotation is implemented.
        Material::Furnace => if normal[1] != 0 {FurnaceTop} else if normal[2] == -1 {FurnaceFront} else {FurnaceSide},
        Material::BlastFurnace => if normal[1] != 0 {BlastFurnaceTop} else if normal[2] == -1 {BlastFurnaceFront} else {BlastFurnaceSide},
        Material::Smoker => if normal[1] != 0 {SmokerTop} else if normal[2] == -1 {SmokerFront} else {SmokerSide},
        Material::CraftingTable => match normal[1] {
            1 => WorkbenchTop,
            -1 => OakPlanks,
            // Atomic has no serialized workbench rotation. Retain a fixed
            // front/side mapping, and do not claim a Java model import.
            _ if normal[2] != 0 => WorkbenchFront,
            _ => WorkbenchSide,
        },
        Material::CoalOre => CoalOre,
        Material::IronOre => IronOre,
        Material::CoalBlock => CoalBlock,
        Material::IronBlock => IronBlock,
        Material::RawIronBlock => RawIronBlock,
    }
}

fn previously_embedded(key: Key) -> Option<Tile> {
    match key {
        Key::GrassTop => Some(Tile::GrassTop),
        Key::GrassSide => Some(Tile::GrassSide),
        Key::Dirt => Some(Tile::Dirt),
        Key::Stone => Some(Tile::Stone),
        Key::OakLog => Some(Tile::Bark),
        Key::OakLogTop => Some(Tile::WoodEnd),
        _ => None,
    }
}
fn fallback(key: Key) -> Tile {
    match key {
        Key::WorkbenchFront | Key::WorkbenchSide => Tile::Bark,
        Key::WorkbenchTop | Key::OakPlanks => Tile::WoodEnd,
        _ => Tile::Stone,
    }
}
fn own(art: &ArtInput, key: Key) -> Option<Pixels> {
    let rgba = read_exact_owned(art.root.as_deref()?, key)?;
    Some(Pixels {
        rgba,
        source: Source::Own,
    })
}
fn external(art: &ArtInput, key: Key) -> Option<Pixels> {
    let rgba = art.pack.image(key)?.clone();
    Some(Pixels {
        rgba,
        source: Source::LocalPack,
    })
}
fn resource(path: &str) -> Option<Pixels> {
    crate::atelier264::resources::pixels(path).map(|rgba| Pixels { rgba, source: Source::Own })
}

pub fn block_pixels(art: &ArtInput, legacy: Option<&RgbaImage>, key: Key) -> Pixels {
    if let Some(exact) = own(art, key) {
        return exact;
    }
    if crate::ore_visual264::has_texture(key.relative_path()) {
        if let Some(rgba)=art.root.as_deref().and_then(|root| crate::resource_packs::read_owned_atomic_surface(root,key.relative_path())) {
            return Pixels { rgba, source: Source::Own };
        }
    }
    if key == Key::GrassTop
        && let Some(rgba) = legacy
    {
        return Pixels {
            rgba: rgba.clone(),
            source: Source::Own,
        };
    }
    let built_in = previously_embedded(key);
    if built_in.is_none()
        && let Some(pixels) = external(art, key)
    {
        return pixels;
    }
    if let Some(pixels) = resource(key.relative_path()) {
        return pixels;
    }
    if let Some(rgba) = crate::ore_visual264::texture_pixels(key.relative_path()) {
        return Pixels { rgba, source: Source::LicensedDonor };
    }
    let (tile, source) =
        built_in.map_or((fallback(key), Source::Placeholder), |t| (t, Source::Own));
    Pixels {
        rgba: image::load_from_memory_with_format(tile.png(), image::ImageFormat::Png)
            .expect("verified embedded Atomic texture")
            .into_rgba8(),
        source,
    }
}
pub fn icon_pixels(art: &ArtInput, key: Key) -> Option<Pixels> {
    // These exact cutouts already exist in the original nature atlas. Both
    // authorized item overrides precede either block override, then stock art.
    // No water, leaves, inferred names or unrelated cube models are admitted.
    if let Some(block) = key.nature_block_path() {
        return own(art,key)
            .or_else(|| external(art,key))
            .or_else(|| shared_block_pixels(art,block))
            .or_else(|| crate::seeded_visual264::nature_pixels(block)
                .map(|rgba| Pixels { rgba, source: Source::Own }));
    }
    if !ICONS.contains(&key) && !Key::ADDITIONAL_ITEM_FROM_PACK.contains(&key) {
        return None;
    }
    own(art, key)
        .or_else(|| external(art, key))
        .or_else(|| resource(key.relative_path()))
        .or_else(|| {
            crate::mineral_icon264::texture_pixels(key.relative_path()).map(|rgba| Pixels {
                rgba, source: Source::LicensedDonor,
            })
        })
}

fn equipment_pixels(art: &ArtInput, path: &str) -> Option<Pixels> {
    // A stick and the two starter picks share the pack-aware icon map.
    if ICONS.iter().any(|key| key.relative_path() == path)
        || !crate::atelier264::ICONS.lines().any(|entry| entry == path)
    {
        return None;
    }
    let rgba = art.root.as_deref()
        .and_then(|root| crate::resource_packs::read_owned_atelier_sprite(root, path))
        .or_else(|| crate::atelier264::resources::pixels(path))?;
    Some(Pixels { rgba, source: Source::Own })
}

// Deliberately exact full registry IDs, never prefixes or a name inferred
// from initials. Legacy aliases resolve through catalog().item first.
fn sprite_key(java_key:&str)->Option<Key> {
    Some(match java_key {
        "minecraft:stick"=>Key::Stick,
        "minecraft:coal"=>Key::Coal,
        "minecraft:raw_iron"=>Key::RawIron,
        "minecraft:wooden_pickaxe"=>Key::WoodenPickaxe,
        "minecraft:stone_pickaxe"=>Key::StonePickaxe,
        "minecraft:iron_ingot"=>Key::IronIngot,
        "minecraft:gold_ingot"=>Key::GoldIngot,
        "minecraft:copper_ingot"=>Key::CopperIngot,
        "minecraft:raw_gold"=>Key::RawGold,
        "minecraft:raw_copper"=>Key::RawCopper,
        "minecraft:diamond"=>Key::Diamond,
        "minecraft:emerald"=>Key::Emerald,
        "minecraft:lapis_lazuli"=>Key::LapisLazuli,
        "minecraft:amethyst_shard"=>Key::AmethystShard,
        "minecraft:redstone"=>Key::Redstone,
        "minecraft:charcoal"=>Key::Charcoal,
        "minecraft:poppy"=>Key::Poppy,
        "minecraft:dandelion"=>Key::Dandelion,
        "minecraft:short_grass"=>Key::ShortGrass,
        "minecraft:fern"=>Key::Fern,
        "minecraft:red_mushroom"=>Key::RedMushroom,
        "minecraft:brown_mushroom"=>Key::BrownMushroom,
        "minecraft:sugar_cane"=>Key::SugarCane,
        _=>return None,
    })
}
enum ItemVisual {
    Sprite(Key),
    LegacyOre(Material),
    SharedOre(&'static crate::shared_cubes::CubeEntry),
}
fn item_visual(java_key:&str)->Option<ItemVisual> {
    if let Some(key)=sprite_key(java_key) {return Some(ItemVisual::Sprite(key));}
    match java_key {
        "minecraft:coal_ore"=>Some(ItemVisual::LegacyOre(Material::CoalOre)),
        "minecraft:iron_ore"=>Some(ItemVisual::LegacyOre(Material::IronOre)),
        key if crate::ore_visual264::has_surface(key) => crate::ordinary_ores264::cube(key)
            .or_else(|| crate::ordinary_stochastic_ore264::cube(key))
            .map(ItemVisual::SharedOre),
        _ => None,
    }
}

/// A visual lookup only. Material identity is shared by the hotbar, held
/// model, and dropped model. This grants no new placeable or mineable IDs.
pub(crate) fn item_block(item: Item) -> Option<crate::BlockAt> {
    let def = catalog().item(item);
    if let Some(material) = def.place {
        return Some(crate::BlockAt::Legacy(material));
    }
    match item_visual(&def.java_key) {
        Some(ItemVisual::LegacyOre(m)) => Some(crate::BlockAt::Legacy(m)),
        Some(ItemVisual::SharedOre(cube)) => Some(crate::BlockAt::Shared(cube)),
        Some(ItemVisual::Sprite(_)) => None,
        None => crate::ordinary_shared264::cube(&def.java_key).map(crate::BlockAt::Shared),
    }
}

fn mineral_backdrop(key:Key,source:Source)->Option<[u8;3]> {
    if source!=Source::LicensedDonor {return None;}
    // The hotbar selected recess is brighter than the inventory; use a
    // measured neutral backing in both. Preserve exact donor cutout RGBA.
    match key {
        Key::Coal|Key::Charcoal=>Some([157,165,179]),
        Key::LapisLazuli=>Some([220,224,230]),
        Key::IronIngot|Key::GoldIngot|Key::CopperIngot|Key::Diamond|
        Key::Emerald|Key::AmethystShard|Key::Redstone|
        Key::RawIron|Key::RawGold|Key::RawCopper=>Some([6,8,12]),
        _=>None,
    }
}
fn shared_block_pixels(art: &ArtInput, key: &str) -> Option<Pixels> {
    let path = key.strip_prefix("block/")?.strip_suffix(".png")?;
    if !crate::ore_visual264::has_texture(key) && crate::shared_cubes::CubeRegistry::embedded()
        .by_atomic(&format!("atomic:{path}"))
        .is_some_and(|r| r.creative_version() >= 8)
    {
        // This is an explicit Atomic cube surface; it says nothing about
        // which faces, rotations or files an original-game model would use.
        let rgba = crate::resource_packs::read_owned_atomic_surface(art.root.as_deref()?, key)?;
        return Some(Pixels {
            rgba,
            source: Source::Own,
        });
    }
    if let Some(rgba) = art
        .root
        .as_deref()
        .and_then(|root| read_exact_shared(root, key))
    {
        return Some(Pixels {
            rgba,
            source: Source::Own,
        });
    }
    if crate::ore_visual264::has_texture(key) {
        if let Some(rgba)=art.root.as_deref().and_then(|root| crate::resource_packs::read_owned_atomic_surface(root,key)) {
            return Some(Pixels { rgba, source: Source::Own });
        }
    }
    if let Some(rgba)=art.pack.shared_image(key) {
        return Some(Pixels { rgba: rgba.clone(), source: Source::LocalPack });
    }
    if crate::ore_visual264::has_texture(key) {
        return resource(key).or_else(|| crate::ore_visual264::texture_pixels(key).map(|rgba| Pixels {
            rgba, source: Source::LicensedDonor,
        }));
    }
    None
}

fn shared_resolved(art: &ArtInput, key: &str) -> Option<Pixels> {
    shared_block_pixels(art, key)
        .or_else(|| resource(key))
        .or_else(|| crate::seeded_visual264::nature_pixels(key).map(|rgba| Pixels { rgba, source: Source::Own }))
        .or_else(|| expansion_placeholder(key).map(|rgba| Pixels { rgba, source: Source::Placeholder }))
}

/// Procedural Atomic placeholder (not an imported or reconstructed Java image).
/// The optional named own art and authorized local pack retain precedence.
fn expansion_placeholder(key: &str) -> Option<RgbaImage> {
    let path = key.strip_prefix("block/")?.strip_suffix(".png")?;
    let registry = crate::shared_cubes::CubeRegistry::embedded();
    let row = registry.by_atomic(&format!("atomic:{path}"))?;
    if let Some((_, rgb, seed)) = row.masonry_visual() {
        // Original procedural illustration, not a reconstruction of Java pixels.
        // Family swatch hue plus unique pinned state seed and geometric joints.
        let brick = path.contains("bricks") || path.contains("tiles");
        let polished = path.contains("polished");
        return Some(RgbaImage::from_fn(16, 16, |x, y| {
            let noise = ((u32::from(seed).wrapping_mul(2654435761)
                ^ x.wrapping_mul(7919)
                ^ y.wrapping_mul(104729))
            .rotate_left((x + y) % 23)
                % 23) as i16
                - 11;
            let joint = if brick && (y % 8 == 0 || (x + y / 8 * 3) % 8 == 0) {
                -38
            } else if polished {
                9
            } else {
                0
            };
            let [r, g, b] = rgb.map(|c| (i16::from(c) + noise + joint).clamp(0, 255) as u8);
            // Distinct deterministic swatches even when families share a hue.
            let accent = if x == 0 && y < 16 && (seed & (1u16 << y)) != 0 {
                12u8
            } else {
                0
            };
            image::Rgba([r.saturating_add(accent), g, b, 255])
        }));
    }
    if !row.is_expansion() {
        return None;
    }
    let family = row.family_name();
    let rgb: [u8; 3] = match family {
        "wool" => match path.strip_suffix("_wool")? {
            "white" => [222, 225, 222],
            "orange" => [230, 130, 58],
            "magenta" => [185, 72, 168],
            "light_blue" => [101, 175, 218],
            "yellow" => [233, 211, 74],
            "lime" => [141, 199, 66],
            "pink" => [223, 144, 177],
            "gray" => [88, 94, 100],
            "light_gray" => [160, 164, 166],
            "cyan" => [67, 168, 173],
            "purple" => [146, 94, 192],
            "blue" => [78, 109, 185],
            "brown" => [138, 90, 58],
            "green" => [99, 141, 74],
            "red" => [192, 75, 79],
            "black" => [47, 50, 59],
            _ => return None,
        },
        "planks" => match path.strip_suffix("_planks")? {
            "spruce" => [127, 87, 62],
            "birch" => [218, 190, 126],
            "jungle" => [176, 116, 76],
            "acacia" => [199, 119, 79],
            "cherry" => [229, 164, 168],
            "dark_oak" => [91, 70, 53],
            "pale_oak" => [209, 207, 187],
            "mangrove" => [147, 65, 56],
            "poplar" => [209, 182, 99],
            "bamboo" => [196, 184, 76],
            "crimson" => [140, 74, 112],
            "warped" => [57, 148, 136],
            _ => return None,
        },
        "stone_bricks" => match path {
            "stone_bricks" => [125, 133, 145],
            "mossy_stone_bricks" => [110, 136, 100],
            "cracked_stone_bricks" => [108, 114, 124],
            "chiseled_stone_bricks" => [151, 145, 141],
            _ => return None,
        },
        _ => return None,
    };
    Some(RgbaImage::from_fn(16, 16, |x, y| {
        // Simple, original geometric swatches. Material class and colour are
        // distinguishable even with zero local artwork.
        let shift: i16 = match family {
            "wool" => {
                if (x + y) % 2 == 0 {
                    8
                } else {
                    -8
                }
            }
            "planks" => {
                if y % 4 == 0 {
                    -28
                } else if (x + y / 4 * 3) % 7 == 0 {
                    10
                } else {
                    0
                }
            }
            "stone_bricks" => {
                if y % 8 == 0 || (x + y / 8 * 4) % 8 == 0 {
                    -35
                } else {
                    ((x * 3 + y * 5) % 9) as i16 - 4
                }
            }
            _ => 0,
        };
        let [r, g, b] = rgb.map(|c| (i16::from(c) + shift).clamp(0, 255) as u8);
        image::Rgba([r, g, b, 255])
    }))
}
/// Only an existing distinct original author swatch qualifies for the
/// ordinary family. Named user-authorized artwork keeps existing precedence
/// at actual upload; this does not read or alter any user's resource pack.
pub(crate) fn has_original_shared_surface(entry:&crate::shared_cubes::CubeEntry)->bool{
    crate::ore_visual264::has_surface(entry.java_key()) ||
        expansion_placeholder(entry.texture(crate::shared_cubes::Face::PositiveY)).is_some()
}
pub fn face_tint(material: Material, source: Source) -> [f32; 3] {
    if source == Source::Placeholder {
        material.tint()
    } else {
        [1.; 3]
    }
}

struct Sprite {
    texture: Texture2D,
    relief: crate::motion::relief::Relief,
}

impl Sprite {
    fn new(pixels: &RgbaImage) -> Self {
        Self { texture: app::upload(pixels), relief: crate::motion::relief::Relief::new(pixels) }
    }
}

pub(crate) struct GpuArt {
    pub(crate) vary_stock_grass: bool,
    blocks: Vec<(Texture2D, Source)>,
    icons: HashMap<Key, (Sprite, Source)>,
    equipment: HashMap<&'static str, Sprite>,
    sprite_batch: std::cell::RefCell<crate::motion::relief::Batch>,
    native_tiles: HashMap<u32,usize>,
    shared: HashMap<&'static str, usize>,
}
// A QA-only receipt of the actual decoded pixels handed to the native renderer.
fn gpu_input_receipt(key:&str, rgba:&RgbaImage) {
    if (matches!(key, "block/andesite.png" | "block/cobblestone.png") || Key::NATURE_ITEM_FROM_PACK.iter().any(|k|k.relative_path()==key)) && std::env::var("ATOMIC_GUI_PROBE").as_deref()==Ok("1") {
        use sha2::{Digest,Sha256};
        eprintln!("Atomic GUI texture upload: {key} {w}x{h} rgba={:x}",Sha256::digest(rgba.as_raw()),w=rgba.width(),h=rgba.height());
    }
}
impl GpuArt {
    pub fn new(art: &ArtInput, legacy: Option<&RgbaImage>) -> Self {
        let receipt = |key: Key, pixels: &Pixels| {
            let (w, h) = pixels.rgba.dimensions();
            gpu_input_receipt(key.relative_path(),&pixels.rgba);
            if pixels.source != Source::Own || previously_embedded(key).is_none() || std::env::var_os("ATOMIC_VISUAL_FRAME_SAMPLE").is_some() {
                eprintln!(
                    "Atomic game texture: {} / {w}x{h} / {:?}",
                    key.relative_path(),
                    pixels.source
                );
            }
        };
        let mut blocks:Vec<_> = SURFACES
            .into_iter()
            .map(|key| {
                let pixels = block_pixels(art, legacy, key);
                receipt(key, &pixels);
                (app::upload(&pixels.rgba), pixels.source)
            })
            .collect();
        blocks.push((app::upload(&RgbaImage::from_pixel(1,1,image::Rgba([255;4]))),Source::Placeholder));
        let icons = ICONS
            .into_iter()
            .chain(Key::ADDITIONAL_ITEM_FROM_PACK)
            .chain(Key::NATURE_ITEM_FROM_PACK)
            .filter_map(|key| {
                let pixels = icon_pixels(art,key)?;
                receipt(key, &pixels);
                Some((key, (Sprite::new(&pixels.rgba), pixels.source)))
            })
            .collect();
        Self {
            blocks,
            icons,
            vary_stock_grass: legacy.is_none() && own(art, Key::GrassTop).is_none(),
            equipment: crate::atelier264::ICONS.lines().filter_map(|path| {
                let id = path.strip_prefix("item/")?.strip_suffix(".png")?;
                let pixels = equipment_pixels(art, path)?;
                Some((id, Sprite::new(&pixels.rgba)))
            }).collect(),
            native_tiles: HashMap::new(),
            shared: HashMap::new(),
            sprite_batch: std::cell::RefCell::new(crate::motion::relief::Batch::new()),
        }
    }

    /// Creative opt-in: keep all old terrain indices and append named cube
    /// textures. All missing named textures share one neutral fallback slot.
    pub fn new_with_shared(art: &ArtInput, legacy: Option<&RgbaImage>) -> Self {
        Self::new_shared_subset(art, legacy, |_| true)
    }
    pub fn new_with_ordinary_shared(art: &ArtInput, legacy: Option<&RgbaImage>) -> Self {
        Self::new_shared_subset(art, legacy, |key| {
            crate::ore_visual264::has_texture(key) || crate::exploration264::OPTIONAL_SURFACES.iter().any(|(_,p)|*p==key) ||
            key.strip_prefix("block/").and_then(|k| k.strip_suffix(".png"))
                .is_some_and(|k| crate::ordinary_shared264::cube(&format!("minecraft:{k}")).is_some())
        })
    }
    fn new_shared_subset(
        art: &ArtInput,
        legacy: Option<&RgbaImage>,
        include: impl Fn(&str) -> bool,
    ) -> Self {
        let mut gpu = Self::new(art, legacy);
        let fallback =
            image::load_from_memory_with_format(Tile::Stone.png(), image::ImageFormat::Png)
                .expect("verified embedded Atomic texture")
                .into_rgba8();
        let fallback_index = gpu.blocks.len();
        gpu.blocks
            .push((app::upload(&fallback), Source::Placeholder));
        for &key in shared_texture_keys() {
            if !include(key) {
                continue;
            }
            let index = if let Some(pixels) = shared_resolved(art, key) {
                gpu_input_receipt(key,&pixels.rgba);
                let (w, h) = pixels.rgba.dimensions();
                eprintln!("Atomic game texture: {key} / {w}x{h} / {:?}", pixels.source);
                let index = gpu.blocks.len();
                gpu.blocks.push((app::upload(&pixels.rgba), pixels.source));
                index
            } else {
                let (w, h) = fallback.dimensions();
                eprintln!("Atomic game texture: {key} / {w}x{h} / Placeholder");
                fallback_index
            };
            gpu.shared.insert(key, index);
        }
        gpu
    }

    /// Only constructed for generated worlds. Older saves and lesson modes keep their own atlas.
    pub fn load_native_tiles(&mut self){
        for (tile,pixels) in crate::seeded_visual264::surfaces(){
            let index=self.blocks.len(); self.blocks.push((app::upload(&pixels),Source::LicensedDonor)); self.native_tiles.insert(tile,index);
        }
        if std::env::var("ATOMIC_GUI_PROBE").as_deref()==Ok("1"){
            eprintln!("Atomic native tiles uploaded: {} MIT terrain tiles", self.native_tiles.len());
        }
    }
    /// The returned index matches `surfaces()` for this art instance.
    pub fn shared_face(&self, key: &str) -> Option<(usize, &Texture2D, Source)> {
        let index = *self.shared.get(key)?;
        let (texture, source) = self.blocks.get(index)?;
        Some((index, texture, *source))
    }
    /// Preserve existing authored/selected art; prefer the real MIT donor tile over its preview swatch.
    pub fn native_face(&self,id:u16,state:u8,dir:Cell)->(usize,&Texture2D,[f32;3]){
        if let Some(key)=crate::exploration264::surface_key(id) {
            if let Some((i,tex,Source::Own|Source::LocalPack))=self.shared_face(key) {
                return (i,tex,[1.;3])
            }
        }
        let tile=if atomic_voxelgen::block::is_plant(id){atomic_voxelgen::block::crop_tile(id,state)}else{atomic_voxelgen::block::face_tile(id,dir)};
        if let Some(&i)=self.native_tiles.get(&tile){return (i,&self.blocks[i].0,[1.;3])}
        let i=SURFACES.len();(i,&self.blocks[i].0,atomic_voxelgen::block::face_color(id,dir))
    }
    pub fn surfaces(&self) -> impl Iterator<Item = &Texture2D> {
        self.blocks.iter().map(|pair| &pair.0)
    }
    pub fn face(
        &self,
        material: Material,
        normal: Cell,
        axis: Axis,
    ) -> (usize, &Texture2D, Source) {
        let key = face_key(material, normal, axis);
        let index = SURFACES
            .iter()
            .position(|k| *k == key)
            .expect("all visual block faces listed");
        let (t, source) = &self.blocks[index];
        (index, t, *source)
    }
    /// A contrasting neutral UI backing only for selected licensed donor
    /// cutouts. Actual RGBA and all existing user/own art are unchanged.
    pub(crate) fn item_backdrop(&self,item:Item)->Option<[u8;3]> {
        let key=sprite_key(catalog().item(item).java_key.as_str())?;
        let (_,source)=self.icons.get(&key)?;
        mineral_backdrop(key,*source)
    }
    pub(crate) fn item_sprite(&self, item: Item) -> Option<&Texture2D> {
        self.sprite(item).map(|s| &s.texture)
    }
    pub(crate) fn draw_relief(&self, item: Item, pose: Mat4, depth: f32) -> bool {
        let Some(s) = self.sprite(item) else {return false};
        self.sprite_batch.borrow_mut().draw(&s.texture, &s.relief, pose, depth);
        true
    }
    fn sprite(&self, item: Item) -> Option<&Sprite> {
        let java = catalog().item(item).java_key.as_str();
        if let Some(ItemVisual::Sprite(key)) = item_visual(java) {
            return self.icons.get(&key).map(|(texture, _)| texture);
        }
        self.equipment.get(java.strip_prefix("minecraft:")?)
    }
}

#[cfg(test)]
mod shared_tests {
    use super::*;
    #[test]
    fn nature_assets_use_the_default_resolver_without_overriding_local_pack() {
        let home=tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join("textures/block")).unwrap();
        let mut zip=ZipWriter::new(fs::File::create(home.path().join(crate::resource_packs::ARCHIVE_NAME)).unwrap());
        zip.start_file("pack.mcmeta",SimpleFileOptions::default()).unwrap();
        zip.write_all(br#"{"pack":{}}"#).unwrap();
        for key in Key::SUPPORTED_FROM_PACK.into_iter().map(|k|k.relative_path()).chain(crate::seeded_visual264::NATURE_PATHS){
            zip.start_file(format!("assets/minecraft/textures/{key}"),SimpleFileOptions::default()).unwrap();
            zip.write_all(&rgba_png(77)).unwrap();
        }
        zip.finish().unwrap();
        let art=ArtInput{root:Some(home.path().to_path_buf()),pack:Arc::new(LocalPack::scan(home.path()))};
        for key in crate::seeded_visual264::NATURE_PATHS {
            let default=shared_resolved(&ArtInput::default(),key).expect(key);
            assert_eq!(default.source,Source::Own);
            assert_eq!(default.rgba.dimensions(),(64,64));
            let pack=shared_resolved(&art,key).unwrap();
            assert_eq!(pack.source,Source::LocalPack);
            assert_eq!(*pack.rgba.get_pixel(0,0),Rgba([77,37,91,255]));
            let path=home.path().join("textures").join(key);
            fs::write(&path,rgba_png(211)).unwrap();
            let own=shared_resolved(&art,key).unwrap();
            assert_eq!(own.source,Source::Own);
            assert_eq!(*own.rgba.get_pixel(0,0),Rgba([211,37,91,255]));
            fs::remove_file(path).unwrap();
        }
    }
    #[test]
    fn existing_cross_plant_item_pixels_preserve_exact_rgba_and_override_precedence() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join("textures/block")).unwrap();
        fs::create_dir_all(home.path().join("textures/item")).unwrap();
        let archive = home.path().join(crate::resource_packs::ARCHIVE_NAME);
        let mut zip = ZipWriter::new(fs::File::create(&archive).unwrap());
        zip.start_file("pack.mcmeta", SimpleFileOptions::default()).unwrap();
        zip.write_all(br#"{"pack":{}}"#).unwrap();
        for key in Key::NATURE_ITEM_FROM_PACK {
            for (path,value) in [(key.relative_path(),77),(key.nature_block_path().unwrap(),88)] {
                zip.start_file(format!("assets/minecraft/textures/{path}"), SimpleFileOptions::default()).unwrap();
                zip.write_all(&rgba_png(value)).unwrap();
            }
        }
        zip.finish().unwrap();
        let art = ArtInput { root: Some(home.path().into()), pack: Arc::new(LocalPack::scan(home.path())) };
        assert_eq!((art.pack.loaded(),art.pack.supplemental_loaded(),art.pack.rejected),(0,0,0));
        for key in Key::NATURE_ITEM_FROM_PACK {
            let block = key.nature_block_path().unwrap();
            let path = key.relative_path();
            let java = format!("minecraft:{}",path.strip_prefix("item/").unwrap().strip_suffix(".png").unwrap());
            let item = catalog().item_from_java(&java).expect(&java);
            assert!(matches!(item_visual(&java),Some(ItemVisual::Sprite(found)) if found==key));
            assert!(item_block(item).is_none(),"{java} must be a cutout, not a cube");
            let stock = icon_pixels(&ArtInput::default(),key).unwrap();
            assert_eq!(stock.source,Source::Own);
            assert_eq!(stock.rgba,crate::seeded_visual264::nature_pixels(block).unwrap());
            assert_eq!(stock.rgba.dimensions(),(64,64));
            assert!(stock.rgba.pixels().any(|p|p[3]==0));
            assert!(stock.rgba.pixels().any(|p|p[3]==255));
            let own_block=home.path().join("textures").join(block);
            fs::write(&own_block,rgba_png(200)).unwrap();
            assert_eq!(*icon_pixels(&art,key).unwrap().rgba.get_pixel(0,0),Rgba([77,37,91,255]));
            let own_item=home.path().join("textures").join(path);
            fs::write(&own_item,rgba_png(211)).unwrap();
            assert_eq!(*icon_pixels(&art,key).unwrap().rgba.get_pixel(0,0),Rgba([211,37,91,255]));
            fs::remove_file(own_item).unwrap();
            let no_pack = ArtInput { root: art.root.clone(), ..ArtInput::default() };
            assert_eq!(*icon_pixels(&no_pack,key).unwrap().rgba.get_pixel(0,0),Rgba([200,37,91,255]));
            fs::remove_file(own_block).unwrap();
        }
        // Independent block-only archive proves a fallback when the item path
        // is absent or malformed (no read of unallowlisted IDs).
        let mut zip = ZipWriter::new(fs::File::create(&archive).unwrap());
        zip.start_file("pack.mcmeta", SimpleFileOptions::default()).unwrap();
        zip.write_all(br#"{"pack":{}}"#).unwrap();
        zip.start_file("assets/minecraft/textures/block/brown_mushroom.png",SimpleFileOptions::default()).unwrap();
        zip.write_all(&rgba_png(88)).unwrap();
        zip.start_file("assets/minecraft/textures/item/brown_mushroom.png",SimpleFileOptions::default()).unwrap();
        zip.write_all(b"not a PNG").unwrap();
        zip.finish().unwrap();
        let block_art=ArtInput { pack: Arc::new(LocalPack::scan(home.path())), ..art };
        let pixels=icon_pixels(&block_art,Key::BrownMushroom).unwrap();
        assert_eq!(pixels.source,Source::LocalPack);
        assert_eq!(*pixels.rgba.get_pixel(0,0),Rgba([88,37,91,255]));
        for unsupported in ["minecraft:oak_leaves","minecraft:water","minecraft:tall_grass","minecraft:brown_mushroom_block","minecraft:crimson_fungus","minecraft:shelf_mushroom"] {
            assert!(sprite_key(unsupported).is_none());
        }
    }
    use image::{ImageOutputFormat, Rgba};
    use std::{
        fs,
        io::{Cursor, Write},
    };
    use zip::{ZipWriter, write::SimpleFileOptions};

    fn rgba_png(value: u8) -> Vec<u8> {
        let image = RgbaImage::from_pixel(16, 16, Rgba([value, 37, 91, 255]));
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, ImageOutputFormat::Png).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn every_new_tile_reaches_a_stock_texture_upload_path() {
        use crate::atelier264::resources;

        let art = ArtInput::default();
        for path in resources::paths() {
            let selected = if path.starts_with("item/") {
                let key = ICONS.into_iter().chain(Key::ADDITIONAL_ITEM_FROM_PACK)
                    .find(|key| key.relative_path() == path);
                match key {
                    Some(key) => icon_pixels(&art, key).expect(path),
                    None => equipment_pixels(&art, path).expect(path),
                }
            } else if let Some(key) = SURFACES.into_iter().find(|key| key.relative_path() == path) {
                block_pixels(&art, None, key)
            } else {
                assert!(shared_texture_keys().contains(path), "{path}");
                shared_resolved(&art, path).expect(path)
            };
            assert_eq!(selected.source, Source::Own, "{path}");
            assert!(selected.rgba == resources::pixels(path).unwrap(), "wrong tile: {path}");
        }
    }

    #[test]
    fn equipment_keys_and_local_art_keep_their_own_slots() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join("textures/item")).unwrap();
        let art = ArtInput { root: Some(home.path().into()), ..ArtInput::default() };
        let mut count = 0;
        for path in crate::atelier264::ICONS.lines() {
            if ICONS.iter().any(|key| key.relative_path() == path) {
                assert!(equipment_pixels(&art, path).is_none());
                continue;
            }
            let name = path.strip_prefix("item/").unwrap().strip_suffix(".png").unwrap();
            let id = format!("minecraft:{name}");
            let item = catalog().item_from_java(&id).expect(path);
            assert_eq!(catalog().item(item).java_key, id);
            assert!(item_block(item).is_none(), "{id}");
            assert_eq!(equipment_pixels(&art, path).unwrap().rgba.dimensions(), (64,64));
            count += 1;
        }
        assert_eq!(count, 55);
        let path = "item/diamond_sword.png";
        fs::write(home.path().join("textures").join(path), rgba_png(71)).unwrap();
        let custom = equipment_pixels(&art, path).unwrap().rgba;
        assert_eq!(custom.dimensions(), (16, 16));
        assert!(custom.pixels().all(|px| px[0] == 71));
        assert!(equipment_pixels(&art, "item/../diamond_sword.png").is_none());
        assert!(equipment_pixels(&art, "item/diamond_axe.png").unwrap().rgba
            == crate::atelier264::resources::pixels("item/diamond_axe.png").unwrap());
    }

    #[test]
    fn mineral_items_use_exact_catalog_ids_and_admitted_ore_face_bindings() {
        let source=include_str!("../../tools/ore-visual264/reference-items.tsv");
        for line in source.lines() {
            let leaf=line.split('\t').next().unwrap();
            let java=format!("minecraft:{leaf}");
            let i=catalog().item_from_java(&java).unwrap();
            let Some(ItemVisual::Sprite(key))=item_visual(&catalog().item(i).java_key) else {panic!("missing sprite {java}")};
            assert_eq!(key.relative_path(),format!("item/{leaf}.png"));
            assert!(item_block(i).is_none(), "mineral sprite became a cube: {java}");
            assert_eq!(icon_pixels(&ArtInput::default(),key).unwrap().rgba.dimensions(), (64, 64));
        }
        for (java,kind) in [("minecraft:coal_ore",Material::CoalOre),("minecraft:iron_ore",Material::IronOre)] {
            let i=catalog().item_from_java(java).unwrap();
            assert!(matches!(item_visual(&catalog().item(i).java_key),Some(ItemVisual::LegacyOre(k)) if k==kind));
        }
        for java in ["minecraft:gold_ore","minecraft:diamond_ore","minecraft:emerald_ore","minecraft:deepslate_coal_ore","minecraft:deepslate_iron_ore","minecraft:deepslate_gold_ore","minecraft:deepslate_diamond_ore","minecraft:deepslate_emerald_ore",
            "minecraft:copper_ore","minecraft:deepslate_copper_ore","minecraft:lapis_ore","minecraft:deepslate_lapis_ore"] {
            let i=catalog().item_from_java(java).unwrap();
            let Some(ItemVisual::SharedOre(cube))=item_visual(&catalog().item(i).java_key) else {panic!("missing shared ore {java}")};
            assert_eq!(cube.java_key(),java);
            let key=cube.texture(crate::shared_cubes::Face::PositiveY);
            assert!(shared_texture_keys().contains(key));
            assert_eq!(shared_block_pixels(&ArtInput::default(),key).unwrap().source,Source::Own);
            assert!(matches!(item_block(i), Some(crate::BlockAt::Shared(c)) if c.java_key() == java));
        }
        for java in ["minecraft:diamond_sword","minecraft:redstone_ore","minecraft:deepslate_redstone_ore","atomic:coal","minecraft:coal_ore_fake"] {assert!(item_visual(java).is_none());}
    }
    #[test]
    fn resource_icon_own_pack_and_stock_precedence() {
        let home=tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join("textures/item")).unwrap();
        let pack_path=home.path().join(crate::resource_packs::ARCHIVE_NAME);
        let keys=Key::SUPPORTED_FROM_PACK.into_iter().chain(Key::SUPPLEMENTAL_FROM_PACK).chain(Key::ADDITIONAL_ITEM_FROM_PACK);
        let mut zip=ZipWriter::new(fs::File::create(&pack_path).unwrap());
        zip.start_file("pack.mcmeta",SimpleFileOptions::default()).unwrap();
        zip.write_all(br#"{"pack":{}}"#).unwrap();
        for key in keys {
            zip.start_file(format!("assets/minecraft/textures/{}",key.relative_path()),SimpleFileOptions::default()).unwrap();
            zip.write_all(&rgba_png(77)).unwrap();
        }
        zip.finish().unwrap();
        let art=ArtInput{root:Some(home.path().to_path_buf()),pack:Arc::new(LocalPack::scan(home.path()))};
        assert_eq!(art.pack.status,crate::resource_packs::PackStatus::Active);
        assert_eq!(art.pack.loaded(),12);
        assert_eq!(art.pack.supplemental_loaded(),3);
        assert_eq!(art.pack.rejected,0);
        for key in ICONS.into_iter().chain(Key::ADDITIONAL_ITEM_FROM_PACK) {
            let file=home.path().join("textures").join(key.relative_path());
            fs::write(&file,rgba_png(211)).unwrap();
            let own=icon_pixels(&art,key).unwrap();
            assert_eq!(own.source,Source::Own);
            assert_eq!(*own.rgba.get_pixel(0,0),Rgba([211,37,91,255]));
            fs::remove_file(file).unwrap();
            let local=icon_pixels(&art,key).unwrap();
            assert_eq!(local.source,Source::LocalPack);
            assert_eq!(*local.rgba.get_pixel(0,0),Rgba([77,37,91,255]));
            let stock=icon_pixels(&ArtInput::default(),key).unwrap();
            assert_eq!(stock.source,Source::Own);
            assert_eq!(stock.rgba,crate::atelier264::resources::pixels(key.relative_path()).unwrap());
        }
        assert!(icon_pixels(&ArtInput::default(),Key::Stone).is_none());
        let invalid=tempfile::tempdir().unwrap();
        let mut zip=ZipWriter::new(fs::File::create(invalid.path().join(crate::resource_packs::ARCHIVE_NAME)).unwrap());
        zip.start_file("pack.mcmeta",SimpleFileOptions::default()).unwrap();
        zip.write_all(br#"{"pack":{}}"#).unwrap();
        for key in Key::SUPPORTED_FROM_PACK.into_iter().chain(Key::SUPPLEMENTAL_FROM_PACK) {
            zip.start_file(format!("assets/minecraft/textures/{}",key.relative_path()),SimpleFileOptions::default()).unwrap();
            zip.write_all(&rgba_png(77)).unwrap();
        }
        zip.start_file("assets/minecraft/textures/item/redstone.png",SimpleFileOptions::default()).unwrap();
        zip.write_all(b"not a PNG").unwrap();
        zip.finish().unwrap();
        let art=ArtInput{root:None,pack:Arc::new(LocalPack::scan(invalid.path()))};
        assert_eq!(art.pack.status,crate::resource_packs::PackStatus::Active);
        assert_eq!((art.pack.loaded(),art.pack.supplemental_loaded(),art.pack.rejected),(12,3,0));
        assert_eq!(icon_pixels(&art,Key::Redstone).unwrap().source,Source::Own);
    }
    #[test]
    fn mineral_donor_backdrops_have_measurable_contrast_without_touching_user_pixels() {
        fn lum(c:[u8;3])->f32 {
            let [r,g,b]=c.map(|v| {let v=f32::from(v)/255.;if v<=0.04045 {v/12.92}else{((v+0.055)/1.055).powf(2.4)}});
            0.2126*r+0.7152*g+0.0722*b
        }
        for key in [Key::Coal,Key::RawIron].into_iter().chain(Key::ADDITIONAL_ITEM_FROM_PACK) {
            for source in [Source::Own,Source::LocalPack,Source::Placeholder] {assert!(mineral_backdrop(key,source).is_none());}
            let background=lum(mineral_backdrop(key,Source::LicensedDonor).expect("all donor mineral icons have stable backing"));
            let rgba=crate::mineral_icon264::texture_pixels(key.relative_path()).unwrap();
            let min=rgba.pixels().filter(|p|p[3]==255).map(|p|{
                let fg=lum([p[0],p[1],p[2]]);
                (fg.max(background)+0.05)/(fg.min(background)+0.05)
            }).fold(f32::INFINITY,f32::min);
            eprintln!("Original mineral icon {} minimum foreground contrast on stable inventory/hotbar backing: {min:.2}:1",key.relative_path());
            assert!(min>3.,"donor mineral icon contrast");
        }
        assert!(mineral_backdrop(Key::Stick,Source::LicensedDonor).is_none());
    }

    #[test]
    fn all_ore_faces_preserve_explicit_own_and_local_precedence() {
        let home = tempfile::tempdir().unwrap();
        let pack_path=home.path().join(crate::resource_packs::ARCHIVE_NAME);
        fs::create_dir_all(home.path().join("textures/block")).unwrap();
        fs::create_dir_all(home.path().join("assets/atomic/textures/block")).unwrap();
        let mut zip=ZipWriter::new(fs::File::create(&pack_path).unwrap());
        zip.start_file("pack.mcmeta",SimpleFileOptions::default()).unwrap();
        zip.write_all(br#"{"pack":{}}"#).unwrap();
        for key in crate::ore_visual264::texture_keys() {
            assert!(shared_texture_keys().contains(key));
            zip.start_file(format!("assets/minecraft/textures/{key}"),SimpleFileOptions::default()).unwrap();
            zip.write_all(&rgba_png(77)).unwrap();
            fs::write(home.path().join("textures").join(key),rgba_png(211)).unwrap();
            fs::write(home.path().join("assets/atomic/textures").join(key),rgba_png(166)).unwrap();
        }
        zip.finish().unwrap();
        let art=ArtInput{root:Some(home.path().to_path_buf()),pack:Arc::new(LocalPack::scan(home.path()))};
        assert_eq!(art.pack.loaded(),2); // pre-existing core denominator is unchanged
        assert_eq!(art.pack.supplemental_loaded(),0);
        let empty=ArtInput::default();
        for key in crate::ore_visual264::texture_keys() {
            let stock=crate::atelier264::resources::pixels(key).unwrap();
            assert_eq!(stock.dimensions(),(64,64));
            let legacy=match key {
                "block/coal_ore.png"=>Some((Key::CoalOre,Material::CoalOre)),
                "block/iron_ore.png"=>Some((Key::IronOre,Material::IronOre)),
                _=>None,
            };
            let check=|art:&ArtInput,source:Source,pixel:Option<u8>| {
                let found=shared_block_pixels(art,key).unwrap();
                assert_eq!(found.source,source);
                if let Some(pixel) = pixel {
                    assert_eq!(*found.rgba.get_pixel(0,0),Rgba([pixel,37,91,255]));
                } else {
                    assert_eq!(found.rgba, stock);
                }
                if let Some((id,material))=legacy {
                    let direct=block_pixels(art,None,id);
                    assert_eq!(direct.source,source);
                    assert_eq!(direct.rgba,found.rgba);
                    assert_eq!(face_tint(material,source),[1.;3]);
                }
            };
            check(&art,Source::Own,Some(211));
            fs::remove_file(home.path().join("textures").join(key)).unwrap();
            check(&art,Source::Own,Some(166));
            fs::remove_file(home.path().join("assets/atomic/textures").join(key)).unwrap();
            check(&art,Source::LocalPack,Some(77));
            check(&empty,Source::Own,None);
        }
        assert_eq!(block_pixels(&empty,None,Key::Stone).source,Source::Own);
        assert_eq!(block_pixels(&empty,None,Key::CoalBlock).source,Source::Own);
        assert_ne!(face_tint(Material::CoalOre,Source::Placeholder),[1.;3]);
        assert!(shared_block_pixels(&empty,"block/../coal_ore.png").is_none());
        assert!(shared_block_pixels(&empty,"block/ancient_debris.png").is_none());
    }

    #[test]
    fn expansion_has_unique_original_placeholder_and_respects_existing_precedence() {
        let registry = crate::shared_cubes::CubeRegistry::embedded();
        let mut swatches = std::collections::BTreeSet::new();
        for row in registry.entries() {
            let key = row.texture(crate::shared_cubes::Face::PositiveY);
            let pixels = expansion_placeholder(key);
            if row.creative_version() >= 7 {
                let pixels = pixels.unwrap();
                assert_eq!(pixels.dimensions(), (16, 16));
                assert!(
                    swatches.insert(pixels.into_raw()),
                    "duplicate placeholder: {key}"
                );
            } else {
                assert!(pixels.is_none())
            }
        }
        assert_eq!(swatches.len(), 66);
        let key = "block/birch_planks.png";
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join("textures/block")).unwrap();
        fs::write(home.path().join("textures").join(key), rgba_png(167)).unwrap();
        let mut zip = ZipWriter::new(
            fs::File::create(home.path().join(crate::resource_packs::ARCHIVE_NAME)).unwrap(),
        );
        zip.start_file("pack.mcmeta", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(br#"{"pack":{}}"#).unwrap();
        zip.start_file(
            format!("assets/minecraft/textures/{key}"),
            SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(&rgba_png(64)).unwrap();
        zip.finish().unwrap();
        let art = ArtInput {
            root: Some(home.path().to_path_buf()),
            pack: Arc::new(LocalPack::scan(home.path())),
        };
        assert_eq!(art.pack.loaded(), 0);
        assert_eq!(art.pack.supplemental_loaded(), 0);
        assert_eq!(shared_block_pixels(&art, key).unwrap().source, Source::Own);
        fs::remove_file(home.path().join("textures").join(key)).unwrap();
        assert_eq!(
            shared_block_pixels(&art, key).unwrap().source,
            Source::LocalPack
        );
        assert!(expansion_placeholder("block/oak_planks.png").is_none());
    }

    #[test]
    fn declared_atomic_masonry_art_is_used_without_assuming_a_vanilla_face_map() {
        let home = tempfile::tempdir().unwrap();
        let textures = home.path().join("textures");
        let owned = home.path().join("assets/atomic/textures/block");
        fs::create_dir_all(&owned).unwrap();
        fs::create_dir_all(textures.join("block")).unwrap();
        let art = ArtInput {
            root: Some(home.path().to_owned()),
            pack: Arc::new(LocalPack::default()),
        };
        let registry = crate::shared_cubes::CubeRegistry::embedded();
        let mut count = 0;
        for row in registry.entries().filter(|r| r.creative_version() == 8) {
            let key = row.texture(crate::shared_cubes::Face::PositiveY);
            let leaf = key.strip_prefix("block/").unwrap();
            // Legacy names do not prove a face mapping for the original game.
            fs::write(textures.join(key), rgba_png(21)).unwrap();
            assert!(shared_block_pixels(&art, key).is_none());
            let value = 110 + count;
            let input = rgba_png(value);
            fs::write(owned.join(leaf), &input).unwrap();
            let pixels =
                shared_block_pixels(&art, key).expect("explicitly supplied Atomic cube art");
            assert_eq!(pixels.source, Source::Own);
            assert_eq!(pixels.rgba.dimensions(), (16, 16));
            assert!(pixels.rgba.pixels().all(|p| p.0 == [value, 37, 91, 255]));
            assert_eq!(fs::read(owned.join(leaf)).unwrap(), input);
            fs::write(owned.join(leaf), b"broken").unwrap();
            assert!(shared_block_pixels(&art, key).is_none());
            assert!(expansion_placeholder(key).is_some());
            count += 1;
        }
        assert_eq!(count, 34);
        assert!(shared_block_pixels(&art, "block/unknown_cube.png").is_none());
    }

    #[test]
    fn masonry_does_not_decode_or_apply_unverified_named_art() {
        let home = tempfile::tempdir().unwrap();
        let key = "block/andesite.png";
        fs::create_dir_all(home.path().join("textures/block")).unwrap();
        fs::write(home.path().join("textures").join(key), rgba_png(167)).unwrap();
        let mut zip = ZipWriter::new(
            fs::File::create(home.path().join(crate::resource_packs::ARCHIVE_NAME)).unwrap(),
        );
        zip.start_file("pack.mcmeta", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(br#"{"pack":{}}"#).unwrap();
        zip.start_file(
            format!("assets/minecraft/textures/{key}"),
            SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(&rgba_png(64)).unwrap();
        zip.finish().unwrap();
        let art = ArtInput {
            root: Some(home.path().to_path_buf()),
            pack: Arc::new(LocalPack::scan(home.path())),
        };
        assert!(art.pack.shared_image(key).is_none());
        assert!(shared_block_pixels(&art, key).is_none());
        assert!(expansion_placeholder(key).is_some());
        assert_eq!(art.pack.loaded(), 0);
        assert_eq!(art.pack.supplemental_loaded(), 0);
    }

    #[test]
    fn exact_named_cube_art_prefers_own_then_pack_without_changing_core_coverage() {
        let home = tempfile::tempdir().unwrap();
        let key = "block/white_concrete.png";
        let unknown = "block/not_in_atomic_catalog.png";
        fs::create_dir_all(home.path().join("textures/block")).unwrap();
        for path in [key, unknown] {
            fs::write(home.path().join("textures").join(path), rgba_png(211)).unwrap();
        }
        let mut zip = ZipWriter::new(
            fs::File::create(home.path().join(crate::resource_packs::ARCHIVE_NAME)).unwrap(),
        );
        zip.start_file("pack.mcmeta", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(br#"{"pack":{}}"#).unwrap();
        for path in [key, unknown] {
            zip.start_file(
                format!("assets/minecraft/textures/{path}"),
                SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(&rgba_png(77)).unwrap();
        }
        zip.finish().unwrap();
        let art = ArtInput {
            root: Some(home.path().to_path_buf()),
            pack: Arc::new(LocalPack::scan(home.path())),
        };
        assert_eq!(art.pack.status, crate::resource_packs::PackStatus::Partial);
        assert_eq!(art.pack.loaded(), 0);
        assert_eq!(art.pack.supplemental_loaded(), 0);
        let own = shared_block_pixels(&art, key).unwrap();
        assert_eq!(own.source, Source::Own);
        assert_eq!(*own.rgba.get_pixel(0, 0), Rgba([211, 37, 91, 255]));
        fs::remove_file(home.path().join("textures").join(key)).unwrap();
        let local = shared_block_pixels(&art, key).unwrap();
        assert_eq!(local.source, Source::LocalPack);
        assert_eq!(*local.rgba.get_pixel(0, 0), Rgba([77, 37, 91, 255]));
        assert!(shared_block_pixels(&art, unknown).is_none());
        assert!(shared_block_pixels(&art, "block/../white_concrete.png").is_none());
        assert!(shared_block_pixels(&art, "block/black_terracotta.png").is_none());
    }
}

#[cfg(test)]
mod coverage_atelier {
    use super::*;
    use std::{collections::{BTreeMap,BTreeSet},fmt::Write};
    use sha2::{Digest,Sha256};
    #[test]
    fn stock_visual_routes_audit_all_active_cubes_and_all_reference_items() {
        let art=ArtInput::default();
        let mut blocks=String::from("scope\tname\tface\tsurface\tsource\tpixels_sha256\n");
        let mut items=String::from("registry_id\tdefault_game_representation\n");
        let mut originals=BTreeSet::new();let mut shared_ordinary=0;
        for e in crate::shared_cubes::CubeRegistry::embedded().entries() {
            let path=e.texture(crate::shared_cubes::Face::PositiveY);
            let pix=shared_resolved(&art,path).expect("every admitted creative cube must resolve");
            assert!(pix.source==Source::Own || pix.source==Source::LicensedDonor, "{path}");
            let digest=format!("{:x}",Sha256::digest(pix.rgba.as_raw()));
            assert!(originals.insert(digest.clone()), "unintentional identical Creative texture {path}");
            let ordinary=crate::ordinary_shared264::cube(e.java_key()).is_some();
            shared_ordinary+=usize::from(ordinary);
            writeln!(blocks,"{}\t{}\tall_6\t{path}\t{:?}\t{digest}",if ordinary{"creative+survival"}else{"creative"},e.java_key(),pix.source).unwrap();
        }
        assert_eq!((originals.len(),shared_ordinary),(99,66));
        let axes=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
        let mut stations=BTreeSet::new();
        for m in Material::CATALOG {for n in axes {
            let k=face_key(m,n,Axis::Y);let px=block_pixels(&art,None,k);
            assert_ne!(px.source,Source::Placeholder,"{m:?} {n:?}");
            let d=format!("{:x}",Sha256::digest(px.rgba.as_raw()));
            if n==[0,0,-1] && matches!(m,Material::Furnace|Material::Smoker|Material::BlastFurnace|Material::Cobblestone) {assert!(stations.insert(d.clone()));}
            writeln!(blocks,"legacy\t{}\t{n:?}\t{}\t{:?}\t{d}",m.catalog_id(),k.relative_path(),px.source).unwrap();
        }}
        for k in crate::ore_visual264::texture_keys() {
            let px=shared_resolved(&art,k).expect("all independently admitted ore art");
            assert_eq!(px.source,Source::Own);
            writeln!(blocks,"ore-surface\t{k}\tall_6\t{k}\t{:?}\t{:x}",px.source,Sha256::digest(px.rgba.as_raw())).unwrap();
        }
        let mut classifications:BTreeMap<&str,usize>=BTreeMap::new();
        for id in crate::registry264::registry().item_keys(){
            let name=id.trim_start_matches("minecraft:");
            let kind=if id=="minecraft:air" {"not-an-item-stack"}
            else if crate::ordinary_shared264::cube(id).is_some() {"ordinary-cube-surface"}
            else if let Some(ItemVisual::Sprite(k))=item_visual(id) {
                let px = icon_pixels(&art, k).expect("stock icon");
                assert_eq!((px.source, px.rgba.dimensions()), (Source::Own, (64,64)));
                if k.nature_block_path().is_some() {"original-nature-cutout"} else {"original-resource-sprite"}
            } else if item_visual(id).is_some() {"ore-cube-surface"}
            else if matches!(name,"bowl"|"mushroom_stew") && crate::atelier264::ICONS.lines().any(|k|k==format!("item/{name}.png")) {"original-food-sprite"}
            else if crate::atelier264::ICONS.lines().any(|k|k==format!("item/{name}.png")) {"original-equipment-sprite"}
            else if id=="minecraft:cobblestone_slab" {"legacy-slab"}
            else if catalog().item_from_java(id).is_some_and(|i|catalog().item(i).place.is_some()) {"legacy-3d-block"}
            else {"no-dedicated-stock-icon"};
            *classifications.entry(kind).or_default()+=1;
            writeln!(items,"{id}\t{kind}").unwrap();
        }
        assert_eq!(classifications.values().sum::<usize>(),1686);
        assert_eq!(classifications.get("original-equipment-sprite"),Some(&53));
        assert_eq!(classifications.get("original-food-sprite"),Some(&2));
        assert_eq!(classifications.get("original-resource-sprite"),Some(&16));
        assert_eq!(classifications.get("original-nature-cutout"),Some(&7));
        assert_eq!(classifications.get("ore-cube-surface"),Some(&14));
        assert_eq!(stations.len(),4);
        eprintln!("Default-art coverage (catalog IDs, NOT all obtainable items): {classifications:?}");
        if let Some(out)=std::env::var_os("ATOMIC_ART_AUDIT_DIR"){
            let dir=std::path::Path::new(&out);
            std::fs::write(dir.join("block-surfaces.tsv"),blocks).unwrap();
            std::fs::write(dir.join("item-coverage.tsv"),items).unwrap();
        }
    }
}

#[test]
fn optional_seeded_surface_uses_supplied_png_without_redrawing_or_stone_substitution() {
    let dir=tempfile::tempdir().unwrap();let art=ArtInput{root:Some(dir.path().to_owned()),..Default::default()};
    let folder=dir.path().join("textures/block");std::fs::create_dir_all(&folder).unwrap();
    for &(id,path) in crate::exploration264::OPTIONAL_SURFACES {
        assert_eq!(crate::exploration264::surface_key(id),Some(path));
        assert!(shared_block_pixels(&art,path).is_none());
        let expected=image::RgbaImage::from_fn(16,16,|x,y|image::Rgba([id as u8,x as u8,y as u8,255]));
        expected.save(dir.path().join("textures").join(path)).unwrap();
        let got=shared_block_pixels(&art,path).unwrap();assert_eq!(got.source,Source::Own);assert_eq!(got.rgba,expected);
    }
    assert!(crate::resource_packs::read_exact_shared(dir.path(),"block/not_allowlisted.png").is_none());
}
