use atomic_client::resource_packs::{ARCHIVE_NAME, Key, LocalPack, PackStatus};
use image::{ImageFormat, Rgba, RgbaImage};
use std::io::{Cursor, Write};
use std::path::Path;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const META: &str = "pack.mcmeta";
const PACK: &[u8] =
    br#"{"pack":{"description":"Atomic synthetic rendering fixture","pack_format":1}}"#;
const COAL: &str = "assets/minecraft/textures/block/coal_ore.png";
const IRON: &str = "assets/minecraft/textures/block/iron_ore.png";
const STONE: &str = "assets/minecraft/textures/block/stone.png";
const STICK: &str = "assets/minecraft/textures/item/stick.png";

fn pixels(w: u32, h: u32, seed: u8) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| Rgba([seed, x as u8, y as u8, 93]))
}
fn png(w: u32, h: u32, seed: u8) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    pixels(w, h, seed)
        .write_to(&mut out, ImageFormat::Png)
        .unwrap();
    out.into_inner()
}
fn archive(path: &Path, entries: &[(&str, &[u8])]) {
    let mut writer = ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, data) in entries {
        writer
            .start_file(
                *name,
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
            )
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap();
}
#[test]
fn unknown_zip_and_absence_do_not_activate_or_create_output() {
    let dir = tempfile::tempdir().unwrap();
    archive(
        &dir.path().join("some-other.zip"),
        &[(META, PACK), (COAL, &png(32, 32, 220))],
    );
    assert_eq!(LocalPack::scan(dir.path()).status, PackStatus::Missing);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
#[test]
fn canonical_pack_preferred_and_copies_have_predictable_order() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("Faithful 32x - 26.3 (2).zip");
    let last = dir.path().join("Faithful 32x - 26.3 (10).zip");
    let primary = dir.path().join(ARCHIVE_NAME);
    archive(&last, &[(META, PACK), (COAL, &png(32, 32, 7))]);
    archive(&first, &[(META, PACK), (COAL, &png(32, 32, 17))]);
    assert_eq!(
        LocalPack::scan(dir.path())
            .image(Key::CoalOre)
            .unwrap()
            .get_pixel(7, 11)
            .0,
        [17, 7, 11, 93]
    );
    archive(&primary, &[(META, PACK), (COAL, &png(32, 32, 44))]);
    let pack = LocalPack::scan(dir.path());
    assert_eq!(pack.name.as_deref(), Some(ARCHIVE_NAME));
    assert_eq!(
        pack.image(Key::CoalOre).unwrap().get_pixel(7, 11).0,
        [44, 7, 11, 93]
    );
    std::fs::write(&primary, b"not a zip").unwrap();
    let invalid = LocalPack::scan(dir.path());
    assert_eq!(invalid.status, PackStatus::Invalid);
    assert_eq!(invalid.loaded(), 0);
    std::fs::remove_file(primary).unwrap();
    assert_eq!(
        LocalPack::scan(dir.path()).name.as_deref(),
        Some("Faithful 32x - 26.3 (2).zip")
    );
}
#[test]
fn decoded_32_assets_keep_every_rgba_pixel_and_ignore_unrelated_or_owned_keys() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(ARCHIVE_NAME);
    let coal = png(32, 32, 231);
    let stick = png(32, 32, 189);
    archive(
        &path,
        &[
            (META, PACK),
            (COAL, &coal),
            (STICK, &stick),
            (STONE, &png(32, 32, 222)),
            ("assets/other/textures/block/iron_ore.png", &coal),
            ("assets/minecraft/textures/gui/logo.png", &coal),
            ("notes/example.txt", b"ignored"),
        ],
    );
    let bytes = std::fs::read(&path).unwrap();
    let opened = LocalPack::scan(dir.path());
    assert_eq!(opened.status, PackStatus::Partial);
    assert_eq!(opened.loaded(), 2);
    assert_eq!(opened.image(Key::CoalOre), Some(&pixels(32, 32, 231)));
    assert_eq!(opened.image(Key::Stick), Some(&pixels(32, 32, 189)));
    assert!(opened.image(Key::Stone).is_none());
    assert!(opened.image(Key::IronOre).is_none());
    assert_eq!(std::fs::read(path).unwrap(), bytes);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
#[test]
fn malformed_png_dimensions_and_missing_meta_fall_back_without_losing_other_entries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(ARCHIVE_NAME);
    let good = png(32, 32, 7);
    archive(
        &path,
        &[
            (META, PACK),
            (COAL, &png(32, 64, 5)),
            (STICK, &good),
            (IRON, b"not a PNG"),
        ],
    );
    let read = LocalPack::scan(dir.path());
    assert_eq!(read.status, PackStatus::Partial);
    assert_eq!(read.loaded(), 1);
    assert_eq!(read.rejected, 2);
    assert!(read.image(Key::CoalOre).is_none());
    assert!(read.image(Key::IronOre).is_none());
    archive(&path, &[(COAL, &good)]);
    assert_eq!(LocalPack::scan(dir.path()).status, PackStatus::Invalid);
    archive(&path, &[(META, b"not JSON"), (COAL, &good)]);
    assert_eq!(LocalPack::scan(dir.path()).status, PackStatus::Invalid);
}
#[test]
fn duplicate_names_are_not_last_writer_wins() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(ARCHIVE_NAME);
    let good = png(32, 32, 7);
    archive(
        &path,
        &[
            (META, PACK),
            (COAL, &good),
            ("assets/minecraft/textures/block/coax_ore.png", &good),
        ],
    );
    // Create a malformed *local synthetic fixture*: same-length entries in both
    // headers become duplicates. There is deliberately no filesystem extraction.
    let mut bytes = std::fs::read(&path).unwrap();
    let from = b"coax_ore.png";
    let at: Vec<_> = bytes
        .windows(from.len())
        .enumerate()
        .filter(|(_, x)| *x == from)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(at.len(), 2);
    for i in at {
        bytes[i..i + from.len()].copy_from_slice(b"coal_ore.png");
    }
    std::fs::write(&path, bytes).unwrap();
    assert_eq!(LocalPack::scan(dir.path()).status, PackStatus::Invalid);
}

#[test]
fn explicit_selected_pack_acceptance_if_supplied_locally() {
    // No source texture bytes are checked in, printed, or sent to CI.
    let Some(dir) = std::env::var_os("ATOMIC_SELECTED_PACK_DIR") else {
        return;
    };
    let pack = LocalPack::scan(Path::new(&dir));
    assert_eq!(pack.name.as_deref(), Some(ARCHIVE_NAME));
    assert_eq!(pack.status, PackStatus::Active);
    assert_eq!(pack.loaded(), Key::SUPPORTED_FROM_PACK.len());
    assert_eq!(pack.rejected, 0);
    for key in Key::SUPPORTED_FROM_PACK {
        assert_eq!(pack.image(key).unwrap().dimensions(), (32, 32));
    }
}

#[test]
fn existing_own_exact_pixels_win_and_placeholder_alias_cannot_hide_ore() {
    use atomic_client::{
        Material, Tile,
        render_assets::{ArtInput, Source, block_pixels, face_tint, icon_pixels},
    };
    let dir = tempfile::tempdir().unwrap();
    let pack_path = dir.path().join(ARCHIVE_NAME);
    archive(
        &pack_path,
        &[
            (META, PACK),
            (COAL, &png(32, 32, 231)),
            (STONE, &png(32, 32, 199)),
            (STICK, &png(32, 32, 117)),
        ],
    );
    let input = ArtInput {
        root: Some(dir.path().into()),
        pack: LocalPack::scan(dir.path()).into(),
    };
    let exact = block_pixels(&input, None, Key::Stone);
    assert_eq!(exact.source, Source::Own);
    // Stock Atomic art remains authoritative over an optional pack alias. Both
    // legacy and new authored material are pinned; user-provided exact pixels still win.
    assert_eq!(exact.rgba.dimensions(), (32,32));
    assert_eq!(format!("{:x}", Sha256::digest(exact.rgba.as_raw())), "485e941096c894752e667f353f07d244760b2df62f88fc0b4282f0976b753e5c");
    let old_source=image::load_from_memory(Tile::Stone.png()).unwrap().into_rgba8();
    assert_eq!(old_source.dimensions(),(16,16));
    let local = block_pixels(&input, None, Key::CoalOre);
    assert_eq!(local.source, Source::LocalPack);
    assert_eq!(local.rgba, pixels(32, 32, 231));
    assert_eq!(face_tint(Material::CoalOre, local.source), [1.0; 3]);
    let fallback = block_pixels(&input, None, Key::IronOre);
    // Blank stone is no longer a valid fallback for an unpainted iron vein.
    // The pinned MIT reference hash is from the unmodified donor painter.
    use sha2::{Digest, Sha256};
    assert_eq!(fallback.source, Source::LicensedDonor);
    assert_eq!(fallback.rgba.dimensions(), (16, 16));
    assert_ne!(fallback.rgba, exact.rgba);
    assert_eq!(format!("{:x}", Sha256::digest(fallback.rgba.as_raw())), "5a92fb970497b97ea11ac42f057c84ae93ff42296e1e3152313afb7541ba52f4");
    assert_eq!(face_tint(Material::IronOre, fallback.source), [1.0; 3]);
    assert_eq!(
        icon_pixels(&input, Key::Stick).unwrap().rgba,
        pixels(32, 32, 117)
    );
    let raw = icon_pixels(&input, Key::RawIron).unwrap();
    assert_eq!(raw.source, Source::LicensedDonor);
    assert_eq!(raw.rgba.dimensions(), (16, 16));
    assert_eq!(format!("{:x}", Sha256::digest(raw.rgba.as_raw())), "c23d94c33d270d2f1332f6b8fe60b679ec47e655692e8b121608e8dd1fe71b98");
    let own = dir
        .path()
        .join("textures")
        .join(Key::CoalOre.relative_path());
    std::fs::create_dir_all(own.parent().unwrap()).unwrap();
    std::fs::write(&own, png(32, 32, 83)).unwrap();
    let resolved = block_pixels(&input, None, Key::CoalOre);
    assert_eq!(resolved.source, Source::Own);
    assert_eq!(resolved.rgba, pixels(32, 32, 83));
    std::fs::write(&own, b"not a PNG").unwrap();
    let resolved = block_pixels(&input, None, Key::CoalOre);
    assert_eq!(resolved.source, Source::LocalPack);
    assert_eq!(resolved.rgba, pixels(32, 32, 231));
    let legacy = pixels(16, 16, 5);
    assert_eq!(
        block_pixels(&input, Some(&legacy), Key::GrassTop).rgba,
        legacy
    );
}

#[test]
fn visual_face_keys_cover_both_log_ends_and_distinct_workbench_faces() {
    use atomic_client::{Axis, Material, render_assets::face_key};
    for (axis, component) in [(Axis::X, 0), (Axis::Y, 1), (Axis::Z, 2)] {
        for j in 0..3 {
            for sign in [-1, 1] {
                let mut normal = [0; 3];
                normal[j] = sign;
                assert_eq!(
                    face_key(Material::Wood, normal, axis),
                    if j == component {
                        Key::OakLogTop
                    } else {
                        Key::OakLog
                    }
                );
            }
        }
    }
    assert_eq!(
        face_key(Material::CraftingTable, [0, 1, 0], Axis::Y),
        Key::WorkbenchTop
    );
    assert_eq!(
        face_key(Material::CraftingTable, [0, -1, 0], Axis::Y),
        Key::OakPlanks
    );
    assert_eq!(
        face_key(Material::CraftingTable, [0, 0, 1], Axis::Y),
        Key::WorkbenchFront
    );
    assert_eq!(
        face_key(Material::CraftingTable, [1, 0, 0], Axis::Y),
        Key::WorkbenchSide
    );
    assert_eq!(
        face_key(Material::CoalOre, [0, 1, 0], Axis::Y),
        Key::CoalOre
    );
    assert_eq!(
        face_key(Material::IronOre, [0, 1, 0], Axis::Y),
        Key::IronOre
    );
    assert_eq!(
        face_key(Material::Cobblestone, [0, 1, 0], Axis::Y),
        Key::Cobblestone
    );
}

#[test]
fn archive_budget_and_directory_kind_are_checked_before_parsing() {
    use atomic_client::resource_packs::Problem;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(ARCHIVE_NAME);
    let sample = std::fs::File::create(&path).unwrap();
    sample.set_len(64 * 1024 * 1024 + 1).unwrap();
    let read = LocalPack::scan(dir.path());
    assert_eq!(read.status, PackStatus::Invalid);
    assert_eq!(read.problem, Some(Problem::Archive));
    assert_eq!(read.loaded(), 0);
    let not_directory = LocalPack::scan(&path);
    assert_eq!(not_directory.status, PackStatus::Invalid);
    assert_eq!(not_directory.problem, Some(Problem::Directory));
}

#[cfg(unix)]
#[test]
fn resourcepack_folder_and_zip_symlinks_are_not_followed() {
    use atomic_client::resource_packs::Problem;
    use std::os::unix::fs::symlink;
    let fixtures = tempfile::tempdir().unwrap();
    let outside = fixtures.path().join("another-folder");
    std::fs::create_dir(&outside).unwrap();
    let pack = outside.join(ARCHIVE_NAME);
    archive(&pack, &[(META, PACK), (COAL, &png(32, 32, 55))]);
    let alias_dir = fixtures.path().join("alias");
    symlink(&outside, &alias_dir).unwrap();
    assert_eq!(
        LocalPack::scan(&alias_dir).problem,
        Some(Problem::Directory)
    );
    symlink(&pack, fixtures.path().join(ARCHIVE_NAME)).unwrap();
    assert_eq!(
        LocalPack::scan(fixtures.path()).problem,
        Some(Problem::Archive)
    );
}

#[test]
fn supplemental_mineral_pngs_keep_base_coverage_and_exact_32px_priority() {
    use atomic_client::{
        Axis, Material,
        render_assets::{ArtInput, Source, block_pixels, face_key, face_tint},
    };
    let t = tempfile::tempdir().unwrap();
    let archive_path = t.path().join(ARCHIVE_NAME);
    let all_base: Vec<_> = Key::SUPPORTED_FROM_PACK
        .into_iter()
        .map(|k| {
            (
                format!("assets/minecraft/textures/{}", k.relative_path()),
                png(32, 32, 55),
            )
        })
        .collect();
    let mut entries: Vec<(&str, &[u8])> = all_base
        .iter()
        .map(|(name, data)| (name.as_str(), data.as_slice()))
        .collect();
    entries.push((META, PACK));
    let coal = png(32, 32, 231);
    let invalid = png(16, 32, 123);
    let coal_path = "assets/minecraft/textures/block/coal_block.png";
    entries.push((coal_path, &coal));
    entries.push((
        "assets/minecraft/textures/block/raw_iron_block.png",
        &invalid,
    ));
    entries.push(("assets/unverified/textures/block/iron_block.png", &coal));
    archive(&archive_path, &entries);
    let original = std::fs::read(&archive_path).unwrap();
    let pack = LocalPack::scan(t.path());
    assert_eq!(pack.status, PackStatus::Active);
    assert_eq!(pack.loaded(), Key::SUPPORTED_FROM_PACK.len());
    assert_eq!(pack.supplemental_loaded(), 1);
    assert_eq!(pack.rejected, 1);
    let art = ArtInput {
        root: Some(t.path().into()),
        pack: pack.into(),
    };
    assert_eq!(
        face_key(Material::CoalBlock, [0, 1, 0], Axis::Y),
        Key::CoalBlock
    );
    let local = block_pixels(&art, None, Key::CoalBlock);
    assert_eq!(local.source, Source::LocalPack);
    assert_eq!(local.rgba, pixels(32, 32, 231));
    assert_eq!(face_tint(Material::CoalBlock, local.source), [1.0; 3]);
    assert_eq!(
        block_pixels(&art, None, Key::IronBlock).source,
        Source::Own
    );
    assert_eq!(
        block_pixels(&art, None, Key::RawIronBlock).source,
        Source::Own
    );
    let path = t.path().join("textures/block/coal_block.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, png(16, 16, 41)).unwrap();
    let exact = block_pixels(&art, None, Key::CoalBlock);
    assert_eq!(exact.source, Source::Own);
    assert_eq!(exact.rgba, pixels(16, 16, 41));
    assert_eq!(std::fs::read(&archive_path).unwrap(), original);
    archive(&archive_path, &[(META, PACK), (coal_path, &coal)]);
    let only = LocalPack::scan(t.path());
    assert_eq!(only.status, PackStatus::Partial);
    assert_eq!((only.loaded(), only.supplemental_loaded()), (0, 1));
}
