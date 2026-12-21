use atomic_client::rules::{ContextKind, LootContext, LootCrate, RuleSet};

const TABLE: &str = r##"{
 "schema":1,"target":"26.3","provenance":"Atomic synthetic container",
 "items":["minecraft:demo_coal"],"item_tags":{},"enchantment_tags":{},"recipes":{},
 "loot":{"minecraft:chests/test":{"context":"container","random_sequence":null,"functions":[],"pools":[
  {"rolls":{"op":"constant","value":1},"bonus_rolls":{"op":"constant","value":0},"conditions":[],"functions":[],"entries":[
   {"kind":"item","item":"minecraft:demo_coal","weight":1,"quality":0,"conditions":[],"functions":[
    {"op":"set_count","count":{"op":"constant","value":29},"add":false,"conditions":[]}
   ]}
  ]}
 ]}}
}"##;

#[test]
fn first_open_is_atomic_and_seed_cannot_refill_after_consumption_or_restart() {
    let rules = RuleSet::parse(TABLE.as_bytes()).unwrap();
    let mut loot = LootCrate::sealed("minecraft:chests/test".into(), 929);
    let ctx = LootContext::empty(ContextKind::Container);
    assert!(
        loot.open(&rules, &LootContext::empty(ContextKind::Fishing), |_| Some(
            4
        ))
        .is_err()
    );
    assert!(!loot.generated());
    assert!(loot.open(&rules, &ctx, |_| Some(1)).is_err());
    assert!(!loot.generated());

    let max = |_: &str| Some(16);
    loot.open(&rules, &ctx, max).unwrap();
    assert!(loot.generated());
    assert_eq!(loot.slots().unwrap()[0].as_ref().unwrap().count, 16);
    assert_eq!(loot.slots().unwrap()[1].as_ref().unwrap().count, 13);
    let before = loot.clone();
    assert!(loot.take(0, 3, |_| false).is_err());
    assert_eq!(loot, before);
    assert_eq!(loot.take(0, 3, |_| true).unwrap().unwrap().count, 3);
    assert_eq!(loot.take(0, 13, |_| true).unwrap().unwrap().count, 13);
    assert_eq!(loot.take(1, 13, |_| true).unwrap().unwrap().count, 13);
    assert!(loot.slots().unwrap().iter().all(Option::is_none));

    let encoded = serde_json::to_string(&loot).unwrap();
    let mut restored: LootCrate = serde_json::from_str(&encoded).unwrap();
    assert!(restored.valid(&rules, max).is_ok());
    restored.open(&rules, &ctx, max).unwrap();
    assert!(restored.generated());
    assert!(restored.slots().unwrap().iter().all(Option::is_none));
}

#[test]
fn restored_unknown_and_out_of_budget_contents_are_not_admitted() {
    let rules = RuleSet::parse(TABLE.as_bytes()).unwrap();
    let mut loot = LootCrate::sealed("minecraft:chests/test".into(), 42);
    let ctx = LootContext::empty(ContextKind::Container);
    loot.open(&rules, &ctx, |_| Some(16)).unwrap();
    let mut raw = serde_json::to_value(&loot).unwrap();
    raw["slots"][0]["count"] = serde_json::json!(17);
    let rejected: LootCrate = serde_json::from_value(raw).unwrap();
    assert!(rejected.valid(&rules, |_| Some(16)).is_err());
}
