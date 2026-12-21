//! Runtime visual keys are intentionally independent of world/material and
//! inventory IDs. Source selection changes pixels, never mechanics/save data.
use crate::{
    Axis, Cell, Material, Tile, app,
    catalog::Item,
    resource_packs::{Key, LocalPack, read_exact_owned, read_exact_shared, shared_texture_keys},
};
use image::RgbaImage;
use macroquad::prelude::*;
use std::{collections::HashMap, path::PathBuf, sync::Arc};

const SURFACES: [Key; 16] = [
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
        Material::Cobblestone | Material::Furnace => Cobblestone,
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
pub fn block_pixels(art: &ArtInput, legacy: Option<&RgbaImage>, key: Key) -> Pixels {
    if let Some(exact) = own(art, key) {
        return exact;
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
    if !ICONS.contains(&key) {
        return None;
    }
    own(art, key).or_else(|| external(art, key))
}
fn shared_block_pixels(art: &ArtInput, key: &str) -> Option<Pixels> {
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
    Some(Pixels {
        rgba: art.pack.shared_image(key)?.clone(),
        source: Source::LocalPack,
    })
}

pub fn face_tint(material: Material, source: Source) -> [f32; 3] {
    if source == Source::Placeholder {
        material.tint()
    } else {
        [1.; 3]
    }
}

pub(crate) struct GpuArt {
    blocks: Vec<(Texture2D, Source)>,
    icons: HashMap<Key, Texture2D>,
    shared: HashMap<&'static str, usize>,
}
impl GpuArt {
    pub fn new(art: &ArtInput, legacy: Option<&RgbaImage>) -> Self {
        let upload = |key: Key, pixels: Pixels| {
            let (w, h) = pixels.rgba.dimensions();
            if pixels.source != Source::Own || previously_embedded(key).is_none() {
                eprintln!(
                    "Atomic game texture: {} / {w}x{h} / {:?}",
                    key.relative_path(),
                    pixels.source
                );
            }
            // One GL texture per visual key, so both a 16px Atomic face and
            // a 32px pack face keep their bytes, nearest filter and edge clamp.
            (app::upload(&pixels.rgba), pixels.source)
        };
        let blocks = SURFACES
            .into_iter()
            .map(|key| upload(key, block_pixels(art, legacy, key)))
            .collect();
        let icons = ICONS
            .into_iter()
            .filter_map(|k| icon_pixels(art, k).map(|p| (k, upload(k, p).0)))
            .collect();
        Self {
            blocks,
            icons,
            shared: HashMap::new(),
        }
    }

    /// Creative opt-in: keep all old terrain indices and append named cube
    /// textures. All missing named textures share one neutral fallback slot.
    pub fn new_with_shared(art: &ArtInput, legacy: Option<&RgbaImage>) -> Self {
        let mut gpu = Self::new(art, legacy);
        let fallback =
            image::load_from_memory_with_format(Tile::Stone.png(), image::ImageFormat::Png)
                .expect("verified embedded Atomic texture")
                .into_rgba8();
        let fallback_index = gpu.blocks.len();
        gpu.blocks
            .push((app::upload(&fallback), Source::Placeholder));
        for &key in shared_texture_keys() {
            let index = if let Some(pixels) = shared_block_pixels(art, key) {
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

    /// The returned index matches `surfaces()` for this art instance.
    pub fn shared_face(&self, key: &str) -> Option<(usize, &Texture2D, Source)> {
        let index = *self.shared.get(key)?;
        let (texture, source) = self.blocks.get(index)?;
        Some((index, texture, *source))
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
    pub fn item(&self, item: Item) -> Option<&Texture2D> {
        self.icons.get(&match item {
            Item::Stick => Key::Stick,
            Item::Coal => Key::Coal,
            Item::RawIron => Key::RawIron,
            Item::WoodenPickaxe => Key::WoodenPickaxe,
            Item::StonePickaxe => Key::StonePickaxe,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod shared_tests {
    use super::*;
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
