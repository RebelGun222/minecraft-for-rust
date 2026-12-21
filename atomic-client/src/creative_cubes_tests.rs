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
    for (i, cube) in registry.entries().enumerate() {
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
