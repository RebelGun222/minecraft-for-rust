use atomic_client::{World, hit, read_texture};
use image::{Rgba, RgbaImage};

#[test]
fn edit_then_reopen_preserves_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.json");
    let mut world = World::open(&path).unwrap();
    assert!(world.solid([0, 0, 0]));
    assert!(!world.solid([0, 1, 0]));
    world.set([0, 0, 0], false);
    world.set([0, 1, 0], true);
    world.save(&path).unwrap();
    let mut reopened = World::open(&path).unwrap();
    assert!(!reopened.solid([0, 0, 0]));
    assert!(reopened.solid([0, 1, 0]));
    reopened.set([0, 1, 0], false);
    reopened.save(&path).unwrap();
    assert!(!World::open(&path).unwrap().solid([0, 1, 0]));
}

#[test]
fn invalid_world_is_not_silently_reset() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.json");
    std::fs::write(&path, "broken").unwrap();
    assert!(World::open(&path).is_err());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "broken");
}

#[test]
fn ray_selects_first_block_and_its_entry_side() {
    let world = World::starter();
    let cell = hit(&world, [0.5, 2.5, 0.5], [0., -1., 0.], 5.).unwrap();
    assert_eq!(cell, ([0, 0, 0], Some([0, 1, 0])));
    assert!(hit(&world, [0.5, 2.5, 0.5], [0., 1., 0.], 5.).is_none());
    assert!(hit(&world, [0.5, 2.5, 0.5], [0., -1., 0.], 1.).is_none());
}

#[test]
fn reads_owned_png_from_disk_without_recoloring() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("тест.png");
    RgbaImage::from_pixel(1, 1, Rgba([17, 81, 222, 193]))
        .save(&file)
        .unwrap();
    assert_eq!(
        read_texture(&file).unwrap().get_pixel(0, 0).0,
        [17, 81, 222, 193]
    );
    assert!(read_texture(&dir.path().join("missing.png")).is_err());
    let corrupt = dir.path().join("corrupt.png");
    std::fs::write(&corrupt, b"not an image").unwrap();
    assert!(read_texture(&corrupt).is_err());
    let oversized = dir.path().join("oversized.png");
    RgbaImage::new(1025, 1).save(&oversized).unwrap();
    assert!(read_texture(&oversized).is_err());
}
