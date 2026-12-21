use super::*;

const MINERALS: [(Item, Material); 3] = [
    (Item::CoalBlock, Material::CoalBlock),
    (Item::IronBlock, Material::IronBlock),
    (Item::RawIronBlock, Material::RawIronBlock),
];

fn find_slot(s: &Survival, item: Item) -> usize {
    s.slots
        .iter()
        .position(|v| v.is_some_and(|x| x.item == item))
        .unwrap()
}

fn occupy(s: &mut Survival, world: &mut World, cell: Cell, item: Item) {
    assert!(s.place_against(
        world,
        cell,
        [cell[0], cell[1] - 1, cell[2]],
        find_slot(s, item)
    ));
}

#[test]
fn existing_compact_materials_place_as_ordinary_full_cubes_in_mine_only() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("mine-practice.json");
    let (mut w, mut s) = Survival::open_practice(&p).unwrap();
    for (x, (item, material)) in MINERALS.into_iter().enumerate() {
        let c = [x as i32 + 3, 1, 2];
        s.add(item, 2);
        occupy(&mut s, &mut w, c, item);
        assert_eq!(w.material(c), Some(material));
        assert_eq!(s.count(item), 1);
        let target = crate::hit(&w, [c[0] as f32 + 0.5, 1.5, 3.5], [0., 0., -1.], 1.0).unwrap();
        assert_eq!(target, (c, Some([c[0], 1, 3])));
        assert!(!s.place_against(&mut w, c, [c[0], 0, 2], find_slot(&s, item)));
        assert!(!s.place_against(&mut w, [17, 1, 2], [16, 1, 2], find_slot(&s, item)));
        assert_eq!(s.count(item), 1);
    }
    let mut normal = Survival::new();
    normal.add(Item::CoalBlock, 1);
    assert!(!normal.place_against(&mut w, [6, 1, 2], [6, 0, 2], 0));
    assert_eq!(normal.count(Item::CoalBlock), 1);
    assert_eq!(w.material([6, 1, 2]), None);
}

#[test]
fn verified_tool_tiers_distinguish_wooden_and_stone_and_preserve_pickup() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("mine-practice.json");
    let (mut w, mut s) = Survival::open_practice(&p).unwrap();
    s.add(Item::WoodenPickaxe, 1);
    s.add(Item::StonePickaxe, 1);
    let wood = find_slot(&s, Item::WoodenPickaxe);
    let stone = find_slot(&s, Item::StonePickaxe);
    for (i, (item, _)) in MINERALS.into_iter().enumerate() {
        let c = [i as i32 + 3, 1, 2];
        s.add(item, 2);
        occupy(&mut s, &mut w, c, item);
        assert!(matches!(
            s.mine(&mut w, Some(c), true, wood, 1),
            Mining::Progress(1, _)
        ));
        assert_eq!(s.mine(&mut w, None, false, wood, u16::MAX), Mining::Idle);
        assert!(matches!(
            s.mine(&mut w, Some(c), true, wood, 1),
            Mining::Progress(1, _)
        ));
        assert_eq!(
            s.mine(&mut w, Some(c), true, wood, u16::MAX),
            Mining::Broken
        );
        assert!(!w.solid(c));
        assert_eq!(s.drops.len(), usize::from(item == Item::CoalBlock));
        if item == Item::CoalBlock {
            assert_eq!(s.drops[0].item, item);
            assert_eq!(s.pickup([c[0] as f32 + 0.5, 1.5, 2.5], u16::MAX), 1);
        }
        occupy(&mut s, &mut w, c, item);
        assert_eq!(
            s.mine(&mut w, Some(c), true, stone, u16::MAX),
            Mining::Broken
        );
        assert_eq!(s.drops.len(), 1);
        assert_eq!(s.drops[0].item, item);
        assert_eq!(s.pickup([c[0] as f32 + 0.5, 1.5, 2.5], u16::MAX), 1);
    }
    assert_eq!(s.slots[wood].unwrap().wear, 3);
    assert_eq!(s.slots[stone].unwrap().wear, 3);
    // Last use is charged but the current block can still be recovered.
    let c = [3, 1, 2];
    occupy(&mut s, &mut w, c, Item::IronBlock);
    s.slots[stone].as_mut().unwrap().wear = catalog().item(Item::StonePickaxe).durability - 1;
    assert_eq!(
        s.mine(&mut w, Some(c), true, stone, u16::MAX),
        Mining::Broken
    );
    assert!(s.slots[stone].is_none());
    assert_eq!(s.drops[0].item, Item::IronBlock);
}

#[test]
fn actual_817_style_save_migrates_on_placement_and_keeps_real_mineral_drop_after_restart() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("mine-practice.json");
    let rollback = path.with_file_name("mine-practice.pre-minerals-v6.json");
    let (mut w, mut s) = Survival::open_practice(&path).unwrap();
    let g = [-3, 1, 2];
    s.add(Item::OakFenceGate, 1);
    assert!(s.place_gate(
        &mut w,
        g,
        [-3, 0, 2],
        find_slot(&s, Item::OakFenceGate),
        [0., 0., -1.],
        None
    ));
    s.add(Item::CoalBlock, 1);
    s.add(Item::WoodenPickaxe, 1);
    s.save(&w, &path).unwrap();
    let original = std::fs::read(&path).unwrap();
    let v5: serde_json::Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(v5["version"], 5);
    assert_eq!(v5["world"]["version"], 4);
    assert!(!rollback.exists());
    let (mut w, mut s) = Survival::open_practice(&path).unwrap();
    let b = [3, 1, 2];
    occupy(&mut s, &mut w, b, Item::CoalBlock);
    s.save(&w, &path).unwrap();
    let placed: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(placed["version"], 6);
    assert_eq!(placed["world"]["version"], 5);
    assert_eq!(placed["world"]["gates"], v5["world"]["gates"]);
    assert_eq!(std::fs::read(&rollback).unwrap(), original);
    let (mut w, mut s) = Survival::open_practice(&path).unwrap();
    let slot = find_slot(&s, Item::WoodenPickaxe);
    assert_eq!(
        s.mine(&mut w, Some(b), true, slot, u16::MAX),
        Mining::Broken
    );
    assert_eq!(s.drops[0].item, Item::CoalBlock);
    s.save(&w, &path).unwrap();
    let drop_bytes = std::fs::read(&path).unwrap();
    let drop_doc: serde_json::Value = serde_json::from_slice(&drop_bytes).unwrap();
    assert_eq!(drop_doc["version"], 6);
    assert_eq!(drop_doc["world"]["version"], 5);
    let (w, s) = Survival::open_practice(&path).unwrap();
    assert!(w.gate(g).is_some());
    assert_eq!(s.drops[0].item, Item::CoalBlock);
    s.save(&w, &path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), drop_bytes);
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 2);
    for bad in [
        {
            let mut d = placed.clone();
            d["version"] = 5.into();
            d
        },
        {
            let mut d = placed.clone();
            d["world"]["version"] = 4.into();
            d
        },
        {
            let mut d = drop_doc.clone();
            d["version"] = 5.into();
            d
        },
        {
            let mut d = drop_doc.clone();
            d["version"] = 7.into();
            d
        },
    ] {
        let bytes = serde_json::to_vec(&bad).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        assert!(Survival::open_practice(&path).is_err());
        assert!(s.save(&w, &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(std::fs::read(&rollback).unwrap(), original);
    }
}

#[test]
fn ordinary_world_api_refuses_mine_minerals_even_if_save_was_manually_moved() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("default.json");
    let starter = br#"{"version":1,"blocks":[[0,0,2]]}"#;
    std::fs::write(&path, starter).unwrap();
    let mut creative = World::open(&path).unwrap();
    assert!(!creative.place([0, 1, 2], Material::IronBlock));
    let (mut w, mut s) = Survival::open_practice(&t.path().join("mine-practice.json")).unwrap();
    s.add(Item::IronBlock, 1);
    occupy(&mut s, &mut w, [2, 1, 2], Item::IronBlock);
    assert!(w.save(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), starter);
    let moved = serde_json::to_vec(&w.document()).unwrap();
    std::fs::write(&path, &moved).unwrap();
    assert!(World::open(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), moved);
}

#[test]
fn exact_native_818_fixture_starts_at_workbench_and_full_cube_stops_player() {
    use crate::{hit, movement::Player};
    use macroquad::prelude::Vec3;
    let harness = include_str!("../../.github/live.ps1");
    let fixture = harness
        .split_once("function Write-MineralFixture(")
        .unwrap()
        .1
        .lines()
        .find_map(|line| line.trim().strip_prefix("$fixture='")?.strip_suffix('\''))
        .expect("Windows uses an explicit controlled Mine fixture");
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("mine-practice.json");
    std::fs::write(&path, fixture).unwrap();
    let (mut w, mut s) = Survival::open_practice(&path).unwrap();
    s.save(&w, &path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), fixture.as_bytes());
    assert!(w.gate([3, 1, 2]).unwrap().open);
    let mut player = Player::spawn(&w);
    let pitch = -0.55_f32;
    let ray = (-Vec3::Z * pitch.cos() + Vec3::Y * pitch.sin()).to_array();
    assert_eq!(
        hit(&w, player.eye().to_array(), ray, 5.),
        Some(([0, 1, 2], Some([0, 1, 3])))
    );
    occupy(&mut s, &mut w, [0, 1, 3], Item::CoalBlock);
    for _ in 0..51 {
        player.tick(&w, -Vec3::Z, false, 1. / 60.);
    }
    assert!(
        (player.position().z - 4.3).abs() < 0.01,
        "full cube position {:?}",
        player.position()
    );
}
