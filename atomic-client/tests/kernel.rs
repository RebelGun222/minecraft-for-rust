use atomic_client::{Material, World, hit};

#[test]
fn negative_cells_and_section_boundaries_survive_twice() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("crossings.json");
    let mut world = World::starter();
    let mut cells = Vec::new();
    for x in [-16, -1, 0, 15] {
        for y in [-8, -1, 1, 15, 16, 31] {
            for z in [-16, -1, 0, 15] {
                let cell = [x, y, z];
                let kind = if (x + y + z) & 1 == 0 {
                    Material::Wood
                } else {
                    Material::Stone
                };
                assert!(world.place(cell, kind));
                assert!(!world.place(cell, Material::Grass));
                cells.push((cell, kind));
            }
        }
    }
    assert_eq!(world.cells().count(), 1024 + cells.len());
    for _ in 0..2 {
        world.save(&path).unwrap();
        world = World::open(&path).unwrap();
        for &(cell, kind) in &cells {
            assert_eq!(world.material(cell), Some(kind));
        }
    }
    for (cell, _) in cells {
        assert!(world.set(cell, false));
        assert!(!world.set(cell, false));
    }
    assert_eq!(world.cells().count(), 1024);
    assert_eq!(
        hit(&world, [-0.5, 2.5, -0.5], [0., -1., 0.], 5.).unwrap().0,
        [-1, 0, -1]
    );
}

#[test]
fn duplicate_occupancy_is_never_silently_truncated_or_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("overlap.json");
    for version in 1..=4 {
        let bytes = format!(r#"{{"version":{version},"blocks":[[-1,0,0],[-1,0,0]]}}"#);
        std::fs::write(&path, &bytes).unwrap();
        assert!(World::open(&path).is_err());
        assert!(World::starter().save(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bytes);
    }
}
