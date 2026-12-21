//! Offline exercised rule: a single host can carry one instrument, never lose it on legacy storage.
use super::*;

const FIXTURE_TABLE: &str = "minecraft:atomic_reference/ordinary_horn";
const TEST_OPTIONS: [&str; 4] = [
    "minecraft:test_a",
    "minecraft:test_b",
    "minecraft:test_c",
    "minecraft:test_d",
];

fn fixture() -> serde_json::Value {
    serde_json::json!({"schema":1,"target":"26.3","provenance":"synthetic instrument test",
        "items":["minecraft:goat_horn","minecraft:stick"], "item_tags":{}, "enchantment_tags":{},
        "instrument_ids":TEST_OPTIONS,"recipes":{},"loot":{(FIXTURE_TABLE):{"context":"container",
        "functions":[],"random_sequence":null,"pools":[{
        "rolls":{"op":"constant","value":1},"bonus_rolls":{"op":"constant","value":0},"conditions":[],
        "functions":[{"op":"select_instrument","options":TEST_OPTIONS,"conditions":[]}],"entries":[{
        "kind":"item","item":"minecraft:goat_horn","weight":1,"quality":0,"conditions":[],"functions":[]}]}]}}})
}

fn p(x: &mut serde_json::Value) -> &mut serde_json::Value {
    &mut x["loot"][FIXTURE_TABLE]["pools"][0]
}
fn read(value: &serde_json::Value) -> Check<RuleSet> {
    RuleSet::parse(value.to_string().as_bytes())
}

#[test]
fn roll_returns_one_typed_horn_and_legacy_crate_refuses_without_mutation() {
    let r = read(&fixture()).unwrap();
    let ctx = LootContext::empty(ContextKind::Container);
    let tested = (0..256)
        .map(|seed| {
            let values = r.roll(FIXTURE_TABLE, &ctx, seed).unwrap();
            let [v] = values.as_slice() else {
                panic!("one horn expected")
            };
            assert_eq!((v.item.as_str(), v.count), ("minecraft:goat_horn", 1));
            assert!(!v.is_plain());
            assert_eq!(r.roll(FIXTURE_TABLE, &ctx, seed).unwrap(), values);
            v.instrument.as_ref().unwrap().id.clone()
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(tested, TEST_OPTIONS.into_iter().map(String::from).collect());
    let mut before = LootCrate::sealed(String::from(FIXTURE_TABLE), 23);
    assert!(
        before
            .open(&r, &ctx, |_| Some(1))
            .unwrap_err()
            .contains("component-bearing")
    );
    assert!(!before.generated() && before.slots().is_none());
}

#[test]
fn reject_wrong_ids_scope_host_and_stack_before_lossy_storage() {
    let mut x = fixture();
    x["instrument_ids"] = serde_json::json!([TEST_OPTIONS[0], TEST_OPTIONS[0]]);
    assert!(read(&x).unwrap_err().contains("instrument"));
    for invalid in [
        serde_json::json!([]),
        serde_json::json!([TEST_OPTIONS[0], TEST_OPTIONS[0]]),
        serde_json::json!(["minecraft:unknown"]),
    ] {
        let mut x = fixture();
        p(&mut x)["functions"][0]["options"] = invalid;
        assert!(read(&x).unwrap_err().contains("instrument"));
    }
    let mut x = fixture();
    x["loot"][FIXTURE_TABLE]["context"] = serde_json::json!("fishing");
    assert!(read(&x).unwrap_err().contains("instrument"));
    let ctx = LootContext::empty(ContextKind::Container);
    let mut x = fixture();
    p(&mut x)["entries"][0]["item"] = serde_json::json!("minecraft:stick");
    assert!(
        read(&x)
            .unwrap()
            .roll(FIXTURE_TABLE, &ctx, 0)
            .unwrap_err()
            .contains("instrument")
    );
    let count = serde_json::json!({"op":"set_count","count":{"op":"constant","value":2},"add":false,"conditions":[]});
    for pos in 0..=1 {
        let mut x = fixture();
        p(&mut x)["functions"]
            .as_array_mut()
            .unwrap()
            .insert(pos, count.clone());
        assert!(
            read(&x)
                .unwrap()
                .roll(FIXTURE_TABLE, &ctx, 0)
                .unwrap_err()
                .contains("stack")
        );
    }
    let mut x = fixture();
    let action = p(&mut x)["functions"][0].clone();
    p(&mut x)["functions"].as_array_mut().unwrap().push(action);
    assert!(read(&x).unwrap().roll(FIXTURE_TABLE, &ctx, 0).is_err());
}

#[test]
fn exact_private_one_pool_when_supplied() {
    let Some(path) = std::env::var_os("ATOMIC_TEST_INSTRUMENT") else {
        eprintln!("No ATOMIC_TEST_INSTRUMENT: external exact reference check not exercised");
        return;
    };
    let r = RuleSet::load_path(std::path::Path::new(&path)).unwrap();
    assert_eq!(r.counts(), (0, 1));
    let ctx = LootContext::empty(ContextKind::Container);
    assert!(
        r.roll("minecraft:chests/pillager_outpost", &ctx, 0)
            .is_err()
    );
    let mut choices = BTreeSet::new();
    let mut empty = 0;
    for seed in 0..512 {
        let values = r.roll(FIXTURE_TABLE, &ctx, seed).unwrap();
        match values.as_slice() {
            [] => empty += 1,
            [v] => {
                assert_eq!((v.item.as_str(), v.count), ("minecraft:goat_horn", 1));
                choices.insert(v.instrument.as_ref().unwrap().id.clone());
            }
            _ => panic!("only 0 or 1 output allowed for this pool"),
        }
    }
    assert!(empty > 0);
    assert_eq!(choices.len(), 4);
    let p = &r.loot[FIXTURE_TABLE].pools[0];
    let [Action::SelectInstrument { options, .. }] = p.functions.as_slice() else {
        panic!("one pool instrument selection")
    };
    assert_eq!(choices, options.iter().cloned().collect());
    assert_eq!(r.instrument_ids.len(), 8);
}

#[test]
fn false_condition_leaves_plain_horn_and_later_component_is_not_silently_emitted() {
    let ctx = LootContext::empty(ContextKind::Container);
    let mut packet = fixture();
    p(&mut packet)["functions"][0]["conditions"] =
        serde_json::json!([{"op":"random_chance","chance":{"op":"constant","value":0}}]);
    let rules = read(&packet).unwrap();
    let v = rules.roll(FIXTURE_TABLE, &ctx, 96).unwrap();
    assert!(v[0].is_plain() && v[0].instrument.is_none());
    let mut c = LootCrate::sealed(String::from(FIXTURE_TABLE), 96);
    c.open(&rules, &ctx, |_| Some(1)).unwrap();
    assert_eq!(c.slots().unwrap().iter().flatten().count(), 1);

    let mut packet = fixture();
    p(&mut packet)["functions"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"op":"set_potion","potion":"minecraft:water","conditions":[]}));
    let r = read(&packet).unwrap();
    assert!(
        r.roll(FIXTURE_TABLE, &ctx, 96)
            .unwrap_err()
            .contains("rich item")
    );
}

#[test]
fn the_weighted_entry_draw_precedes_one_instrument_draw() {
    let mut packet = fixture();
    p(&mut packet)["entries"].as_array_mut().unwrap().insert(
        0,
        serde_json::json!({"kind":"empty","conditions":[],"functions":[],"quality":0,"weight":2}),
    );
    let rules = read(&packet).unwrap();
    let ctx = LootContext::empty(ContextKind::Container);
    for seed in 0..256 {
        let mut dice = Random(seed);
        let expected = if dice.below(3) == 2 {
            Some(TEST_OPTIONS[dice.below(4) as usize])
        } else {
            None
        };
        let observed = rules.roll(FIXTURE_TABLE, &ctx, seed).unwrap();
        assert_eq!(
            observed.len(),
            usize::from(expected.is_some()),
            "seed {seed}"
        );
        assert_eq!(
            observed
                .first()
                .map(|p| p.instrument.as_ref().unwrap().id.as_str()),
            expected,
            "seed {seed}"
        );
    }
}
