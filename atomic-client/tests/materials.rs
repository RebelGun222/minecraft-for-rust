use atomic_client::{Material, Tile, World};

#[test]
fn existing_atlas_pixels_are_reused_without_recoloring() {
    for (tile, index, base) in [
        (Tile::GrassTop, 0, [125, 184, 68]),
        (Tile::GrassSide, 11, [144, 110, 66]),
        (Tile::Dirt, 1, [143, 94, 58]),
        (Tile::Stone, 2, [139, 138, 135]),
        (Tile::Bark, 3, [111, 79, 44]),
        (Tile::WoodEnd, 10, [166, 128, 81]),
    ] {
        let png = image::load_from_memory_with_format(tile.png(), image::ImageFormat::Png)
            .unwrap()
            .to_rgba8();
        assert_eq!(png.dimensions(), (16, 16));
        for (x, y, pixel) in png.enumerate_pixels() {
            let f = (x * 71 + y * 53 + x * y * 13 + index * 11) % 29;
            let expected = if index == 11 && y < 3 {
                [125, 184, 68].map(|c| (c + f / 2) as u8)
            } else {
                base.map(|c| (c + f).saturating_sub(14).min(255) as u8)
            };
            assert_eq!(pixel.0, [expected[0], expected[1], expected[2], 255]);
        }
    }
}

#[test]
fn block_material_selects_correct_face_tiles() {
    assert_eq!(Material::Grass.tile(1), Tile::GrassTop);
    assert_eq!(Material::Grass.tile(0), Tile::GrassSide);
    assert_eq!(Material::Grass.tile(-1), Tile::Dirt);
    assert_eq!(Material::Dirt.tile(1), Tile::Dirt);
    assert_eq!(Material::Stone.tile(1), Tile::Stone);
    assert_eq!(Material::Wood.tile(1), Tile::WoodEnd);
    assert_eq!(Material::Wood.tile(-1), Tile::WoodEnd);
    assert_eq!(Material::Wood.tile(0), Tile::Bark);
}

#[test]
fn loads_existing_0_8_save_and_preserves_materials_on_edit_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("default.json");
    std::fs::write(&path, r#"{"version":1,"blocks":[[0,0,0],[1,0,0]]}"#).unwrap();
    let mut world = World::open(&path).unwrap();
    assert_eq!(world.material([0, 0, 0]), Some(Material::Grass));
    assert!(world.place([0, 1, 0], Material::Wood));
    assert!(world.place([1, 1, 0], Material::Stone));
    assert!(!world.place([0, 1, 0], Material::Dirt));
    assert!(world.set([1, 0, 0], false));
    assert!(world.place([1, 0, 0], Material::Dirt));
    world.save(&path).unwrap();
    let mut world = World::open(&path).unwrap();
    assert_eq!(world.material([0, 0, 0]), Some(Material::Grass));
    assert_eq!(world.material([0, 1, 0]), Some(Material::Wood));
    assert_eq!(world.material([1, 1, 0]), Some(Material::Stone));
    assert_eq!(world.material([1, 0, 0]), Some(Material::Dirt));
    world.set([0, 1, 0], false);
    world.set([0, 1, 0], true);
    assert_eq!(world.material([0, 1, 0]), Some(Material::Grass));
}

#[test]
fn rejects_stale_or_duplicate_materials_in_a_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("default.json");
    for json in [
        r#"{"version":2,"blocks":[[0,0,0]],"materials":[[[1,0,0],"wood"]]}"#,
        r#"{"version":2,"blocks":[[0,0,0]],"materials":[[[0,0,0],"wood"],[[0,0,0],"stone"]]}"#,
    ] {
        std::fs::write(&path, json).unwrap();
        assert!(World::open(&path).is_err());
    }
}
