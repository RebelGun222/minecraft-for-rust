//! Regression of the shared ordinary dry route on every preexisting plain
//! legacy full cube and all 28 exact audited tool kinds. These are prepared
//! test items; not a claim that every tool can be obtained from the starter.
use super::*;
use crate::{
    harvest264,
    survival::{Mining, Survival},
};
const CELL: Cell = [0, 1, 1];
const ANCHOR: Cell = [0, 0, 1];
const CASES: [(&str, Item, Item); 5] = [
    ("minecraft:oak_log", Item::Log, Item::Log),
    ("minecraft:oak_planks", Item::Planks, Item::Planks),
    ("minecraft:crafting_table", Item::Workbench, Item::Workbench),
    (
        "minecraft:stone",
        Item::Named("minecraft:stone"),
        Item::Cobblestone,
    ),
    (
        "minecraft:cobblestone",
        Item::Cobblestone,
        Item::Cobblestone,
    ),
];
fn placed(item: Item) -> (World, Survival) {
    let mut w = World::starter();
    let mut s = Survival::new();
    assert_eq!(s.add(item, 1), 0);
    assert!(s.place_against(&mut w, CELL, ANCHOR, 0));
    assert_eq!(s.count(item), 0);
    assert!(w.solid(CELL));
    (w, s)
}
fn run_one(key: &str, block: Item, drop: Item, tool: Option<Item>, tool_key: Option<&str>) {
    let (mut w, mut s) = placed(block);
    assert!(admitted(&w, CELL, false));
    let slot = if let Some(tool) = tool {
        assert_eq!(s.add(tool, 1), 0);
        0
    } else {
        8
    };
    let plan = harvest264::dry_plan(key, tool_key, 0).unwrap();
    let t = u16::try_from(plan.ticks).unwrap();
    assert!(t > 0);
    let initial = s.slots[slot];
    assert_eq!(
        s.mine(&mut w, Some(CELL), true, slot, t - 1),
        Mining::Progress(t - 1, t),
        "{key} {tool_key:?}"
    );
    assert!(w.solid(CELL));
    assert!(s.drops.is_empty());
    assert_eq!(s.slots[slot], initial);
    assert_eq!(
        s.mine(&mut w, Some(CELL), true, slot, 1),
        Mining::Broken,
        "{key} {tool_key:?}"
    );
    assert!(!w.solid(CELL));
    match initial {
        None => assert!(s.slots[slot].is_none()),
        Some(old) => {
            let new = s.slots[slot].unwrap();
            assert_eq!(
                new,
                (Stack {
                    wear: old.wear + plan.wear,
                    ..old
                })
            );
        }
    }
    if plan.can_harvest {
        assert_eq!(s.drops.len(), 1);
        assert_eq!((s.drops[0].item, s.drops[0].count), (drop, 1));
        assert_eq!(s.pickup(CELL.map(|x| x as f32 + 0.5), 9), 0);
        assert_eq!(s.pickup(CELL.map(|x| x as f32 + 0.5), 1), 1);
        assert_eq!(s.count(drop), 1);
    } else {
        assert!(s.drops.is_empty());
        assert_eq!(s.count(drop), 0);
    }
    assert!(s.drops.is_empty());
    assert_eq!(s.mine(&mut w, Some(CELL), true, slot, 100), Mining::Idle);
}
#[test]
fn five_legacy_blocks_share_all_twenty_eight_tool_rules_bare_and_non_tools() {
    for (key, block, drop) in CASES {
        run_one(key, block, drop, None, None);
        for family in ["axe", "hoe", "pickaxe", "shovel"] {
            for tier in [
                "wooden",
                "stone",
                "copper",
                "iron",
                "golden",
                "diamond",
                "netherite",
            ] {
                let name = format!("minecraft:{tier}_{family}");
                let tool = catalog().item_from_java(&name).unwrap();
                run_one(key, block, drop, Some(tool), Some(&name));
            }
        }
        // Plain named resources, stackable and durable non-tool defaults:
        // no hidden haste/mining-speed attributes in the checked census.
        for key_name in [
            "minecraft:raw_gold",
            "minecraft:dirt",
            "minecraft:iron_chestplate",
        ] {
            assert!(harvest264::plain_non_tool(key_name));
            run_one(
                key,
                block,
                drop,
                Some(catalog().item_from_java(key_name).unwrap()),
                None,
            );
        }
    }
}
#[test]
fn explicit_wood_axe_ticks_and_incorrect_pick_wear_persist() {
    let dir = tempfile::tempdir().unwrap();
    for (name, expected) in [
        ("minecraft:wooden_axe", 30),
        ("minecraft:iron_axe", 10),
        ("minecraft:wooden_pickaxe", 60),
        ("minecraft:iron_pickaxe", 60),
    ] {
        let (mut w, mut s) = placed(Item::Log);
        let held = catalog().item_from_java(name).unwrap();
        assert_eq!(s.add(held, 1), 0);
        let path = dir
            .path()
            .join(format!("{}.json", name.split(':').nth(1).unwrap()));
        s.save(&w, &path).unwrap();
        let initial = std::fs::read(&path).unwrap();
        let (w2, s2) = Survival::open(&path).unwrap();
        assert_eq!(s2.slots[0].unwrap().wear, 0);
        assert_eq!(std::fs::read(&path).unwrap(), initial);
        // Keep the actual loaded objects, rather than composing a replacement.
        w = w2;
        s = s2;
        assert_eq!(
            s.mine(&mut w, Some(CELL), true, 0, expected - 1),
            Mining::Progress(expected - 1, expected)
        );
        assert_eq!(s.mine(&mut w, Some(CELL), true, 0, 1), Mining::Broken);
        assert_eq!(s.slots[0].unwrap().wear, 1);
        assert_eq!(s.drops[0].item, Item::Log);
        assert_eq!(s.pickup(CELL.map(|x| x as f32 + 0.5), 10), 1);
        assert_eq!(s.count(Item::Log), 1);
        s.save(&w, &path).unwrap();
        let final_bytes = std::fs::read(&path).unwrap();
        for _ in 0..2 {
            let (w, s) = Survival::open(&path).unwrap();
            assert_eq!(s.slots[0].unwrap().wear, 1);
            assert_eq!(s.count(Item::Log), 1);
            assert!(!w.solid(CELL));
            s.save(&w, &path).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), final_bytes);
        }
    }
}
#[test]
fn unsupported_tool_invalid_slots_wear_and_practice_fail_closed() {
    for (_, block, _) in CASES {
        let (mut w, mut s) = placed(block);
        let sword = catalog().item_from_java("minecraft:wooden_sword").unwrap();
        assert!(!harvest264::plain_non_tool("minecraft:wooden_sword"));
        assert!(!harvest264::plain_non_tool("minecraft:shears"));
        assert!(!harvest264::plain_non_tool("minecraft:air"));
        assert_eq!(s.add(sword, 1), 0);
        let old = s.slots[0];
        assert!(matches!(
            s.mine(&mut w, Some(CELL), true, 0, 100),
            Mining::Failed(_)
        ));
        assert_eq!(s.slots[0], old);
        assert!(w.solid(CELL));
        assert!(s.drops.is_empty());
        assert!(matches!(
            s.mine_with_grounded(&mut w, Some(CELL), true, 9, 100, true),
            Mining::Failed(_)
        ));
        assert!(matches!(
            s.mine_with_grounded(&mut w, Some(CELL), true, 0, u16::MAX, false),
            Mining::Failed(_)
        ));
        assert!(matches!(
            s.mine_with_grounded(&mut w, Some(CELL), true, 9, u16::MAX, false),
            Mining::Failed(_)
        ));
        assert!(matches!(
            s.mine_with_grounded(&mut w, Some(CELL), true, 8, 1, false),
            Mining::Progress(1, _)
        ));
        assert!(w.solid(CELL));
        assert!(s.drops.is_empty());
        assert_eq!(s.add(Item::WoodenPickaxe, 1), 0);
        s.slots[1].as_mut().unwrap().wear = 59;
        assert!(matches!(
            s.mine(&mut w, Some(CELL), true, 1, 100),
            Mining::Failed(_)
        ));
        assert_eq!(s.slots[1].unwrap().wear, 59);
        assert!(w.solid(CELL));
        assert!(s.drops.is_empty());
    }
    let (mut w, s) = placed(Item::Log);
    assert!(!admitted(&w, CELL, true));
    // Legacy surface without ore-geology still has its former no-drop route.
    assert!(!admitted(&w, [0, 0, 2], false));
    assert!(w.place([0, 1, 2], Material::Dirt));
    assert!(!admitted(&w, [0, 1, 2], false));
    assert_eq!(s.count(Item::Log), 0);
}
