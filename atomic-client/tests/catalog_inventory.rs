use atomic_client::catalog_inventory::{ItemRegistry, StableInventory, StableStack};

const SMALL: &str = r#"{
    "minecraft:cobblestone":{"stack_limit":{"status":"agreed_reference_not_measured","value":64},"max_durability":{"status":"agreed_reference_not_measured","value":null}},
    "minecraft:wooden_pickaxe":{"stack_limit":{"status":"agreed_reference_not_measured","value":1},"max_durability":{"status":"agreed_reference_not_measured","value":59}},
    "minecraft:polished_tuff":{"stack_limit":{"status":"agreed_reference_not_measured","value":64},"max_durability":{"status":"agreed_reference_not_measured","value":null}}
}"#;

fn fixture() -> ItemRegistry {
    ItemRegistry::from_facts(SMALL.as_bytes()).unwrap()
}

#[test]
fn catalogue_items_round_trip_as_names_not_numbers_and_keep_hotbar_and_bag_distinct() {
    let registry = fixture();
    let mut inv = StableInventory::default();
    let tuff = StableStack::checked(&registry, "minecraft:polished_tuff", 64, 0).unwrap();
    let pick = StableStack::checked(&registry, "minecraft:wooden_pickaxe", 1, 58).unwrap();
    inv.set(8, Some(tuff.clone()), &registry).unwrap();
    inv.set(9, Some(pick.clone()), &registry).unwrap();
    let bytes = inv.encode(&registry).unwrap();
    let shown = std::str::from_utf8(&bytes).unwrap();
    assert!(shown.contains("minecraft:polished_tuff"));
    assert!(shown.contains("minecraft:wooden_pickaxe"));
    let normalized: serde_json::Value = serde_json::from_str(SMALL).unwrap();
    let reordered = ItemRegistry::from_facts(&serde_json::to_vec(&normalized).unwrap()).unwrap();
    let reopened = StableInventory::decode(&bytes, &reordered).unwrap();
    assert_eq!(reopened, inv);
    assert_eq!(reopened.get(8), Some(&tuff));
    assert_eq!(reopened.get(9), Some(&pick));
}

#[test]
fn stack_and_bad_slot_data_fail_without_overwrite() {
    let registry = fixture();
    for (key, count, wear) in [
        ("other:polished_tuff", 1, 0),
        ("minecraft:air", 1, 0),
        ("minecraft:missing", 1, 0),
        ("minecraft:polished_tuff", 0, 0),
        ("minecraft:polished_tuff", 65, 0),
        ("minecraft:polished_tuff", 1, 1),
        ("minecraft:wooden_pickaxe", 2, 0),
        ("minecraft:wooden_pickaxe", 1, 59),
    ] {
        assert!(StableStack::checked(&registry, key, count, wear).is_err());
    }
    let mut inv = StableInventory::default();
    inv.set(
        0,
        Some(StableStack::checked(&registry, "minecraft:cobblestone", 2, 0).unwrap()),
        &registry,
    )
    .unwrap();
    let mut doc: serde_json::Value =
        serde_json::from_slice(&inv.encode(&registry).unwrap()).unwrap();
    assert!(inv.set(36, None, &registry).is_err());
    assert_eq!(inv.get(0).unwrap().count(), 2);
    doc["hotbar"][0]["count"] = 65.into();
    assert!(StableInventory::decode(&serde_json::to_vec(&doc).unwrap(), &registry).is_err());
    assert_eq!(inv.get(0).unwrap().count(), 2);
    doc["hotbar"][0]["count"] = 2.into();
    doc["target"] = "26.4".into();
    assert!(StableInventory::decode(&serde_json::to_vec(&doc).unwrap(), &registry).is_err());
}

fn sample_rule_book(
    explicit_remainder: bool,
    have_conflict: bool,
) -> atomic_client::rules::RuleSet {
    use serde_json::json;
    let mut rule = json!({
        "kind": "shaped",
        "station": "workbench",
        "shape": [[["#minecraft:local_rocks"], null, ["minecraft:polished_tuff"]]],
        "mirror": true,
        "result": {"item":"minecraft:polished_tuff", "count":4}
    });
    if explicit_remainder {
        rule["remainders"] = json!({});
    }
    let mut rules = json!({"minecraft:fixture_unknown_name":rule});
    if have_conflict {
        let mut copy = rule.clone();
        copy["result"]["count"] = 2.into();
        rules["minecraft:fixture_competing"] = copy;
    }
    atomic_client::rules::RuleSet::parse(
        &serde_json::to_vec(&json!({
            "schema":1, "target":"26.3", "provenance":"Atomic synthetic positional test",
            "items":["minecraft:cobblestone","minecraft:polished_tuff"],
            "item_tags":{"minecraft:local_rocks":["minecraft:cobblestone"]},
            "enchantment_tags":{},
            "recipes":rules,"loot":{}
        }))
        .unwrap(),
    )
    .unwrap()
}

fn stable_grid(registry: &ItemRegistry) -> [[Option<StableStack>; 3]; 3] {
    let mut grid = std::array::from_fn(|_| std::array::from_fn(|_| None));
    grid[2][2] = Some(StableStack::checked(registry, "minecraft:cobblestone", 3, 0).unwrap());
    grid[2][0] = Some(StableStack::checked(registry, "minecraft:polished_tuff", 1, 0).unwrap());
    grid
}

#[test]
fn universal_grid_reuses_tags_and_mirroring_without_an_id_allowlist() {
    use atomic_client::catalog_inventory::prepare_craft;
    let registry = fixture();
    let rules = sample_rule_book(true, false);
    let grid = stable_grid(&registry);
    assert!(
        prepare_craft(&rules, &registry, false, &grid)
            .unwrap()
            .is_none()
    );
    let plan = prepare_craft(&rules, &registry, true, &grid)
        .unwrap()
        .unwrap();
    assert_eq!(plan.recipe, "minecraft:fixture_unknown_name");
    assert_eq!(
        (plan.output.item_key(), plan.output.count()),
        ("minecraft:polished_tuff", 4)
    );
    assert_eq!(plan.remaining[2][2].as_ref().unwrap().count(), 2);
    assert!(plan.remaining[2][0].is_none());
    assert_eq!(grid[2][2].as_ref().unwrap().count(), 3);
}

#[test]
fn missing_remainders_or_competing_outcomes_do_not_become_a_successful_craft() {
    use atomic_client::catalog_inventory::prepare_craft;
    let registry = fixture();
    let grid = stable_grid(&registry);
    assert!(
        prepare_craft(&sample_rule_book(false, false), &registry, true, &grid)
            .unwrap_err()
            .contains("remainders")
    );
    assert!(
        prepare_craft(&sample_rule_book(true, true), &registry, true, &grid)
            .unwrap_err()
            .contains("competing")
    );
    assert_eq!(grid[2][2].as_ref().unwrap().count(), 3);
}
