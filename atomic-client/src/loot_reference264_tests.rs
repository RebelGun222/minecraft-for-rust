//! Functional comparison against a separately-authored reader of the pinned, source-form
//! 26.4 loot trees and explicit Minestom state/property records. No donor assets bundled.
use super::{
    loot_program264::{PlainTool, roll},
    loot264::{HarvestEligibility::ConfirmedEligible, Outcome},
    registry264::registry,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Oracle {
    tables: usize,
    states: usize,
    empty_states: usize,
    distinct_nonempty_items: usize,
    sha256: String,
    groups: Vec<(u16, usize, String)>,
}
#[test]
fn independently_match_every_admitted_block_state_and_exact_quantity() {
    let gold: Oracle = serde_json::from_slice(include_bytes!(
        "../../tools/loot-reference264/expected.json"
    ))
    .unwrap();
    let mut groups = BTreeMap::<u16, (Sha256, usize)>::new();
    let (mut h, mut tables, mut items) = (Sha256::new(), BTreeSet::new(), BTreeSet::new());
    let (mut total, mut empty) = (0, 0);
    for id in 0..37840u16 {
        let (_, key) = registry().state_owner(id).unwrap();
        let bare = roll(id, PlainTool::BareHand, ConfirmedEligible);
        if matches!(bare, Outcome::Unsupported(_)) {
            continue;
        } // counts, groups AND digest check membership
        let actual = roll(
            id,
            PlainTool::PlainItem("minecraft:wooden_pickaxe"),
            ConfirmedEligible,
        );
        assert_eq!(
            bare, actual,
            "bare vs plain unenchanted item at {id}/{key}; eligibility preconfirmed"
        );
        let (item, n) = match actual {
            Outcome::Drop { item, count } => {
                assert!(count > 0);
                items.insert(item.clone());
                (item, count)
            }
            Outcome::NoDrop => {
                empty += 1;
                (String::from("-"), 0)
            }
            Outcome::Unsupported(reason) => panic!("{key}/{id}: {reason}"),
        };
        let row = format!("{id}\t{key}\t{item}\t{n}\n");
        h.update(row.as_bytes());
        let g = groups.entry(id / 256).or_default();
        g.0.update(row.as_bytes());
        g.1 += 1;
        tables.insert(key);
        total += 1;
    }
    assert_eq!(
        (tables.len(), total, empty, items.len()),
        (
            gold.tables,
            gold.states,
            gold.empty_states,
            gold.distinct_nonempty_items
        )
    );
    assert_eq!(groups.len(), gold.groups.len());
    for (g, n, digest) in gold.groups {
        let (h, rows) = groups.remove(&g).unwrap();
        assert_eq!(
            rows,
            n,
            "coverage mismatch for state IDs {}..{}",
            g * 256,
            u32::from(g) * 256 + 255
        );
        assert_eq!(
            format!("{:x}", h.finalize()),
            digest,
            "outcome mismatch for state IDs {}..{}",
            g * 256,
            u32::from(g) * 256 + 255
        );
    }
    assert_eq!(format!("{:x}", h.finalize()), gold.sha256);
}
