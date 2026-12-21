use super::*;

const PAIRS: [(Item, Item); 3] = [
    (Item::Coal, Item::CoalBlock),
    (Item::IronIngot, Item::IronBlock),
    (Item::RawIron, Item::RawIronBlock),
];

fn doc(path: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
fn one(item: Item, col: usize, row: usize) -> [[Option<Item>; 3]; 3] {
    let mut grid = [[None; 3]; 3];
    grid[row][col] = Some(item);
    grid
}

#[test]
fn one_grid_authority_crafts_all_three_pairs_with_exact_quantities_and_stations() {
    let temp = tempfile::tempdir().unwrap();
    for (unit, compact) in PAIRS {
        let path = temp.path().join(unit.label());
        let (mut w, mut s) = Survival::open_practice(&path).unwrap();
        let frozen_world = serde_json::to_value(w.document()).unwrap();
        let forward = [[Some(unit); 3]; 3];
        assert_eq!(s.add(unit, 9), 0);
        assert!(
            s.craft_reserved_shape(forward, Station::Hands, compact)
                .is_err()
        );
        let mut wrong = forward;
        wrong[0][0] = Some(Item::Stick);
        assert!(
            s.craft_reserved_shape(wrong, Station::Workbench, compact)
                .is_err()
        );
        assert_eq!(s.count(unit), 9);
        s.craft_reserved_shape(forward, Station::Workbench, compact)
            .unwrap();
        assert_eq!((s.count(unit), s.count(compact)), (0, 1));
        let slot = s
            .slots
            .iter()
            .position(|v| v.is_some_and(|x| x.item == compact))
            .unwrap();
        assert!(!s.place_against(&mut w, [1, 1, 2], [1, 0, 2], slot));
        assert_eq!(serde_json::to_value(w.document()).unwrap(), frozen_world);
        assert!(
            s.craft_reserved_shape(one(compact, 2, 0), Station::Hands, unit)
                .is_err()
        );
        let mut extra = one(compact, 0, 0);
        extra[1][1] = Some(compact);
        assert!(s.craft_reserved_shape(extra, Station::Hands, unit).is_err());
        assert_eq!(s.count(compact), 1);
        s.craft_reserved_shape(one(compact, 1, 1), Station::Hands, unit)
            .unwrap();
        assert_eq!((s.count(unit), s.count(compact)), (9, 0));
        s.craft_reserved_shape(forward, Station::Workbench, compact)
            .unwrap();
        s.craft_reserved_shape(one(compact, 2, 2), Station::Workbench, unit)
            .unwrap();
        assert_eq!((s.count(unit), s.count(compact)), (9, 0));
    }
}

#[test]
fn full_hotbar_wrong_mode_and_partial_output_leave_all_owned_items_intact() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("mine-practice.json");
    let (w, mut s) = Survival::open_practice(&path).unwrap();
    s.slots.fill(Some(Stack {
        item: Item::Cobblestone,
        count: 64,
        wear: 0,
    }));
    s.slots[0] = Some(Stack {
        item: Item::Coal,
        count: 64,
        wear: 0,
    });
    s.save(&w, &path).unwrap();
    let before = std::fs::read(&path).unwrap();
    let bag = s.slots;
    assert!(
        s.craft_reserved_shape(
            [[Some(Item::Coal); 3]; 3],
            Station::Workbench,
            Item::CoalBlock
        )
        .is_err()
    );
    assert_eq!(bag, s.slots);
    s.save(&w, &path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(doc(&path)["version"], 2);
    assert!(
        !path
            .with_file_name("mine-practice.pre-storage-v5.json")
            .exists()
    );

    s.slots[0] = Some(Stack {
        item: Item::Coal,
        count: 60,
        wear: 0,
    });
    s.slots[1] = Some(Stack {
        item: Item::CoalBlock,
        count: 2,
        wear: 0,
    });
    let bag = s.slots;
    assert!(
        s.craft_reserved_shape(one(Item::CoalBlock, 0, 0), Station::Hands, Item::Coal)
            .is_err()
    );
    assert_eq!(bag, s.slots);
    s.slots[2] = None;
    s.craft_reserved_shape(one(Item::CoalBlock, 0, 0), Station::Hands, Item::Coal)
        .unwrap();
    assert_eq!(s.count(Item::Coal), 69);
    assert_eq!(s.count(Item::CoalBlock), 1);
    assert_eq!(s.slots[0].unwrap().count, 64);
    assert_eq!(s.slots[2].unwrap().count, 5);

    let mut ordinary = Survival::new();
    ordinary.add(Item::Coal, 9);
    assert!(
        ordinary
            .craft_reserved_shape(
                [[Some(Item::Coal); 3]; 3],
                Station::Workbench,
                Item::CoalBlock
            )
            .is_err()
    );
    assert_eq!(ordinary.count(Item::Coal), 9);
}

#[test]
fn v4_mine_bytes_preserved_once_v5_keeps_nested_world_and_unknown_data_is_not_rewritten() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("mine-practice.json");
    let backup = path.with_file_name("mine-practice.pre-storage-v5.json");
    let (mut w, mut s) = Survival::open_practice(&path).unwrap();
    s.add(Item::Stick, 4);
    s.add(Item::Planks, 2);
    s.add(Item::RawIron, 9);
    s.craft_reserved_shape(
        [
            [Some(Item::Stick), Some(Item::Planks), Some(Item::Stick)],
            [Some(Item::Stick), Some(Item::Planks), Some(Item::Stick)],
            [None; 3],
        ],
        Station::Workbench,
        Item::OakFenceGate,
    )
    .unwrap();
    let slot = s
        .slots
        .iter()
        .position(|v| v.is_some_and(|x| x.item == Item::OakFenceGate))
        .unwrap();
    assert!(s.place_gate(&mut w, [2, 1, 2], [2, 0, 2], slot, [0., 0., -1.], None));
    s.save(&w, &path).unwrap();
    let original = std::fs::read(&path).unwrap();
    let before = doc(&path);
    assert_eq!(before["version"], 4);
    assert_eq!(before["world"]["version"], 4);
    assert!(!backup.exists());
    let (w, mut s) = Survival::open_practice(&path).unwrap();
    s.craft_reserved_shape(
        [[Some(Item::RawIron); 3]; 3],
        Station::Workbench,
        Item::RawIronBlock,
    )
    .unwrap();
    s.save(&w, &path).unwrap();
    let packed = doc(&path);
    assert_eq!(packed["version"], 5);
    assert_eq!(packed["world"], before["world"]);
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    assert!(Survival::open(&path).is_err());
    let (w, mut s) = Survival::open_practice(&path).unwrap();
    assert_eq!(s.count(Item::RawIronBlock), 1);
    s.craft_reserved_shape(one(Item::RawIronBlock, 1, 0), Station::Hands, Item::RawIron)
        .unwrap();
    s.save(&w, &path).unwrap();
    assert_eq!(doc(&path)["version"], 5);
    assert_eq!(doc(&path)["world"], before["world"]);
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 2);
    let compact = packed["slots"]
        .as_array()
        .unwrap()
        .iter()
        .position(|slot| slot["item"] == "atomic:raw_iron_block")
        .unwrap();
    let mut invalid = Vec::new();
    for unsupported in [4, 6] {
        let mut bad = packed.clone();
        bad["version"] = serde_json::json!(unsupported);
        invalid.push(bad);
    }
    for (field, n) in [("count", 0), ("count", 65), ("wear", 1)] {
        let mut bad = packed.clone();
        bad["slots"][compact][field] = serde_json::json!(n);
        invalid.push(bad);
    }
    let mut dropped = packed.clone();
    dropped["drops"] = serde_json::json!([{"cell":[0,1,1],"item":"atomic:raw_iron_block","age":0}]);
    invalid.push(dropped);
    for bad in invalid {
        let b = serde_json::to_vec(&bad).unwrap();
        std::fs::write(&path, &b).unwrap();
        assert!(Survival::open_practice(&path).is_err());
        assert!(s.save(&w, &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b);
        assert_eq!(std::fs::read(&backup).unwrap(), original);
    }
}

#[test]
fn a_completed_pack_then_unpack_before_first_save_never_moves_the_legacy_format() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("mine-practice.json");
    let (w, mut s) = Survival::open_practice(&path).unwrap();
    s.add(Item::Coal, 9);
    s.save(&w, &path).unwrap();
    let before = std::fs::read(&path).unwrap();
    s.craft_reserved_shape(
        [[Some(Item::Coal); 3]; 3],
        Station::Workbench,
        Item::CoalBlock,
    )
    .unwrap();
    s.craft_reserved_shape(one(Item::CoalBlock, 0, 0), Station::Hands, Item::Coal)
        .unwrap();
    s.save(&w, &path).unwrap();
    assert_eq!(doc(&path)["version"], 2);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 1);
}

#[test]
fn actual_windows_fixture_keeps_old_gate_and_real_strafe_reaches_hand_crafting_ray() {
    use crate::{hit, movement::Player};
    use macroquad::prelude::{Vec3, vec3};
    let harness = include_str!("../../.github/live.ps1");
    let fixture = harness
        .split_once("function Write-StorageFixture(")
        .unwrap()
        .1
        .lines()
        .find_map(|line| line.trim().strip_prefix("$fixture='")?.strip_suffix('\''))
        .expect("Windows uses one explicit controlled Mine fixture");
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("mine-practice.json");
    std::fs::write(&path, fixture).unwrap();
    let (w, s) = Survival::open_practice(&path).unwrap();
    assert_eq!(doc(&path)["version"], 4);
    assert!(w.gate([3, 1, 2]).unwrap().open);
    for (unit, compact) in PAIRS {
        assert_eq!((s.count(unit), s.count(compact)), (9, 0));
    }
    s.save(&w, &path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), fixture.as_bytes());
    let mut player = Player::spawn(&w);
    let pitch = -0.55_f32;
    let ray = (-Vec3::Z * pitch.cos() + Vec3::Y * pitch.sin()).to_array();
    let initial = hit(&w, player.eye().to_array(), ray, 5.).unwrap();
    assert_eq!(w.material(initial.0), Some(Material::CraftingTable));
    for _ in 0..27 {
        player.tick(&w, Vec3::X, false, 1. / 60.);
    }
    assert!(player.position().x > 1.5 && player.position().x < 3.);
    assert_eq!(player.position().y, 1.);
    let side = hit(&w, player.eye().to_array(), ray, 5.).unwrap();
    assert_ne!(w.material(side.0), Some(Material::CraftingTable));
    assert_ne!(w.material(side.0), Some(Material::Furnace));
    assert!(player.position().distance(vec3(0.5, 1., 5.5)) > 1.);
}
