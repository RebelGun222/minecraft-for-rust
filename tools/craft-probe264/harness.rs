// Dev-only oracle comparator. Fixtures are generated independently from pinned
// raw 26.4 sources; this module is never intended for production.
use super::{GridStack, GridTransaction, RuleSet};
use crate::registry264::registry;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Case {
    bench: bool,
    slots: Vec<Option<GridStack>>,
    matches: Vec<String>,
    pending: Vec<String>,
    transaction: Option<Tx>,
}
#[derive(Deserialize)]
struct Tx {
    output: GridStack,
    remaining: [[Option<GridStack>; 3]; 3],
    overflow: Vec<GridStack>,
}
#[derive(Deserialize)]
struct Fixtures {
    cases: Vec<Case>,
    padded_source_patterns: Vec<String>,
}

#[test]
fn raw_mcmeta_bounded_differential() {
    let path=std::env::var("ATOMIC_CRAFT_FIXTURES").expect("point at independently generated fixture");
    let fixtures:Fixtures=serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let rules=RuleSet::recipes264();
    let mut both=0usize;
    let mut exact_transactions=0usize;
    let mut missing=0usize;
    let mut missing_matches=0usize;
    let mut extra_matches=0usize;
    let mut other=vec![];
    let mut padding=BTreeMap::<String,usize>::new();
    let mut first=BTreeMap::<String,(bool,Vec<Option<GridStack>>)>::new();
    let mut pending_seen=BTreeSet::<String>::new();
    let mut actual_overflow=0usize;
    for case in fixtures.cases {
        let grid:[[Option<GridStack>;3];3]=std::array::from_fn(|y|std::array::from_fn(|x|case.slots[3*y+x].clone()));
        let keys=std::array::from_fn(|y|std::array::from_fn(|x|grid[y][x].as_ref().map(|s|s.item.as_str())));
        let actual=rules.matching_catalog_grids(case.bench,&keys).unwrap_or_else(|e|panic!("matching error: {e}; {:?}",case.slots));
        for id in &case.pending{
            pending_seen.insert(id.clone());
            assert!(rules.matches(id,case.bench,&keys).is_err(),"component-bearing source must remain unavailable: {id}");
        }
        let expected=case.matches.iter().map(|x|x.as_str()).collect::<Vec<_>>();
        if actual!=expected {
            let got=actual.iter().copied().collect::<BTreeSet<_>>();
            let want=expected.iter().copied().collect::<BTreeSet<_>>();
            missing_matches+=want.difference(&got).count();
            extra_matches+=got.difference(&want).count();
            for id in got.symmetric_difference(&want) {
                if fixtures.padded_source_patterns.iter().any(|k|k.as_str()==*id) {
                    *padding.entry((*id).into()).or_default()+=1;
                    first.entry((*id).into()).or_insert_with(||(case.bench,case.slots.clone()));
                } else {
                    other.push(((*id).to_owned(),case.bench,case.slots.clone()));
                }
            }
            missing+=1;
            continue;
        }
        both+=1;
        let tx=rules.catalog_transaction(case.bench,&grid,|k|registry().item(k).map(|i|u16::from(i.stack_size)));
        match expected.as_slice() {
            []=>assert_eq!(tx.unwrap(),None),
            [id]=>{
                let (got_id,got)=tx.unwrap().unwrap();
                assert_eq!(got_id,*id);
                let ex=case.transaction.unwrap();
                assert_eq!(got,GridTransaction{output:ex.output,remaining:ex.remaining,overflow:ex.overflow},"{id}; {:?}",case.slots);
                assert!(rules.matches(id,case.bench,&keys).unwrap().unwrap().is_plain());
                exact_transactions+=1;
                if !got.overflow.is_empty(){actual_overflow+=1}
            },
            _=>assert!(tx.is_err()),
        }
    }
    println!("equal matches cases {both}; differing cases {missing}; exact transactions {exact_transactions}; overflow {actual_overflow}; pending recipe witnesses {}",pending_seen.len());
    println!("padding differences {padding:?}; first witnesses {first:?}");
    println!("other differences {} first {:?}",other.len(),other.first());
    let actual=serde_json::json!({
        "equal_match_cases":both,
        "differing_cases":missing,
        "missing_matches":missing_matches,
        "extra_matches":extra_matches,
        "exact_transactions":exact_transactions,
        "overflow_transactions":actual_overflow,
        "pending_recipe_witnesses":pending_seen.len(),
        "padding_differences":padding,
        "other_differences":other.len(),
    });
    let summary=std::env::var("ATOMIC_CRAFT_SUMMARY").expect("temporary measured summary path");
    std::fs::write(summary,serde_json::to_vec_pretty(&actual).unwrap()).unwrap();
    let expected=std::env::var("ATOMIC_CRAFT_EXPECTED").expect("pinned audit summary path");
    let expected:serde_json::Value=serde_json::from_slice(&std::fs::read(expected).unwrap()).unwrap();
    assert_eq!(actual,expected["rust"],"actual release comparator differs from pinned dev baseline");
    assert!(other.is_empty(),"nonpadding discrepancies: {:?}",other.first());
    assert_eq!(pending_seen.len(),17);
    assert_eq!(both+missing,14760);
}
