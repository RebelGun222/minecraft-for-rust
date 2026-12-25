use super::*;
use crate::thermal264::{Slot as TSlot, Stack as TStack};

const CELL: Cell = [3, 2, 3];
fn named(key: &str) -> Item {
    catalog().item_from_java(key).unwrap()
}
fn fixture(station: Material, with_pick: bool) -> (World, Survival, Item, Item, u16, u64) {
    let (mut w, mut s) = (World::starter(), Survival::new());
    let anchor = [3, 1, 3];
    assert!(w.place(anchor, Material::Stone));
    let station_item = match station {
        Material::Furnace => Item::Furnace,
        Material::BlastFurnace => named("minecraft:blast_furnace"),
        Material::Smoker => named("minecraft:smoker"),
        _ => panic!("thermal station"),
    };
    s.slots[0] = Some(Stack {
        item: station_item,
        count: 1,
        wear: 0,
    });
    if with_pick {
        s.slots[1] = Some(Stack {
            item: Item::StonePickaxe,
            count: 1,
            wear: 0,
        });
    }
    assert!(s.place_against(&mut w, CELL, anchor, 0));
    let (input, output, input_count, fuel_count, ticks, xp) = if station == Material::Smoker {
        ("minecraft:kelp", "minecraft:dried_kelp", 11, 3, 1000, 1)
    } else {
        (
            "minecraft:diamond_ore",
            "minecraft:diamond",
            2,
            2,
            if station == Material::Furnace {
                200
            } else {
                100
            },
            1,
        )
    };
    let f = s.thermal.get_mut(&CELL).unwrap();
    assert_eq!(
        f.insert(
            TSlot::Input,
            TStack {
                item: input.into(),
                count: input_count,
                wear: 0
            }
        )
        .unwrap(),
        0
    );
    assert_eq!(
        f.insert(
            TSlot::Fuel,
            TStack {
                item: "minecraft:coal".into(),
                count: fuel_count,
                wear: 0
            }
        )
        .unwrap(),
        0
    );
    let produced = s.tick_thermal(ticks);
    assert_eq!(produced, usize::from(input_count - 1));
    let output_count = input_count - 1;
    assert_eq!(s.thermal[&CELL].stack(TSlot::Input).unwrap().count, 1);
    assert_eq!(s.thermal[&CELL].stack(TSlot::Fuel).unwrap().count, 1);
    assert_eq!(
        s.thermal[&CELL].stack(TSlot::Output).unwrap().count,
        output_count
    );
    (w, s, named(input), named(output), output_count, xp)
}
fn get_count(s: &Survival, item: Item) -> u16 {
    s.drops
        .iter()
        .filter(|d| d.item == item)
        .map(|d| u16::from(d.count))
        .sum()
}
#[test]
fn filled_ordinary_stations_break_once_spill_save_pickup_with_and_without_tool() {
    for material in [Material::Furnace, Material::BlastFurnace, Material::Smoker] {
        for held in [
            None,
            Some("minecraft:wooden_pickaxe"),
            Some("minecraft:stone_pickaxe"),
            Some("minecraft:copper_pickaxe"),
            Some("minecraft:iron_pickaxe"),
            Some("minecraft:golden_pickaxe"),
            Some("minecraft:diamond_pickaxe"),
            Some("minecraft:netherite_pickaxe"),
        ] {
            let with_pick = held.is_some();
            let (w, mut s, input, output, output_count, xp) = fixture(material, false);
            s.slots[1] = held.map(|id| Stack {
                item: named(id),
                count: 1,
                wear: 0,
            });
            let d = tempfile::tempdir().unwrap();
            let path = d.path().join("survival.json");
            s.save(&w, &path).unwrap();
            let expected_version = if material == Material::Furnace { 9 } else { 11 };
            let version = |p: &std::path::Path| {
                serde_json::from_slice::<serde_json::Value>(&std::fs::read(p).unwrap()).unwrap()["version"].as_u64().unwrap()
            };
            assert_eq!(version(&path), expected_version);
            let (mut w, mut s) = Survival::open(&path).unwrap();
            let station_item = match material {
                Material::Furnace => Item::Furnace,
                Material::BlastFurnace => named("minecraft:blast_furnace"),
                Material::Smoker => named("minecraft:smoker"),
                _ => unreachable!(),
            };
            let key = catalog().item(station_item).java_key.as_str();
            let plan = crate::harvest264::dry_plan(key, held, 0).unwrap();
            assert_eq!(plan.can_harvest, with_pick);
            let needed = u16::try_from(plan.ticks).unwrap();
            let original = s.thermal[&CELL].clone();
            assert_eq!(
                s.mine(&mut w, Some(CELL), true, 1, needed - 1),
                Mining::Progress(needed - 1, needed)
            );
            assert_eq!(s.thermal[&CELL], original);
            assert!(s.drops.is_empty());
            assert_eq!(s.experience_total, 0);
            assert_eq!(s.mine(&mut w, Some(CELL), true, 1, 1), Mining::Broken);
            assert!(!w.solid(CELL));
            assert!(!s.thermal.contains_key(&CELL));
            assert_eq!(get_count(&s, input), 1);
            assert_eq!(get_count(&s, Item::Coal), 1);
            assert_eq!(get_count(&s, output), output_count);
            assert_eq!(get_count(&s, station_item), u16::from(with_pick));
            assert_eq!(s.experience_total, xp);
            if with_pick {
                assert_eq!(s.slots[1].unwrap().wear, 1);
            }
            let expected_version = if material == Material::Furnace
                && held
                    .map(named)
                    .is_some_and(|item| matches!(item, Item::Named(_)))
            {
                10
            } else {
                expected_version
            };
            let drops = s.drops.clone();
            assert_eq!(s.mine(&mut w, Some(CELL), true, 1, u16::MAX), Mining::Idle);
            assert_eq!(s.drops, drops);
            assert_eq!(s.tick_thermal(400), 0);
            s.save(&w, &path).unwrap();
            assert_eq!(version(&path), expected_version);
            let (w, mut s) = Survival::open(&path).unwrap();
            assert_eq!(s.drops, drops);
            assert_eq!(s.experience_total, xp);
            assert_eq!(
                s.pickup(CELL.map(|x| x as f32 + 0.5), 10),
                output_count + 2 + u16::from(with_pick)
            );
            assert_eq!(
                (s.count(input), s.count(Item::Coal), s.count(output)),
                (1, 1, output_count)
            );
            assert_eq!(s.count(station_item), u16::from(with_pick));
            assert!(s.drops.is_empty());
            s.save(&w, &path).unwrap();
            assert_eq!(version(&path), expected_version);
            let (w, s) = Survival::open(&path).unwrap();
            assert!(!w.solid(CELL));
            assert!(!s.thermal.contains_key(&CELL));
            assert!(s.drops.is_empty());
            assert_eq!(s.experience_total, xp);
            assert_eq!(s.count(output), output_count);
        }
    }
}

#[test]
fn filled_station_capacity_and_xp_overflow_fail_closed() {
    let (mut w, mut s, _, _, _, _) = fixture(Material::BlastFurnace, true);
    let original = s.thermal[&CELL].clone();
    s.drops.resize(
        MAX_DROPS - 2,
        Drop {
            cell: [0, 1, 0],
            item: Item::Stick,
            count: 1,
            age: 0,
        },
    );
    let original_drops = s.drops.clone();
    assert!(matches!(
        s.mine(&mut w, Some(CELL), true, 1, u16::MAX),
        Mining::Progress(_, _) | Mining::Failed(_)
    ));
    assert_eq!(w.material(CELL), Some(Material::BlastFurnace));
    assert_eq!(s.thermal[&CELL], original);
    assert_eq!(s.drops, original_drops);
    assert_eq!(s.slots[1].unwrap().wear, 0);
    assert_eq!(s.experience_total, 0);
    s.drops.clear();
    s.experience_total = u64::MAX;
    assert!(matches!(
        s.mine(&mut w, Some(CELL), true, 1, u16::MAX),
        Mining::Failed(_)
    ));
    assert_eq!(w.material(CELL), Some(Material::BlastFurnace));
    assert_eq!(s.thermal[&CELL], original);
    assert!(s.drops.is_empty());
    assert_eq!(s.slots[1].unwrap().wear, 0);
    assert_eq!(s.experience_total, u64::MAX);
    s.experience_total = 0;
    assert_eq!(
        s.mine(&mut w, Some(CELL), true, 1, u16::MAX),
        Mining::Broken
    );
    assert_eq!(s.experience_total, 1);
}

#[test]
fn empty_output_keeps_accrued_tally_until_break_no_double_payment() {
    let (mut w, mut s, _, _, _, _) = fixture(Material::Furnace, true);
    let f = s.thermal.get_mut(&CELL).unwrap();
    assert_eq!(
        f.take_automation(TSlot::Output, 1).unwrap().unwrap().count,
        1
    );
    assert!(f.stack(TSlot::Output).is_none());
    assert_eq!(s.experience_total, 0);
    assert_eq!(
        s.mine(&mut w, Some(CELL), true, 1, u16::MAX),
        Mining::Broken
    );
    assert_eq!(s.experience_total, 1);
    assert_eq!(get_count(&s, named("minecraft:diamond")), 0);
    assert_eq!(s.mine(&mut w, Some(CELL), true, 1, u16::MAX), Mining::Idle);
    assert_eq!(s.experience_total, 1);
}

#[test]
fn worn_content_is_not_silently_discarded_or_repaired_by_breaking() {
    let (mut w, mut s, _, _, _, _) = fixture(Material::Furnace, true);
    let f = s.thermal.get_mut(&CELL).unwrap();
    f.take_automation(TSlot::Input, 64).unwrap();
    assert_eq!(
        f.insert(
            TSlot::Input,
            TStack {
                item: "minecraft:iron_pickaxe".into(),
                count: 1,
                wear: 17
            }
        )
        .unwrap(),
        0
    );
    let original = f.clone();
    assert!(matches!(
        s.mine(&mut w, Some(CELL), true, 1, u16::MAX),
        Mining::Failed(_)
    ));
    assert_eq!(s.thermal[&CELL], original);
    assert_eq!(w.material(CELL), Some(Material::Furnace));
    assert!(s.drops.is_empty());
    assert_eq!(s.experience_total, 0);
    assert_eq!(s.slots[1].unwrap().wear, 0);
}

#[test]
fn practice_only_compacted_fuel_is_preserved_in_ordinary_thermal_snapshot() {
    let (mut w, mut s, _, _, _, _) = fixture(Material::Furnace, true);
    let f = s.thermal.get_mut(&CELL).unwrap();
    f.take_automation(TSlot::Fuel, 64).unwrap();
    assert_eq!(
        f.insert(
            TSlot::Fuel,
            TStack {
                item: "minecraft:coal_block".into(),
                count: 1,
                wear: 0
            }
        )
        .unwrap(),
        0
    );
    let original = f.clone();
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("survival.json");
    s.save(&w, &path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(matches!(
        s.mine(&mut w, Some(CELL), true, 1, u16::MAX),
        Mining::Failed(_)
    ));
    assert_eq!(w.material(CELL), Some(Material::Furnace));
    assert_eq!(s.thermal[&CELL], original);
    assert!(s.drops.is_empty());
    assert_eq!(s.experience_total, 0);
    assert_eq!(s.slots[1].unwrap().wear, 0);
    s.save(&w, &path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[test]
fn unknown_name_or_component_cannot_enter_ordinary_thermal_save_or_be_overwritten() {
    for material in [Material::Furnace,Material::BlastFurnace,Material::Smoker] {
        let (w,s,_,_,_,_)=fixture(material,true);
        let d=tempfile::tempdir().unwrap();
        let path=d.path().join("survival.json");
        s.save(&w,&path).unwrap();
        let original=std::fs::read(&path).unwrap();
        for field in ["thermal-name","input-name","input-components","held-components","world-name","wrong-companion","missing-companion"] {
            let mut raw:serde_json::Value=serde_json::from_slice(&original).unwrap();
            match field{
                "thermal-name"=>raw["thermal"][0][1]["custom_name"]=serde_json::json!("Unknown"),
                "input-name"=>raw["thermal"][0][1]["input"]["custom_name"]=serde_json::json!("Unknown"),
                "input-components"=>raw["thermal"][0][1]["input"]["components"]=serde_json::json!({"minecraft:custom_name":"Unknown"}),
                "held-components"=>raw["slots"][1]["components"]=serde_json::json!({"minecraft:custom_name":"Unknown"}),
                "world-name"=>raw["world"]["custom_name"]=serde_json::json!("Unknown"),
                "wrong-companion"=>raw["thermal"][0][1]["station"]=serde_json::json!(if material==Material::Furnace{"smoker"}else{"furnace"}),
                "missing-companion"=>raw["thermal"]=serde_json::json!([]),
                _=>unreachable!(),
            }
            let bytes=serde_json::to_vec(&raw).unwrap();
            std::fs::write(&path,&bytes).unwrap();
            assert!(Survival::open(&path).is_err(),"{material:?}/{field}");
            assert!(s.save(&w,&path).is_err(),"{material:?}/{field}");
            assert_eq!(std::fs::read(&path).unwrap(),bytes);
        }
        std::fs::write(&path,&original).unwrap();
        let (w,s)=Survival::open(&path).unwrap();
        assert!(w.solid(CELL));
        assert!(s.thermal[&CELL].has_items());
        assert_eq!(s.experience_total,0);
        assert_eq!(std::fs::read(&path).unwrap(),original);
    }
}

#[test]
fn missing_or_wrong_thermal_host_cannot_break_or_spill_even_without_tool() {
    for wrong in [false,true]{
        let (mut w,mut s,_,_,_,_)=fixture(Material::Furnace,false);
        if wrong{s.thermal.insert(CELL,Thermal::new(ThermalStation::Smoker));}
        else{s.thermal.remove(&CELL);}
        let before=s.thermal.get(&CELL).cloned();
        assert!(matches!(s.mine(&mut w,Some(CELL),true,1,u16::MAX),Mining::Failed(_)));
        assert!(w.solid(CELL));
        assert_eq!(s.thermal.get(&CELL),before.as_ref());
        assert!(s.drops.is_empty());
        assert_eq!(s.experience_total,0);
    }
}

#[test]
fn wrong_family_spills_contents_once_without_dropping_the_station() {
    for station in [Material::Furnace, Material::BlastFurnace, Material::Smoker] {
        let (mut w, mut s, input, output, count, xp) = fixture(station, false);
        s.slots[1] = Some(Stack { item: named("minecraft:iron_shovel"), count: 1, wear: 0 });
        let rng = s.stochastic_ore_rng;
        assert_eq!(s.mine(&mut w, Some(CELL), true, 1, u16::MAX), Mining::Broken);
        assert_eq!(s.drops.len(), usize::from(count) + 2);
        assert_eq!(get_count(&s, input), 1);
        assert_eq!(get_count(&s, Item::Coal), 1);
        assert_eq!(get_count(&s, output), count);
        assert_eq!(s.slots[1].unwrap().wear, 1);
        assert_eq!(s.experience_total, xp);
        assert_eq!(s.stochastic_ore_rng, rng);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("spill.json");
        s.save(&w, &path).unwrap();
        let (mut w, mut restored) = Survival::open(&path).unwrap();
        assert!(!w.solid(CELL) && !restored.thermal.contains_key(&CELL));
        assert_eq!(restored.mine(&mut w, Some(CELL), true, 1, u16::MAX), Mining::Idle);
        assert_eq!(restored.slots, s.slots);
        assert_eq!(restored.drops, s.drops);
        assert_eq!(restored.experience_total, xp);
    }
}
