use super::*;
use crate::{BlockAt, geometry::Aabb, ordinary_shared264, shared_cubes::CubeRegistry};
const CELL: Cell = [2, 1, 5];
const ANCHOR: Cell = [2, 0, 5];
fn stock(s: &mut Survival, slot: usize, key: &str, count: u8) {
    let item = catalog().item_from_java(key).unwrap();
    s.slots[slot] = Some(Stack {
        item,
        count,
        wear: 0,
    });
}
fn key_item(key: &str) -> Item {
    catalog().item_from_java(key).unwrap()
}

#[test]
fn all_99_admission_rows_and_66_actual_place_mine_pickup_save_roundtrips() {
    let mut admitted = 0;
    for entry in CubeRegistry::embedded().entries() {
        let key = entry.java_key();
        let mut w = World::starter();
        let mut s = Survival::new();
        stock(&mut s, 0, key, 1);
        assert!(w.solid(ANCHOR));
        if entry.creative_version() < 7 {
            assert!(ordinary_shared264::cube(key).is_none());
            assert!(!s.place_against(&mut w, CELL, ANCHOR, 0), "{key}");
            assert_eq!(s.slots[0].unwrap().count, 1);
            assert!(!w.solid(CELL));
            continue;
        }
        admitted += 1;
        assert!(ordinary_shared264::cube(key).is_some(), "{key}");
        let correct = if crate::harvest264::dry_plan(key, None, 0)
            .unwrap()
            .can_harvest
        {
            if entry.family_name() == "planks" {
                Some("minecraft:wooden_axe")
            } else {
                None
            }
        } else {
            Some("minecraft:wooden_pickaxe")
        };
        if let Some(tool) = correct {
            stock(&mut s, 1, tool, 1);
        }
        let plan = crate::harvest264::dry_plan(key, correct, 0).unwrap();
        assert!(plan.can_harvest);
        // Existing prepared test stock, never inserted into a new player world.
        assert!(!s.place_against(&mut w, CELL, [1, 0, 5], 0));
        assert_eq!(s.count(key_item(key)), 1);
        assert!(s.place_against(&mut w, CELL, ANCHOR, 0), "{key}");
        assert_eq!(s.count(key_item(key)), 0);
        assert!(!s.place_against(&mut w, CELL, ANCHOR, 0));
        assert!(matches!(w.block_at(CELL),Some(BlockAt::Shared(c)) if c.java_key()==key));
        assert_eq!(
            w.collision_boxes(CELL),
            [Some(Aabb::FULL.at(CELL)), None, None, None]
        );
        let ray = crate::slab_practice::select(&w, [2.5, 4., 5.5], [0., -1., 0.], 5.).unwrap();
        assert_eq!(ray.cell, CELL);
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("survival.json");
        s.save(&w, &path).unwrap();
        let placed = std::fs::read(&path).unwrap();
        let expected = if ordinary_shared264::legacy(key) {
            12
        } else {
            13
        };
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&placed).unwrap()["version"],
            expected
        );
        let (mut w, mut s) = Survival::open(&path).unwrap();
        assert!(matches!(w.block_at(CELL),Some(BlockAt::Shared(c)) if c.java_key()==key));
        assert_eq!(
            s.mine(&mut w, Some(CELL), true, 1, plan.ticks as u16 - 1),
            Mining::Progress(plan.ticks as u16 - 1, plan.ticks as u16)
        );
        assert!(s.drops.is_empty());
        assert_eq!(
            s.mine(&mut w, Some(CELL), true, 1, 1),
            Mining::Broken,
            "{key}"
        );
        assert_eq!(s.drops.len(), 1);
        assert_eq!((s.drops[0].item, s.drops[0].count), (key_item(key), 1));
        if correct.is_some() {
            assert_eq!(s.slots[1].unwrap().wear, 1);
        }
        assert_eq!(s.mine(&mut w, Some(CELL), true, 1, u16::MAX), Mining::Idle);
        assert_eq!(s.pickup(CELL.map(|x| x as f32 + 0.5), 10), 1);
        assert_eq!(s.pickup(CELL.map(|x| x as f32 + 0.5), 10), 0);
        assert_eq!(s.count(key_item(key)), 1);
        s.save(&w, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        for _ in 0..2 {
            let (w, s) = Survival::open(&path).unwrap();
            assert!(!w.solid(CELL));
            assert_eq!(s.count(key_item(key)), 1);
            assert!(s.drops.is_empty());
            s.save(&w, &path).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()["version"],
            expected
        );
    }
    assert_eq!(admitted, 66);
}
#[test]
fn v13_exact_backup_forged_and_legacy_id_boundary_and_no_downgrade() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("survival.json");
    let (mut w, mut s) = Survival::new_ordinary_legacy();
    let old_cell = [3, 1, 5];
    let old_anchor = [3, 0, 5];
    stock(&mut s, 0, "minecraft:stone_bricks", 1);
    stock(&mut s, 1, "minecraft:birch_planks", 1);
    assert!(s.place_against(&mut w, old_cell, old_anchor, 0));
    s.save(&w, &path).unwrap();
    let before = std::fs::read(&path).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&before).unwrap()["version"],
        12
    );
    // A named item may legitimately exist in v12 inventory; only new world
    // cube IDs require v13. Do not invalidate the old valid item catalog.
    let (mut w, mut s) = Survival::open(&path).unwrap();
    assert_eq!(s.count(key_item("minecraft:birch_planks")), 1);
    let backup = d.path().join("survival.pre-shared-v13.json");
    let numbered = d.path().join("survival.pre-shared-v13.1.json");
    std::fs::write(&backup, b"keep-existing-backup").unwrap();
    assert!(s.place_against(&mut w, CELL, ANCHOR, 1));
    s.save(&w, &path).unwrap();
    let placed = std::fs::read(&path).unwrap();
    let valid: serde_json::Value = serde_json::from_slice(&placed).unwrap();
    assert_eq!(valid["version"], 13);
    assert_eq!(valid["world"]["version"], 10);
    assert_eq!(
        valid["world"]["survival_format"],
        "atomic-survival-shared-v13"
    );
    assert_eq!(std::fs::read(&backup).unwrap(), b"keep-existing-backup");
    assert_eq!(std::fs::read(&numbered).unwrap(), before);
    for bad in 0..9 {
        let mut raw = valid.clone();
        let cubes = raw["world"]["shared_cubes"].as_array().unwrap();
        let index = cubes
            .iter()
            .position(|v| v[1] == "atomic:birch_planks")
            .unwrap();
        match bad {
            0 => raw["version"] = 12.into(), // forged outer only
            1 => {
                raw["version"] = 12.into();
                raw["world"]["version"] = 9.into();
                raw["world"]["survival_format"] = "atomic-survival-shared-v12".into();
            }
            2 => raw["world"]["survival_format"] = "atomic-survival-shared-v12".into(),
            3 => raw["world"]["version"] = 9.into(),
            4 => raw["world"]["shared_cubes"][index][1] = "atomic:white_concrete".into(),
            5 => raw["world"]["shared_cubes"][index][1] = "atomic:not_registered".into(),
            6 => raw["world"]["creative_format"] = "atomic-creative-v8".into(),
            7 => {
                let dup = raw["world"]["shared_cubes"][index].clone();
                raw["world"]["shared_cubes"]
                    .as_array_mut()
                    .unwrap()
                    .push(dup);
            }
            _ => raw["world"]["survival_format"] = "forged".into(),
        }
        let bytes = serde_json::to_vec(&raw).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        assert!(Survival::open(&path).is_err(), "bad case {bad}");
        assert!(s.save(&w, &path).is_err(), "bad case {bad}");
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(std::fs::read(&backup).unwrap(), b"keep-existing-backup");
        assert_eq!(std::fs::read(&numbered).unwrap(), before);
    }
    std::fs::write(&path, b"{bad").unwrap();
    assert!(Survival::open(&path).is_err());
    assert!(s.save(&w, &path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"{bad");
    std::fs::write(&path, &placed).unwrap();
    let (mut w, mut s) = Survival::open(&path).unwrap();
    assert_eq!(
        s.mine(&mut w, Some(CELL), true, 1, u16::MAX),
        Mining::Broken
    );
    assert_eq!(s.pickup(CELL.map(|x| x as f32 + 0.5), 10), 1);
    assert_eq!(
        s.mine(&mut w, Some(old_cell), true, 8, u16::MAX),
        Mining::Broken
    );
    assert!(s.drops.is_empty());
    s.save(&w, &path).unwrap();
    let saved = std::fs::read(&path).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&saved).unwrap()["version"],
        13
    );
    for _ in 0..2 {
        let (w, s) = Survival::open(&path).unwrap();
        assert!(!w.solid(CELL) && !w.solid(old_cell));
        assert_eq!(s.count(key_item("minecraft:birch_planks")), 1);
        s.save(&w, &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        assert_eq!(std::fs::read(&numbered).unwrap(), before);
        assert_eq!(std::fs::read(&backup).unwrap(), b"keep-existing-backup");
    }
}
#[test]
fn verified_tool_family_and_unsupported_shears_are_fail_closed() {
    let mut count = 0;
    for entry in CubeRegistry::embedded()
        .entries()
        .filter(|e| e.creative_version() >= 7)
    {
        let key = entry.java_key();
        assert!(ordinary_shared264::cube(key).is_some());
        for tool in crate::registry264::registry()
            .item_keys()
            .filter(|k| crate::harvest264::tool(k).is_some())
        {
            let plan = ordinary_shared264::plan(entry, Some(tool), 0).unwrap();
            assert!(plan.ticks > 0 && plan.wear == 1);
            count += 1;
        }
        for tool in [
            "minecraft:shears",
            "minecraft:wooden_sword",
            "minecraft:stick",
        ] {
            assert!(ordinary_shared264::plan(entry, Some(tool), 0).is_err());
        }
    }
    assert_eq!(count, 66 * 28);
    let mut w = World::starter();
    let mut s = Survival::new();
    stock(&mut s, 0, "minecraft:white_wool", 1);
    stock(&mut s, 1, "minecraft:shears", 1);
    assert!(s.place_against(&mut w, CELL, ANCHOR, 0));
    let before = s.slots;
    assert!(matches!(
        s.mine(&mut w, Some(CELL), true, 1, u16::MAX),
        Mining::Failed(_)
    ));
    assert_eq!(s.slots, before);
    assert!(w.solid(CELL));
    assert!(s.drops.is_empty());
    assert!(matches!(
        s.mine_with_grounded(&mut w, Some(CELL), true, 1, u16::MAX, false),
        Mining::Failed(_)
    ));
    assert_eq!(
        s.mine_with_grounded(&mut w, Some(CELL), true, 8, 119, false),
        Mining::Progress(119, 120)
    );
    assert!(w.solid(CELL));
    assert!(s.drops.is_empty());
    assert_eq!(
        s.mine_with_grounded(&mut w, Some(CELL), true, 8, 1, false),
        Mining::Broken
    );
    assert_eq!(s.drops[0].item, key_item("minecraft:white_wool"));
}

#[test]
fn exact_native_v12_fixture_emits_v13_from_real_placement() {
    // Same prepared v12 bytes as the independent native mouse fixture. Not a
    // starter grant, not hand-authored v13. Test-only optional writer export.
    let bytes=br#"{"version":12,"world":{"version":9,"survival_format":"atomic-survival-shared-v12","blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[2,0,4],[2,1,4]],"shared_cubes":[[[2,1,4],"atomic:stone_bricks"]]},"slots":[{"item":"minecraft:birch_planks","count":2,"wear":0},{"item":"minecraft:wooden_axe","count":1,"wear":5},null,null,null,null,null,null,null],"drops":[]}"#;
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("survival.json");
    std::fs::write(&path, bytes).unwrap();
    let (mut w, mut s) = Survival::open(&path).unwrap();
    let target = [0, 1, 2];
    let hit = crate::slab_practice::select(&w, [0.5, 4., 2.5], [0., -1., 0.], 5.).unwrap();
    assert_eq!(hit.cell, [0, 0, 2]);
    assert!(s.place_against(&mut w, target, hit.cell, 0));
    s.save(&w, &path).unwrap();
    let placed = std::fs::read(&path).unwrap();
    assert_eq!(
        std::fs::read(d.path().join("survival.pre-shared-v13.json")).unwrap(),
        bytes
    );
    let doc: serde_json::Value = serde_json::from_slice(&placed).unwrap();
    assert_eq!(doc["version"], 13);
    assert_eq!(doc["world"]["version"], 10);
    assert_eq!(
        doc["world"]["survival_format"],
        "atomic-survival-shared-v13"
    );
    assert_eq!(s.count(key_item("minecraft:birch_planks")), 1);
    assert_eq!(s.slots[1].unwrap().wear, 5);
    assert!(
        matches!(w.block_at(target),Some(BlockAt::Shared(c)) if c.java_key()=="minecraft:birch_planks")
    );
    assert!(
        matches!(w.block_at([2,1,4]),Some(BlockAt::Shared(c)) if c.java_key()=="minecraft:stone_bricks")
    );
    let (mut w, mut s) = Survival::open(&path).unwrap();
    assert_eq!(s.mine(&mut w, Some(target), true, 1, 30), Mining::Broken);
    assert_eq!(s.pickup(target.map(|v| v as f32 + 0.5), 10), 1);
    assert_eq!(s.count(key_item("minecraft:birch_planks")), 2);
    assert_eq!(s.slots[1].unwrap().wear, 6);
    if let Some(export) = std::env::var_os("ATOMIC_TEST_EXPORT_SHARED_V13") {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(export)
            .unwrap();
        file.write_all(&placed).unwrap();
    }
}

#[test]
fn new_cube_drop_capacity_and_invalid_stock_never_destroy_items_or_wear_tool() {
    let mut w = World::starter();
    let mut s = Survival::new();
    stock(&mut s, 0, "minecraft:birch_planks", 0);
    assert!(!s.place_against(&mut w, CELL, ANCHOR, 0));
    assert!(!w.solid(CELL));
    stock(&mut s, 0, "minecraft:birch_planks", 1);
    stock(&mut s, 1, "minecraft:wooden_axe", 1);
    assert!(s.place_against(&mut w, CELL, ANCHOR, 0));
    let full = Drop {
        cell: [0, 1, 1],
        item: Item::Stick,
        count: 1,
        age: 0,
    };
    s.drops.resize(MAX_DROPS, full);
    assert_eq!(
        s.mine(&mut w, Some(CELL), true, 1, 30),
        Mining::Progress(30, 30)
    );
    assert!(w.solid(CELL));
    assert_eq!(s.slots[1].unwrap().wear, 0);
    assert_eq!(s.drops.len(), MAX_DROPS);
    s.drops.pop();
    assert_eq!(s.mine(&mut w, Some(CELL), true, 1, 1), Mining::Broken);
    assert!(!w.solid(CELL));
    assert_eq!(s.slots[1].unwrap().wear, 1);
    assert_eq!(s.drops.len(), MAX_DROPS);
    assert_eq!(
        s.drops.last().unwrap().item,
        key_item("minecraft:birch_planks")
    );
    assert_eq!(s.mine(&mut w, Some(CELL), true, 1, 1), Mining::Idle);
    assert_eq!(s.drops.len(), MAX_DROPS);
}
