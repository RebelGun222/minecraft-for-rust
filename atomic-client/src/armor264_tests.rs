//! Gear contract and actual inventory hit regions. Seeded ingredients in the
//! all-recipes matrix are controlled fixtures; the separate route earns its materials.
use super::{BodySlot, points};
use crate::{
    catalog::{Item, Station, catalog},
    normal_crafting::{Crafting, Mouse, Slot},
    normal_inventory_view::NormalLayout,
    survival::{Stack, Survival},
};

fn physical_click(e: &mut Crafting, slot: Slot, button: Mouse) -> Result<(), String> {
    let view = NormalLayout::new(960., 600., e.side(), e.armor_active);
    let rect = view
        .slots()
        .into_iter()
        .find(|(s, _)| *s == slot)
        .unwrap()
        .1;
    e.click(view.target(rect.center()).unwrap(), button)
}
fn physical_shift(e: &mut Crafting, slot: Slot) -> Result<(), String> {
    let view = NormalLayout::new(960., 600., e.side(), e.armor_active);
    let rect = view
        .slots()
        .into_iter()
        .find(|(s, _)| *s == slot)
        .unwrap()
        .1;
    e.quick_move(view.target(rect.center()).unwrap())
}
#[test]
fn sixteen_exact_recipes_reach_only_their_real_equipment_slots_and_pips() {
    let (_, mut s) = Survival::for_exploration(2).unwrap();
    for (tier, material, durability, defense) in [
        (
            "copper",
            Item::Named("minecraft:copper_ingot"),
            [121, 176, 165, 143],
            [2, 4, 3, 1],
        ),
        ("iron", Item::IronIngot, [165, 240, 225, 195], [2, 6, 5, 2]),
        (
            "golden",
            Item::Named("minecraft:gold_ingot"),
            [77, 112, 105, 91],
            [2, 5, 3, 1],
        ),
        (
            "diamond",
            Item::Named("minecraft:diamond"),
            [363, 528, 495, 429],
            [3, 8, 6, 3],
        ),
    ] {
        for (index, (name, grid, tag)) in [
            ("helmet", &[0, 1, 2, 3, 5][..], "minecraft:head_armor"),
            (
                "chestplate",
                &[0, 2, 3, 4, 5, 6, 7, 8][..],
                "minecraft:chest_armor",
            ),
            (
                "leggings",
                &[0, 1, 2, 3, 5, 6, 8][..],
                "minecraft:leg_armor",
            ),
            ("boots", &[0, 2, 3, 5][..], "minecraft:foot_armor"),
        ]
        .into_iter()
        .enumerate()
        {
            let key = format!("minecraft:{tier}_{name}");
            let id = catalog().item_from_java(&key).unwrap();
            assert_eq!(
                crate::registry264::registry().in_item_tag(tag, &key),
                Some(true)
            );
            assert_eq!(catalog().item(id).durability, durability[index]);
            let target = BodySlot::ALL[index];
            let pattern = Stack {
                item: id,
                count: 1,
                wear: 0,
            };
            assert_eq!(s.add(material, grid.len() as u8), 0);
            let mut craft = Crafting::new(&s, Station::Workbench);
            assert!(!craft.armor_active);
            assert!(craft.click(Slot::Armor(target), Mouse::Left).is_err());
            physical_click(&mut craft, Slot::Hot(0), Mouse::Left).unwrap();
            for &p in grid {
                physical_click(&mut craft, Slot::Ingredient(p), Mouse::Right).unwrap();
            }
            assert_eq!(craft.preview(), Some(pattern));
            physical_click(&mut craft, Slot::Output, Mouse::Left).unwrap();
            craft.close(&mut s).unwrap();
            assert_eq!(s.count(id), 1);
            assert_eq!(points(&s.equipped), 0, "an item in the hotbar is not armor");
            let mut e = Crafting::new(&s, Station::Hands);
            physical_click(&mut e, Slot::Hot(0), Mouse::Left).unwrap();
            let wrong = Slot::Armor(BodySlot::ALL[(index + 1) % 4]);
            assert!(physical_click(&mut e, wrong, Mouse::Left).is_err());
            assert_eq!(e.cursor(), Some(pattern));
            assert_eq!(points(&e.equipped), 0);
            physical_click(&mut e, Slot::Armor(target), Mouse::Right).unwrap();
            assert_eq!(e.cursor(), None);
            e.close(&mut s).unwrap();
            assert_eq!(s.count(id), 0);
            assert_eq!(points(&s.equipped), defense[index]);
            let mut e = Crafting::new(&s, Station::Hands);
            physical_shift(&mut e, Slot::Armor(target)).unwrap();
            assert_eq!(e.bag[0], Some(pattern));
            assert_eq!(points(&e.equipped), 0);
            physical_shift(&mut e, Slot::Bag(0)).unwrap();
            assert_eq!(e.bag[0], None);
            assert_eq!(e.equipped[index], Some(pattern));
            physical_click(&mut e, Slot::Armor(target), Mouse::Left).unwrap();
            physical_click(&mut e, Slot::Hot(0), Mouse::Left).unwrap();
            e.close(&mut s).unwrap();
            assert_eq!(s.slots[0].take(), Some(pattern));
        }
    }
}
#[test]
fn full_bag_does_not_duplicate_gear_and_stale_sessions_cannot_restore_it() {
    let (_, mut s) = Survival::for_exploration(2).unwrap();
    let boots = Stack {
        item: Item::Named("minecraft:iron_boots"),
        count: 1,
        wear: 155,
    };
    let fill = Some(Stack {
        item: Item::Log,
        count: 64,
        wear: 0,
    });
    s.equipped[3] = Some(boots);
    s.slots.fill(fill);
    s.storage.fill(fill);
    let mut e = Crafting::new(&s, Station::Hands);
    physical_shift(&mut e, Slot::Armor(BodySlot::Feet)).unwrap();
    assert_eq!(e.equipped[3], Some(boots));
    physical_click(&mut e, Slot::Armor(BodySlot::Feet), Mouse::Right).unwrap();
    assert!(e.close(&mut s).is_err());
    assert_eq!(s.equipped[3], Some(boots));
    physical_click(&mut e, Slot::Armor(BodySlot::Feet), Mouse::Right).unwrap();
    e.close(&mut s).unwrap();
    let stale = Crafting::new(&s, Station::Hands);
    s.equipped[3] = None;
    assert!(stale.close(&mut s).is_err());
    assert_eq!(s.equipped[3], None);
}
#[test]
fn optional_equipment_roundtrips_wear_and_rejects_tampered_or_legacy_gear() {
    let (w, mut s) = Survival::for_exploration(2).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("armor.json");
    s.save(&w, &p).unwrap();
    let old = std::fs::read(&p).unwrap();
    let old_doc: serde_json::Value = serde_json::from_slice(&old).unwrap();
    assert!(old_doc.get("equipped").is_none());
    let (_, reopened) = Survival::open(&p).unwrap();
    reopened.save(&w, &p).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), old);
    let boots = Stack {
        item: Item::Named("minecraft:copper_boots"),
        count: 1,
        wear: 142,
    };
    s.equipped[3] = Some(boots);
    s.save(&w, &p).unwrap();
    let good = std::fs::read(&p).unwrap();
    let (w, mut s) = Survival::open(&p).unwrap();
    assert_eq!(s.equipped[3], Some(boots));
    s.save(&w, &p).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), good);
    let doc: serde_json::Value = serde_json::from_slice(&good).unwrap();
    for (slot, id, n, wear) in [
        (0, "minecraft:copper_boots", 1, 0),
        (3, "minecraft:copper_boots", 2, 0),
        (3, "minecraft:copper_boots", 0, 0),
        (3, "minecraft:copper_boots", 1, 143),
        (3, "atomic:wood", 1, 0),
    ] {
        let mut bad = doc.clone();
        bad["equipped"][slot] = serde_json::json!({"item":id,"count":n,"wear":wear});
        let bytes = serde_json::to_vec(&bad).unwrap();
        std::fs::write(&p, &bytes).unwrap();
        assert!(Survival::open(&p).is_err());
        assert!(s.save(&w, &p).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), bytes);
    }
    let mut old_v17 = doc.clone();
    for field in ["vitals", "air", "life"] { old_v17.as_object_mut().unwrap().remove(field); }
    std::fs::write(&p, serde_json::to_vec(&old_v17).unwrap()).unwrap();
    assert!(Survival::open(&p).is_err());
    std::fs::write(&p, &good).unwrap();
    s.equipped[3] = None;
    s.save(&w, &p).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), old);
    let legacy = Survival::new();
    for station in [Station::Workbench, Station::Hands] {
        let mut e = Crafting::new(&legacy, station);
        assert!(!e.armor_active);
        assert!(e.quick_move(Slot::Armor(BodySlot::Feet)).is_err());
        assert!(
            NormalLayout::new(960., 600., e.side(), e.armor_active)
                .slots()
                .iter()
                .all(|(s, _)| !matches!(s, Slot::Armor(_)))
        );
    }
}
