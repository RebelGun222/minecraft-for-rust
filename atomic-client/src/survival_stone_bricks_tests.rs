use super::{Editor, Slot as TSlot};
use crate::{
    Cell, Material,
    catalog::{Item, Station, catalog},
    normal_crafting::{Crafting, Mouse, Slot as CSlot},
    survival::{Mining, Survival},
};
fn item(k: &str) -> Item {
    catalog().item_from_java(k).unwrap()
}
fn hot(s: &Survival, item: Item) -> usize {
    s.slots
        .iter()
        .position(|v| v.is_some_and(|x| x.item == item))
        .unwrap()
}
fn craft(s: &mut Survival, station: Station, ing: &[(Item, &[usize])], out: Item, amount: u8) {
    let mut e = Crafting::new(s, station);
    for &(i, positions) in ing {
        let n = e
            .hot
            .iter()
            .position(|v| v.is_some_and(|x| x.item == i))
            .unwrap();
        e.click(CSlot::Hot(n), Mouse::Left).unwrap();
        for &c in positions {
            e.click(CSlot::Ingredient(c), Mouse::Right).unwrap();
        }
        if e.cursor().is_some() {
            e.click(CSlot::Hot(n), Mouse::Left).unwrap();
        }
    }
    let p = e.preview().unwrap();
    assert_eq!((p.item, p.count), (out, amount));
    e.click(CSlot::Output, Mouse::Left).unwrap();
    e.close(s).unwrap();
}
fn smelt(s: &mut Survival, cell: Cell, input: Item, output: Item, count: u8) {
    let n = hot(s, input);
    let mut e = Editor::new(cell);
    e.click(s, TSlot::Hot(n), Mouse::Left).unwrap();
    e.click(s, TSlot::Input, Mouse::Left).unwrap();
    if s.thermal[&cell].burn() == 0 {
        let fuel = hot(s, Item::Planks);
        e.click(s, TSlot::Hot(fuel), Mouse::Left).unwrap();
        e.click(s, TSlot::Fuel, Mouse::Left).unwrap();
    }
    e.close(s).unwrap();
    assert_eq!(s.tick_thermal(u16::from(count) * 200), usize::from(count));
    let mut e = Editor::new(cell);
    e.click_with_roll(s, TSlot::Output, Mouse::Left, || 0.)
        .unwrap();
    e.close(s).unwrap();
    assert_eq!(s.count(output), u16::from(count));
}
#[test]
fn fresh_stone_brick_route_migrates_only_on_placement() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("survival.json");
    let (mut w, mut s) = Survival::open(&p).unwrap();
    assert!(s.slots.iter().all(Option::is_none));
    for c in [[0, 2, 4], [0, 1, 3], [0, 1, 2], [4, 1, 1], [5, 1, 1]] {
        assert_eq!(s.mine(&mut w, Some(c), true, 8, u16::MAX), Mining::Broken);
        assert_eq!(s.pickup(c.map(|v| v as f32 + 0.5), 10), 1);
    }
    for _ in 0..5 {
        craft(
            &mut s,
            Station::Hands,
            &[(Item::Log, &[0])],
            Item::Planks,
            4,
        );
    }
    craft(
        &mut s,
        Station::Hands,
        &[(Item::Planks, &[0, 1, 3, 4])],
        Item::Workbench,
        1,
    );
    craft(
        &mut s,
        Station::Hands,
        &[(Item::Planks, &[0, 3])],
        Item::Stick,
        4,
    );
    let b = [0, 1, 5];
    assert!(s.place_against(&mut w, b, [0, 0, 5], hot(&s, Item::Workbench)));
    craft(
        &mut s,
        Station::Workbench,
        &[(Item::Planks, &[0, 1, 2]), (Item::Stick, &[4, 7])],
        Item::WoodenPickaxe,
        1,
    );
    let pick = hot(&s, Item::WoodenPickaxe);
    for c in [
        [0, 0, 2],
        [-1, 0, 2],
        [1, 0, 2],
        [3, 0, 2],
        [3, 0, 3],
        [3, 0, 4],
        [4, 0, 2],
        [4, 0, 3],
        [4, -1, 3],
        [5, 0, 2],
        [5, 0, 3],
        [5, 0, 4],
    ] {
        // Only actual stone cells may be used, no artificial material.
        assert_eq!(
            w.material(c),
            Some(Material::Stone),
            "missing fresh stone {c:?}"
        );
        assert_eq!(
            s.mine(&mut w, Some(c), true, pick, u16::MAX),
            Mining::Broken
        );
        assert_eq!(s.pickup(c.map(|v| v as f32 + 0.5), 10), 1);
    }
    craft(
        &mut s,
        Station::Workbench,
        &[(Item::Cobblestone, &[0, 1, 2, 3, 5, 6, 7, 8])],
        Item::Furnace,
        1,
    );
    let f = [1, 1, 5];
    assert!(s.place_against(&mut w, f, [1, 0, 5], hot(&s, Item::Furnace)));
    let stone = item("minecraft:stone");
    let bricks = item("minecraft:stone_bricks");
    smelt(&mut s, f, Item::Cobblestone, stone, 4);
    craft(&mut s, Station::Hands, &[(stone, &[0, 1, 3, 4])], bricks, 4);
    s.save(&w, &p).unwrap();
    let prior = std::fs::read(&p).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&prior).unwrap()["version"],
        10
    );
    let cell = [2, 1, 5];
    let selected = hot(&s, bricks);
    assert!(!s.place_against(&mut w, cell, [1, 0, 5], selected));
    assert_eq!(s.count(bricks), 4);
    assert!(s.place_against(&mut w, cell, [2, 0, 5], selected));
    assert_eq!(s.count(bricks), 3);
    s.save(&w, &p).unwrap();
    assert_eq!(
        std::fs::read(d.path().join("survival.pre-shared-v12.json")).unwrap(),
        prior
    );
    let (mut w, mut s) = Survival::open(&p).unwrap();
    assert_eq!(
        s.mine(
            &mut w,
            Some(cell),
            true,
            hot(&s, Item::WoodenPickaxe),
            u16::MAX
        ),
        Mining::Broken
    );
    assert_eq!(s.pickup(cell.map(|v| v as f32 + 0.5), 10), 1);
    assert_eq!(s.count(bricks), 4);
    assert_eq!(
        s.mine(&mut w, Some(cell), true, pick, u16::MAX),
        Mining::Idle
    );
    let slab = item("minecraft:stone_brick_slab");
    let chis = item("minecraft:chiseled_stone_bricks");
    let cracked = item("minecraft:cracked_stone_bricks");
    craft(&mut s, Station::Workbench, &[(bricks, &[0, 1, 2])], slab, 6);
    craft(&mut s, Station::Hands, &[(slab, &[0, 3])], chis, 1);
    smelt(&mut s, f, bricks, cracked, 1);
    assert!(s.place_against(&mut w, cell, [2, 0, 5], hot(&s, chis)));
    let c2 = [3, 1, 5];
    assert!(s.place_against(&mut w, c2, [3, 0, 5], hot(&s, cracked)));
    s.save(&w, &p).unwrap();
    let bytes = std::fs::read(&p).unwrap();
    for _ in 0..2 {
        let (w, s) = Survival::open(&p).unwrap();
        assert!(w.solid(cell) && w.solid(c2));
        assert_eq!(s.count(chis), 0);
        assert_eq!(s.count(cracked), 0);
        s.save(&w, &p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), bytes);
    }
}

#[test]
fn shared_save_and_mining_boundaries_are_fail_closed() {
    use crate::{BlockAt, ordinary_shared264, shared_cubes::CubeRegistry};
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("survival.json");
    let (mut w, mut s) = Survival::open(&p).unwrap();
    let registry = CubeRegistry::embedded();
    assert_eq!(registry.entries().count(), 99);
    for cube in registry.entries() {
        let admitted = ordinary_shared264::KEYS.contains(&cube.java_key());
        assert_eq!(
            ordinary_shared264::cube(cube.java_key()).is_some(),
            admitted
        );
        if !admitted {
            let i = item(cube.java_key());
            s.slots[0] = Some(crate::survival::Stack {
                item: i,
                count: 1,
                wear: 0,
            });
            assert!(!s.place_against(&mut w, [2, 1, 5], [2, 0, 5], 0));
            assert_eq!(s.slots[0].unwrap().count, 1);
        }
    }
    let b = item("minecraft:stone_bricks");
    let pick = item("minecraft:stone_pickaxe");
    let axe = item("minecraft:wooden_axe");
    // Controlled fixture for tool boundaries, never supplied by starter.
    s.slots[0] = Some(crate::survival::Stack {
        item: b,
        count: 4,
        wear: 0,
    });
    s.slots[1] = Some(crate::survival::Stack {
        item: pick,
        count: 1,
        wear: 130,
    });
    s.slots[2] = Some(crate::survival::Stack {
        item: axe,
        count: 1,
        wear: 0,
    });
    s.save(&w, &p).unwrap();
    let prior = std::fs::read(&p).unwrap();
    let at = [2, 1, 5];
    assert!(s.place_against(&mut w, at, [2, 0, 5], 0));
    assert!(
        matches!(w.block_at(at),Some(BlockAt::Shared(c)) if c.java_key()=="minecraft:stone_bricks")
    );
    s.save(&w, &p).unwrap();
    let valid = std::fs::read(&p).unwrap();
    let base: serde_json::Value = serde_json::from_slice(&valid).unwrap();
    assert_eq!(base["version"], 12);
    assert_eq!(base["world"]["version"], 9);
    assert_eq!(
        base["world"]["survival_format"],
        "atomic-survival-shared-v12"
    );
    assert_eq!(
        std::fs::read(d.path().join("survival.pre-shared-v12.json")).unwrap(),
        prior
    );
    for bad in [0, 1, 2, 3] {
        let mut doc = base.clone();
        match bad {
            0 => doc["version"] = 11.into(),
            1 => doc["world"]["shared_cubes"][0][1] = "atomic:mossy_stone_bricks".into(),
            2 => {
                doc["world"]["version"] = 7.into();
                doc["world"]
                    .as_object_mut()
                    .unwrap()
                    .remove("survival_format");
            }
            _ => doc["world"]["survival_format"] = "atomic-creative-v8".into(),
        }
        let path = d.path().join(format!("bad-{bad}.json"));
        let source = serde_json::to_vec(&doc).unwrap();
        std::fs::write(&path, &source).unwrap();
        assert!(Survival::open(&path).is_err());
        assert!(s.save(&w, &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), source);
    }
    let (mut w, mut s) = Survival::open(&p).unwrap();
    let plan = crate::harvest264::dry_plan(
        "minecraft:stone_bricks",
        Some("minecraft:stone_pickaxe"),
        130,
    )
    .unwrap();
    assert_eq!(
        s.mine(&mut w, Some(at), true, 1, plan.ticks as u16 - 1),
        Mining::Progress(plan.ticks as u16 - 1, plan.ticks as u16)
    );
    assert_eq!(s.slots[1].unwrap().wear, 130);
    assert!(s.drops.is_empty());
    assert_eq!(s.mine(&mut w, Some(at), true, 1, 1), Mining::Broken);
    assert!(s.slots[1].is_none());
    assert_eq!(s.pickup(at.map(|n| n as f32 + 0.5), 10), 1);
    assert_eq!(s.count(b), 4);
    assert_eq!(s.mine(&mut w, Some(at), true, 1, u16::MAX), Mining::Idle);
    assert!(s.place_against(&mut w, at, [2, 0, 5], 0));
    // Already broken pick in an invalid in-memory fixture must fail closed.
    s.slots[1] = Some(crate::survival::Stack {
        item: pick,
        count: 1,
        wear: 131,
    });
    assert!(matches!(
        s.mine(&mut w, Some(at), true, 1, u16::MAX),
        Mining::Failed(_)
    ));
    assert!(w.solid(at));
    assert_eq!(s.slots[1].unwrap().wear, 131);
    assert!(s.drops.is_empty());
    s.slots[1] = None;
    assert_eq!(s.mine(&mut w, Some(at), true, 2, u16::MAX), Mining::Broken);
    assert!(s.drops.is_empty());
    assert_eq!(s.slots[2].unwrap().wear, 1);
    assert_eq!(s.count(b), 3);
    assert!(s.place_against(&mut w, at, [2, 0, 5], 0));
    assert!(matches!(
        s.mine_with_grounded(&mut w, Some(at), true, 1, u16::MAX, false),
        Mining::Failed(_)
    ));
    assert!(w.solid(at));
    assert_eq!(s.mine(&mut w, Some(at), true, 1, u16::MAX), Mining::Broken);
    assert!(s.drops.is_empty());
    assert_eq!(s.count(b), 2);
    // New format persists after the last block is gone.
    s.save(&w, &p).unwrap();
    let bytes = std::fs::read(&p).unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 12);
    assert!(doc["world"].get("shared_cubes").is_none());
    for _ in 0..2 {
        let (w, s) = Survival::open(&p).unwrap();
        assert!(!w.solid(at));
        assert_eq!(s.count(b), 2);
        assert!(s.drops.is_empty());
        s.save(&w, &p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), bytes);
    }
}
