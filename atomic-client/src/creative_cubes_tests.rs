use super::*;
use crate::shared_cubes::{Channel as CubeChannel, CubeRegistry};

#[test]
fn every_admitted_creative_cube_round_trips_as_its_own_stable_id() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("world.json");
    let backup = tmp.path().join("world.pre-shared-v6.json");
    World::starter().save(&path).unwrap();
    let old = std::fs::read(&path).unwrap();
    let mut world = World::open_creative(&path).unwrap();
    world.save_creative(&path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), old);
    assert!(!backup.exists());

    let registry = CubeRegistry::embedded();
    let mut placed = Vec::new();
    for (i, cube) in registry
        .entries()
        .filter(|row| row.creative_version() == 6)
        .enumerate()
    {
        let at = [-10 + i as i32 % 17, 1, 2 + i as i32 / 17];
        let support = [at[0], 0, at[2]];
        assert!(world.place_shared_against(at, support, cube));
        assert!(!world.place_shared_against(at, support, cube));
        assert!(
            matches!(world.block_at(at), Some(BlockAt::Shared(found)) if found.atomic_key() == cube.atomic_key())
        );
        assert!(world.material(at).is_none());
        assert_eq!(
            world.shape(at),
            cube.bounds(CubeChannel::Selection).map(|b| b.at(at))
        );
        assert_eq!(
            world.collision_boxes(at)[0],
            cube.bounds(CubeChannel::Collision).map(|b| b.at(at))
        );
        assert_eq!(world.material(support), Some(Material::Grass));
        placed.push((at, cube.atomic_key()));
    }
    assert_eq!(placed.len(), 33);
    world.save_creative(&path).unwrap();
    assert_eq!(std::fs::read(&backup).unwrap(), old);
    assert!(World::open(&path).is_err());
    let saved = std::fs::read(&path).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&saved).unwrap()["version"],
        6
    );
    world = World::open_creative(&path).unwrap();
    for &(at, id) in &placed {
        assert!(
            matches!(world.block_at(at), Some(BlockAt::Shared(found)) if found.atomic_key() == id)
        );
    }
    world.save_creative(&path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    for (at, _) in placed {
        assert!(world.set(at, false));
        assert!(!world.solid(at));
        assert!(world.block_at(at).is_none());
    }
    world.save_creative(&path).unwrap();
    let raw = std::fs::read(&path).unwrap();
    let removed: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(removed["version"], 6);
    assert!(removed.get("shared_cubes").is_none());
    assert_eq!(World::open_creative(&path).unwrap().cells().count(), 1024);
    assert_eq!(std::fs::read(&backup).unwrap(), old);
    assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 2);
}

#[test]
fn creative_shared_records_require_occupancy_exact_key_and_unique_state_without_overwriting() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("world.json");
    let golden = serde_json::json!({"version":6,"blocks":[[0,0,1],[0,1,1]],"shared_cubes":[[[0,1,1],"atomic:black_concrete"]]});
    let mut wrong = Vec::new();
    for (pointer, value) in [
        ("/version", serde_json::json!(4)),
        (
            "/blocks",
            serde_json::json!([[0, 0, 1], [0, 1, 1], [0, 1, 1]]),
        ),
        ("/shared_cubes/0/0", serde_json::json!([0, 2, 1])),
        (
            "/shared_cubes/0/1",
            serde_json::json!("minecraft:black_concrete"),
        ),
        (
            "/shared_cubes",
            serde_json::json!([
                [[0, 1, 1], "atomic:black_concrete"],
                [[0, 1, 1], "atomic:blue_concrete"]
            ]),
        ),
    ] {
        let mut d = golden.clone();
        *d.pointer_mut(pointer).unwrap() = value;
        wrong.push(d);
    }
    let mut overlaps = golden.clone();
    overlaps["materials"] = serde_json::json!([[[0, 1, 1], "stone"]]);
    wrong.push(overlaps);
    let mut duplicate_solid = golden.clone();
    duplicate_solid["wood_axes"] = serde_json::json!([[[0, 1, 1], "x"]]);
    wrong.push(duplicate_solid);
    for invalid in wrong {
        let bytes = serde_json::to_vec(&invalid).unwrap();
        std::fs::write(&p, &bytes).unwrap();
        assert!(World::open_creative(&p).is_err());
        assert!(World::starter().save_creative(&p).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), bytes);
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
    }
    assert!(World::from_mine_document(serde_json::from_value(golden.clone()).unwrap()).is_err());
    let world = World::from_creative_document(serde_json::from_value(golden).unwrap()).unwrap();
    assert_eq!(
        hit(&world, [0.5, 1.5, -0.5], [0., 0., 1.], 4.).unwrap().0,
        [0, 1, 1]
    );
}

#[test]
fn expansion_placed_removed_and_preserved_with_separate_v7_backup() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("world.json");
    let v6 = tmp.path().join("world.pre-shared-v6.json");
    let v7 = tmp.path().join("world.pre-creative-v7.json");
    let mut world = World::starter();
    world.save(&path).unwrap();
    let original = std::fs::read(&path).unwrap();
    let registry = CubeRegistry::embedded();
    let legacy = registry.by_java("minecraft:black_concrete").unwrap();
    assert!(world.place_shared_against([0, 1, 1], [0, 0, 1], legacy));
    world.save_creative(&path).unwrap();
    let pre_upgrade = std::fs::read(&path).unwrap();
    assert_eq!(std::fs::read(&v6).unwrap(), original);
    assert!(!v7.exists());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&pre_upgrade).unwrap()["version"],
        6
    );
    world = World::open_creative(&path).unwrap();
    world.save_creative(&path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), pre_upgrade);
    let mut placed = Vec::new();
    for (i, cube) in registry
        .entries()
        .filter(|row| row.is_expansion())
        .enumerate()
    {
        let at = [-10 + i as i32 % 16, 1, 3 + i as i32 / 16];
        let support = [at[0], 0, at[2]];
        assert!(world.place_shared_against(at, support, cube));
        assert!(!world.place_shared_against(at, support, cube));
        assert!(
            matches!(world.block_at(at),Some(BlockAt::Shared(row)) if row.atomic_key()==cube.atomic_key())
        );
        assert_eq!(
            world.collision_boxes(at)[0],
            cube.bounds(CubeChannel::Collision).map(|b| b.at(at))
        );
        assert_eq!(
            world.shape(at),
            cube.bounds(CubeChannel::Selection).map(|b| b.at(at))
        );
        placed.push((at, cube.atomic_key()));
    }
    assert_eq!(placed.len(), 32);
    world.save_creative(&path).unwrap();
    assert_eq!(std::fs::read(&v7).unwrap(), pre_upgrade);
    let newer = std::fs::read(&path).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&newer).unwrap()["version"],
        7
    );
    assert!(World::open(&path).is_err());
    let mut malformed: serde_json::Value = serde_json::from_slice(&newer).unwrap();
    malformed["version"] = 6.into();
    assert!(World::from_creative_document(serde_json::from_value(malformed).unwrap()).is_err());
    world = World::open_creative(&path).unwrap();
    for &(at, id) in &placed {
        assert!(
            matches!(world.block_at(at),Some(BlockAt::Shared(found)) if found.atomic_key()==id)
        );
    }
    world.save_creative(&path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), newer);
    for (at, _) in placed {
        assert!(world.set(at, false));
        assert!(world.block_at(at).is_none());
    }
    assert!(
        matches!(world.block_at([0,1,1]),Some(BlockAt::Shared(found)) if found.atomic_key()==legacy.atomic_key())
    );
    world.save_creative(&path).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&std::fs::read(&path).unwrap()).unwrap()["version"],
        7
    );
    assert_eq!(std::fs::read(&v7).unwrap(), pre_upgrade);
    assert_eq!(std::fs::read(&v6).unwrap(), original);
}

#[test]
fn masonry_v8_migrates_v6_and_v7_all_34_place_remove_and_roundtrip() {
    for old_version in [6, 7] {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("world.json");
        let backup = tmp.path().join("world.pre-creative-v8.json");
        let reg = CubeRegistry::embedded();
        let old_cube = if old_version == 6 {
            "minecraft:black_concrete"
        } else {
            "minecraft:acacia_planks"
        };
        let mut world = World::starter();
        assert!(world.place_shared_against([0, 1, 1], [0, 0, 1], reg.by_java(old_cube).unwrap()));
        world.save_creative(&path).unwrap();
        let old = std::fs::read(&path).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&old).unwrap()["version"],
            old_version
        );
        let mut world = World::open_creative(&path).unwrap();
        world.save_creative(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), old);
        assert!(!backup.exists());
        let mut placed = Vec::new();
        for (i, cube) in reg
            .entries()
            .filter(|r| r.creative_version() == 8)
            .enumerate()
        {
            let at = [-10 + i as i32 % 17, 1, 3 + i as i32 / 17];
            let support = [at[0], 0, at[2]];
            assert!(world.place_shared_against(at, support, cube));
            assert!(!world.place_shared_against(at, support, cube));
            assert!(
                matches!(world.block_at(at),Some(BlockAt::Shared(row)) if row.atomic_key()==cube.atomic_key())
            );
            assert_eq!(
                world.collision_boxes(at)[0],
                cube.bounds(CubeChannel::Collision).map(|b| b.at(at))
            );
            assert_eq!(
                world.shape(at),
                cube.bounds(CubeChannel::Selection).map(|b| b.at(at))
            );
            // Real selection ray reaches each placed cube, not its supporting floor.
            assert_eq!(
                hit(
                    &world,
                    [at[0] as f32 + 0.5, 3., at[2] as f32 + 0.5],
                    [0., -1., 0.],
                    3.
                )
                .unwrap()
                .0,
                at
            );
            placed.push((at, cube.atomic_key()));
        }
        assert_eq!(placed.len(), 34);
        world.save_creative(&path).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), old);
        let newer = std::fs::read(&path).unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&newer).unwrap();
        assert_eq!(doc["version"], 8);
        assert_eq!(doc["creative_format"], "atomic-creative-v8");
        assert!(World::open(&path).is_err());
        assert!(World::from_mine_document(serde_json::from_slice(&newer).unwrap()).is_err());
        world = World::open_creative(&path).unwrap();
        for &(at, id) in &placed {
            assert!(
                matches!(world.block_at(at),Some(BlockAt::Shared(found)) if found.atomic_key()==id)
            );
        }
        world.save_creative(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), newer);
        for (at, _) in placed {
            assert!(world.set(at, false));
            assert!(world.block_at(at).is_none());
        }
        assert!(
            matches!(world.block_at([0,1,1]),Some(BlockAt::Shared(found)) if found.java_key()==old_cube)
        );
        world.save_creative(&path).unwrap();
        let sticky = std::fs::read(&path).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&sticky).unwrap()["version"],
            8
        );
        assert_eq!(std::fs::read(&backup).unwrap(), old);
        // Unknown v8 format, downgraded v6/v7 with masonry, and future v9.
        for (version, format) in [
            (6, None),
            (7, None),
            (8, None),
            (8, Some("foreign-world")),
            (9, Some("atomic-creative-v8")),
        ] {
            let mut invalid = doc.clone();
            invalid["version"] = version.into();
            if let Some(fmt) = format {
                invalid["creative_format"] = fmt.into();
            } else {
                invalid.as_object_mut().unwrap().remove("creative_format");
            }
            let raw = serde_json::to_vec(&invalid).unwrap();
            std::fs::write(&path, &raw).unwrap();
            assert!(World::open_creative(&path).is_err());
            assert!(world.save_creative(&path).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), raw);
            assert_eq!(std::fs::read(&backup).unwrap(), old);
        }
    }
}
