use atomic_client::rules::{GridStack, RuleSet};

const SAMPLE: &str = r##"{
 "schema":1,"target":"26.3","provenance":"Atomic synthetic positional grid transaction",
 "items":["minecraft:demo_milk","minecraft:demo_bucket","minecraft:test_powder","minecraft:demo_cake"],
 "item_tags":{"minecraft:demo_powders":["minecraft:test_powder"]},"enchantment_tags":{},
 "loot":{},"recipes":{
  "minecraft:demo/cake":{"kind":"shaped","station":"hand_or_workbench","mirror":true,
    "shape":[[["minecraft:demo_milk"],["#minecraft:demo_powders"]]],
    "result":{"item":"minecraft:demo_cake","count":1},
    "remainders":{"minecraft:demo_milk":{"item":"minecraft:demo_bucket","count":1}}},
  "minecraft:demo/unknown":{"kind":"shaped","station":"hand_or_workbench","mirror":true,
    "shape":[[["minecraft:demo_milk"],["#minecraft:demo_powders"]]],
    "result":{"item":"minecraft:demo_cake","count":1}}
 }
}"##;

fn empty() -> [[Option<GridStack>; 3]; 3] {
    std::array::from_fn(|_| std::array::from_fn(|_| None))
}

fn stack(id: &str, count: u16) -> GridStack {
    GridStack {
        item: id.to_owned(),
        count,
    }
}

fn limits(id: &str) -> Option<u16> {
    (id != "minecraft:unavailable").then_some(64)
}

#[test]
fn mirrored_bench_positions_consumption_and_cell_remainders() {
    let rules = RuleSet::parse(SAMPLE.as_bytes()).unwrap();
    let mut grid = empty();
    grid[2][1] = Some(stack("minecraft:test_powder", 5));
    grid[2][2] = Some(stack("minecraft:demo_milk", 1));
    let before = grid.clone();
    let crafted = rules
        .grid_transaction("minecraft:demo/cake", true, &grid, limits)
        .unwrap()
        .unwrap();
    assert_eq!(
        crafted.remaining[2][1],
        Some(stack("minecraft:test_powder", 4))
    );
    assert_eq!(
        crafted.remaining[2][2],
        Some(stack("minecraft:demo_bucket", 1))
    );
    assert_eq!(crafted.output, stack("minecraft:demo_cake", 1));
    assert!(crafted.overflow.is_empty());
    assert_eq!(grid, before);
    assert!(
        rules
            .grid_transaction("minecraft:demo/cake", false, &grid, limits)
            .unwrap()
            .is_none()
    );
    grid[0][0] = Some(stack("minecraft:test_powder", 1));
    assert!(
        rules
            .grid_transaction("minecraft:demo/cake", true, &grid, limits)
            .unwrap()
            .is_none()
    );
}

#[test]
fn stacked_ingredient_returns_overflow_instead_of_replacing_other_ingredients() {
    let rules = RuleSet::parse(SAMPLE.as_bytes()).unwrap();
    let mut grid = empty();
    grid[0][0] = Some(stack("minecraft:demo_milk", 2));
    grid[0][1] = Some(stack("minecraft:test_powder", 1));
    let result = rules
        .grid_transaction("minecraft:demo/cake", false, &grid, limits)
        .unwrap()
        .unwrap();
    assert_eq!(
        result.remaining[0][0],
        Some(stack("minecraft:demo_milk", 1))
    );
    assert_eq!(result.remaining[0][1], None);
    assert_eq!(result.overflow, vec![stack("minecraft:demo_bucket", 1)]);
    assert!(
        rules
            .grid_transaction("minecraft:demo/unknown", false, &grid, limits)
            .is_err()
    );
    assert!(
        rules
            .grid_transaction("minecraft:demo/cake", false, &grid, |id| {
                if id == "minecraft:demo_bucket" {
                    None
                } else {
                    limits(id)
                }
            })
            .is_err()
    );
    assert_eq!(grid[0][0], Some(stack("minecraft:demo_milk", 2)));
}

#[test]
fn invalid_slot_counts_and_unknown_ids_never_build_a_partial_transition() {
    let rules = RuleSet::parse(SAMPLE.as_bytes()).unwrap();
    let mut grid = empty();
    grid[0][0] = Some(stack("minecraft:demo_milk", 65));
    grid[0][1] = Some(stack("minecraft:test_powder", 1));
    assert!(
        rules
            .grid_transaction("minecraft:demo/cake", false, &grid, limits)
            .is_err()
    );
    grid[0][0] = Some(stack("minecraft:unavailable", 1));
    assert!(
        rules
            .grid_transaction("minecraft:demo/cake", false, &grid, limits)
            .is_err()
    );
    grid[0][0] = Some(stack("minecraft:demo_milk", 0));
    assert!(
        rules
            .grid_transaction("minecraft:demo/cake", false, &grid, limits)
            .is_err()
    );
}
