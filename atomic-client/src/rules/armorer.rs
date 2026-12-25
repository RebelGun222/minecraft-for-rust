//! Narrow factual profile for one practice container, expressed in native
//! Atomic types rather than bundling the source or a normalized full packet.
use super::{Action, Entry, EntryKind, Number, Pool, RuleSet, Table};
use crate::rules::ContextKind;
use std::{collections::BTreeMap, sync::OnceLock};

pub(crate) const TABLE: &str = "minecraft:chests/village/village_armorer";
const MIN_ROLLS: u16 = 1;
const MAX_ROLLS: u16 = 5;

// Order is preserved for comparison with the normalized reference evaluator,
// not a promise that Java's PRNG, placement or world seed agree.
const ENTRIES: [(&str, u16, u32, u16); 4] = [
    ("minecraft:iron_ingot", 64, 2, 3),
    ("minecraft:bread", 64, 4, 4),
    ("minecraft:iron_helmet", 1, 1, 1),
    ("minecraft:emerald", 64, 1, 1),
];

pub(crate) fn stack_limit(id: &str) -> Option<u16> {
    ENTRIES
        .iter()
        .find_map(|&(item, cap, _, _)| (item == id).then_some(cap))
}

fn integer(value: u16) -> Number {
    Number::Constant {
        value: value.into(),
    }
}
fn interval(min: u16, max: u16) -> Number {
    Number::Uniform {
        min: Box::new(integer(min)),
        max: Box::new(integer(max)),
    }
}

pub(crate) fn practice_rules() -> &'static RuleSet {
    static RULES: OnceLock<RuleSet> = OnceLock::new();
    RULES.get_or_init(|| {
        let pool = Pool {
            rolls: interval(MIN_ROLLS, MAX_ROLLS),
            bonus_rolls: integer(0),
            conditions: vec![],
            functions: vec![],
            entries: ENTRIES
                .iter()
                .map(|&(item, _, weight, maximum)| Entry {
                    kind: EntryKind::Item,
                    conditions: vec![],
                    functions: (maximum > 1)
                        .then(|| Action::SetCount {
                            count: interval(1, maximum),
                            add: false,
                            conditions: vec![],
                        })
                        .into_iter()
                        .collect(),
                    weight: Some(weight),
                    quality: Some(0),
                    item: Some(item.to_owned()),
                    table: None,
                    tag: None,
                    expand: None,
                    children: None,
                })
                .collect(),
        };
        let rules = RuleSet {
            occupancy_index: Default::default(),
            schema: 1,
            target: "26.3".into(),
            provenance: "atomic_armorer_practice_26.3: facts extracted from pinned mcmeta 538b2b167248c648b2198f2c0d56eced10dfc0cf; no raw table or Java code".into(),
            items: ENTRIES.iter().map(|&(id, ..)| id.to_owned()).collect(),
            item_tags: BTreeMap::new(),
            enchantment_tags: BTreeMap::new(),
            enchantment_limits: BTreeMap::new(),
            instrument_ids: Vec::new(),
            recipes: BTreeMap::new(),
            loot: BTreeMap::from([(
                TABLE.to_owned(),
                Table {
                    context: ContextKind::Container,
                    pools: vec![pool],
                    functions: vec![],
                    random_sequence: None,
                },
            )]),
        };
        rules.validate("26.3").expect("validated Atomic practice container profile");
        rules
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::LootContext;
    #[test]
    fn practice_matches_the_exact_packet_in_atomics_evaluator_when_supplied() {
        let ctx = LootContext::empty(ContextKind::Container);
        let rules = practice_rules();
        let fixture = std::env::var_os("ATOMIC_TEST_CONTAINER_RULES")
            .map(|p| RuleSet::load_path(std::path::Path::new(&p)).unwrap());
        let mut outcomes = BTreeMap::new();
        for seed in 0..1024 {
            let actual = rules.roll(TABLE, &ctx, seed).unwrap();
            assert!((1..=5).contains(&actual.len()));
            for stack in &actual {
                let (_, _, _, maximum) = ENTRIES.iter().find(|r| r.0 == stack.item).unwrap();
                assert!((1..=*maximum).contains(&stack.count));
                *outcomes.entry(stack.item.clone()).or_insert(0_u32) += 1;
            }
            if let Some(full) = &fixture {
                assert_eq!(actual, full.roll(TABLE, &ctx, seed).unwrap(), "seed {seed}");
            }
        }
        assert_eq!(outcomes.len(), 4);
        assert!(outcomes["minecraft:bread"] > outcomes["minecraft:iron_ingot"]);
        assert!(outcomes["minecraft:iron_ingot"] > outcomes["minecraft:iron_helmet"]);
    }
}
