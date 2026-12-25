//! Stable declarative coverage; an index entry is not implemented gameplay.
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Index {
    version: String,
    all: BTreeMap<String, String>,
    pending: BTreeMap<String, String>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Support {
    Grid,
    StationPlan,
    OutputComponents,
    Specialized,
}
impl Index {
    pub fn status(&self, key: &str) -> Option<(&str, Support)> {
        let kind = self.all.get(key)?.as_str();
        let support = match self.pending.get(key).map(|s| s.as_str()) {
            Some("output_components") => Support::OutputComponents,
            Some("specialized") => Support::Specialized,
            Some(_) => return None,
            None if matches!(kind, "crafting_shaped" | "crafting_shapeless") => Support::Grid,
            None => Support::StationPlan,
        };
        Some((kind, support))
    }
    pub fn counts(&self) -> [usize; 5] {
        let mut v = [self.all.len(), 0, 0, 0, 0];
        for key in self.all.keys() {
            let (_, s) = self.status(key).expect("known coverage kind");
            v[match s {
                Support::Grid => 1,
                Support::StationPlan => 2,
                Support::OutputComponents => 3,
                Support::Specialized => 4,
            }] += 1;
        }
        v
    }
}
pub fn index() -> &'static Index {
    static DATA: OnceLock<Index> = OnceLock::new();
    DATA.get_or_init(|| {
        let r: Index = serde_json::from_slice(include_bytes!("../assets/recipe-index-26.4.json"))
            .expect("embedded recipe index");
        assert_eq!(r.version, "26.4");
        assert!(r.pending.keys().all(|k| r.all.contains_key(k)));
        r
    })
}
