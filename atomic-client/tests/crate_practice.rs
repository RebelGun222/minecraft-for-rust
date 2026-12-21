use atomic_client::crate_practice::{Grab, Session};
use std::{collections::BTreeMap, fs};

fn total(s: &Session) -> BTreeMap<String, u16> {
    let mut m = BTreeMap::<String, u16>::new();
    let chest = s.contents().into_iter().flatten().flatten();
    for stack in chest.chain(s.hotbar().iter().flatten()) {
        *m.entry(stack.item.clone()).or_default() += stack.count;
    }
    m
}

#[test]
fn one_then_all_transfer_and_empty_save_do_not_duplicate_or_reroll() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("crate-practice.json");
    let mut trial = Session::open(&file).unwrap();
    assert!(trial.contents().is_none());
    assert!(trial.take(0, Grab::One).is_err());
    trial.open_crate().unwrap();
    let before = total(&trial);
    assert!(
        before.values().sum::<u16>() >= 2,
        "the fixed training seed must allow separate mouse and keyboard transfers"
    );
    let first = trial
        .contents()
        .unwrap()
        .iter()
        .position(Option::is_some)
        .unwrap();
    assert_eq!(trial.take(first, Grab::One).unwrap().unwrap().count, 1);
    assert!(trial.take(27, Grab::Whole).is_err());
    assert_eq!(before, total(&trial));
    trial.save().unwrap();
    let mut reloaded = Session::open(&file).unwrap();
    assert_eq!(reloaded.hotbar(), trial.hotbar());
    assert_eq!(reloaded.contents(), trial.contents());
    for i in 0..27 {
        reloaded.take(i, Grab::Whole).unwrap();
    }
    assert_eq!(before, total(&reloaded));
    reloaded.save().unwrap();
    let mut reopened = Session::open(&file).unwrap();
    reopened.open_crate().unwrap();
    assert!(reopened.contents().unwrap().iter().all(Option::is_none));
    assert_eq!(before, total(&reopened));
}

#[test]
fn stale_and_unknown_saves_are_never_overwritten_and_other_worlds_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("crate-practice.json");
    let other = dir.path().join("mine-practice.json");
    fs::write(&other, b"sample other world bytes").unwrap();
    let mut first = Session::open(&file).unwrap();
    let mut stale = Session::open(&file).unwrap();
    first.open_crate().unwrap();
    first.save().unwrap();
    let prior = fs::read(&file).unwrap();
    assert!(stale.save().is_err());
    assert_eq!(fs::read(&file).unwrap(), prior);
    let mut corrupt = serde_json::from_slice::<serde_json::Value>(&prior).unwrap();
    corrupt["version"] = serde_json::Value::from(2);
    let invalid = serde_json::to_vec(&corrupt).unwrap();
    fs::write(&file, &invalid).unwrap();
    assert!(Session::open(&file).is_err());
    assert_eq!(fs::read(&file).unwrap(), invalid);
    assert_eq!(fs::read(&other).unwrap(), b"sample other world bytes");
}

#[test]
fn a_modified_item_quantity_is_rejected_without_rewriting() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("crate-practice.json");
    let mut trial = Session::open(&file).unwrap();
    trial.open_crate().unwrap();
    trial.save().unwrap();
    let mut d: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let slots = d["chest"]["slots"].as_array_mut().unwrap();
    let stack = slots.iter_mut().find(|i| !i.is_null()).unwrap();
    stack["count"] = serde_json::Value::from(stack["count"].as_u64().unwrap() + 1);
    let wrong = serde_json::to_vec(&d).unwrap();
    fs::write(&file, &wrong).unwrap();
    assert!(Session::open(&file).is_err());
    assert_eq!(fs::read(file).unwrap(), wrong);
}
