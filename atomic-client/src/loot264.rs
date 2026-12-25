//! 26.4 loot structural audit and strictly admitted ordinary block-drop plans.
//! Data-defined support does not mean every corresponding block is available
//! in the world. The caller must enforce harvest/tool eligibility, player
//! context and successful removal of block; there is no explosion context.
use crate::registry264::registry;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    SelfOne,
    SlabState,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub context: String,
    pub sha256: String,
    pub pools: usize,
    pub entry_types: BTreeMap<String, usize>,
    pub conditions: BTreeMap<String, usize>,
    pub modifiers: BTreeMap<String, usize>,
    /// All nested raw "type" fields, including state values and provider types.
    pub typed_nodes: BTreeMap<String, usize>,
    pub table_references: BTreeMap<String, usize>,
    pub mode: Option<Mode>,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Group {
    pub mcmeta: usize,
    pub minestom: usize,
    pub common: usize,
    pub exact: usize,
    pub missing_minestom: Vec<String>,
    pub additional_minestom: Vec<String>,
    pub first_divergence: Option<serde_json::Value>,
    pub admitted: BTreeMap<String, usize>,
}

#[derive(Debug, Deserialize)]
pub struct Index {
    version: String,
    pub reference: String,
    pub minestom_sha256: String,
    pub groups: BTreeMap<String, Group>,
    pub uncompared_mcmeta_groups: BTreeMap<String, usize>,
    tables: BTreeMap<String, Table>,
}

impl Index {
    pub fn table(&self, canonical_key: &str) -> Option<&Table> {
        self.tables.get(canonical_key)
    }
    pub fn counts(&self) -> [usize; 4] {
        let one = self
            .tables
            .values()
            .filter(|t| t.mode == Some(Mode::SelfOne))
            .count();
        let slab = self
            .tables
            .values()
            .filter(|t| t.mode == Some(Mode::SlabState))
            .count();
        [self.tables.len(), one, slab, self.tables.len() - one - slab]
    }
}

static FULL_AUDIT: OnceLock<Index> = OnceLock::new();
/// Read-only observation of the optional detailed provenance report. Does not initialize it.
#[doc(hidden)]
pub fn full_audit_loaded() -> bool {
    FULL_AUDIT.get().is_some()
}

pub fn index() -> &'static Index {
    FULL_AUDIT.get_or_init(|| {
        let d: Index = serde_json::from_slice(include_bytes!("../assets/loot-index-26.4.json"))
            .expect("pinned loot index");
        assert_eq!(d.version, "26.4");
        assert_eq!(d.reference, "7161196877ca83314bf2ebf209f4def73fe0456f");
        assert_eq!(d.counts(), [1420, 723, 106, 591]);
        for (k, t) in &d.tables {
            assert_eq!(t.mode.is_some(), t.reason.is_none());
            assert!(t.sha256.len() == 64 && t.sha256.bytes().all(|c| c.is_ascii_hexdigit()));
            if t.mode.is_some() {
                let key = format!(
                    "minecraft:{}",
                    k.strip_prefix("minecraft:blocks/")
                        .expect("ordinary block context")
                );
                assert!(
                    registry().item(&key).is_some() && registry().default_state(&key).is_some()
                );
                assert_eq!(t.context, "minecraft:block");
            }
        }
        d
    })
}

/// The host must determine the vanilla harvest result, including tool tier.
/// A caller without verified harvest/tool support must pass Unknown, not true.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarvestEligibility {
    ConfirmedEligible,
    ConfirmedIneligible,
    Unknown,
}

/// Not a block-break action; no inventory or world is modified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Drop { item: String, count: u16 },
    NoDrop,
    Unsupported(String),
}

const MODES: &[u8; 1312] = include_bytes!("../assets/loot-modes-26.4.txt");
/// Same source projection as `ordinary_player_drop`; the full report is diagnostic only.
/// The final byte is a line ending, not a 1,312th block.
pub(crate) fn admitted_block_mode(number: usize) -> Option<Mode> {
    match MODES.get(number) {
        Some(b'S') => Some(Mode::SelfOne),
        Some(b'L') => Some(Mode::SlabState),
        _ => None,
    }
}

/// Resolves the exact ordinary, non-explosion player break plan of a registry
/// state. The API does not handle custom block entities, datapack overrides,
/// arbitrary enchantments, luck, or non-player contexts. Unknown/unadmitted
/// rows never result in a guessed item or a silent zero drop.
pub fn ordinary_player_drop(state_id: u16, eligibility: HarvestEligibility) -> Outcome {
    let Some((number, key)) = registry().state_owner(state_id) else {
        return Outcome::Unsupported("unknown 26.4 state".into());
    };
    let mode = match admitted_block_mode(number) {
        Some(mode) => mode,
        None if MODES.get(number) == Some(&b'-') => {
            return Outcome::Unsupported(format!("no compared table for {key}"));
        }
        _ => {
            // Decode full audit information only for an explicitly unsupported table.
            let table = key
                .strip_prefix("minecraft:")
                .and_then(|k| index().table(&format!("minecraft:blocks/{k}")));
            return Outcome::Unsupported(
                table
                    .and_then(|t| t.reason.as_deref())
                    .unwrap_or("unadmitted table")
                    .into(),
            );
        }
    };
    match eligibility {
        HarvestEligibility::Unknown => {
            return Outcome::Unsupported("harvest/tool eligibility is unknown".into());
        }
        HarvestEligibility::ConfirmedIneligible => return Outcome::NoDrop,
        HarvestEligibility::ConfirmedEligible => {}
    }
    let count = match mode {
        Mode::SelfOne => 1,
        Mode::SlabState => match registry().known_state_property(number, state_id, "type") {
            Some("top" | "bottom") => 1,
            Some("double") => 2,
            _ => return Outcome::Unsupported("unrecognized slab state".into()),
        },
    };
    Outcome::Drop {
        item: key.to_owned(),
        count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use HarvestEligibility::*;
    fn state(key: &str) -> u16 {
        registry()
            .default_state(&format!("minecraft:{key}"))
            .unwrap()
    }
    fn expected(key: &str, count: u16) -> Outcome {
        Outcome::Drop {
            item: format!("minecraft:{key}"),
            count,
        }
    }
    #[test]
    fn exact_group_crosscheck_and_unsupported_boundaries() {
        let d = index();
        for (g, count) in [
            ("blocks", 1226),
            ("entities", 110),
            ("chests", 58),
            ("gameplay", 26),
        ] {
            let group = &d.groups[g];
            assert_eq!(
                [group.mcmeta, group.minestom, group.common, group.exact],
                [count; 4]
            );
            assert!(
                group.first_divergence.is_none()
                    && group.missing_minestom.is_empty()
                    && group.additional_minestom.is_empty()
            );
        }
        assert_eq!(d.uncompared_mcmeta_groups.values().sum::<usize>(), 53);
        assert_eq!(d.counts(), [1420, 723, 106, 591]);
        let first = d
            .tables
            .iter()
            .find(|(k, t)| k.starts_with("minecraft:blocks/") && t.mode.is_none())
            .unwrap();
        assert_eq!(first.0, "minecraft:blocks/acacia_door");
        assert!(first.1.conditions.contains_key("minecraft:match_block"));
        let stone = d.table("minecraft:blocks/stone").unwrap();
        assert!(
            stone
                .conditions
                .contains_key("ref:minecraft:tool/can_silk_touch")
        );
        let ore = d.table("minecraft:blocks/diamond_ore").unwrap();
        assert!(ore.modifiers.contains_key("minecraft:apply_bonus"));
        assert_eq!(
            d.table("minecraft:gameplay/fishing")
                .unwrap()
                .table_references
                .len(),
            3
        );
        for key in [
            "acacia_door",
            "stone",
            "glass",
            "diamond_ore",
            "decorated_pot",
        ] {
            assert!(matches!(
                ordinary_player_drop(state(key), ConfirmedEligible),
                Outcome::Unsupported(_)
            ));
        }
        assert!(matches!(
            ordinary_player_drop(u16::MAX, ConfirmedEligible),
            Outcome::Unsupported(_)
        ));
    }

    #[test]
    fn every_admitted_table_resolves_registry_states() {
        let d = index();
        let mut observed = [0, 0];
        let mut slabs = std::collections::BTreeSet::new();
        // Exhaustive over the actual 37,840 state registry, including waterlogged slabs.
        for id in 0..registry().counts()[2] as u16 {
            let s = registry().state_key(id).unwrap();
            let canonical = format!(
                "minecraft:blocks/{}",
                s.block_key.strip_prefix("minecraft:").unwrap()
            );
            let Some(mode) = d.table(&canonical).and_then(|t| t.mode) else {
                continue;
            };
            match mode {
                Mode::SelfOne => {
                    observed[0] += 1;
                    assert_eq!(
                        ordinary_player_drop(id, ConfirmedEligible),
                        Outcome::Drop {
                            item: s.block_key.into(),
                            count: 1
                        }
                    );
                }
                Mode::SlabState => {
                    observed[1] += 1;
                    let kind = s.properties.iter().find(|(k, _)| *k == "type").unwrap().1;
                    slabs.insert((s.block_key.to_owned(), kind));
                    assert_eq!(
                        ordinary_player_drop(id, ConfirmedEligible),
                        Outcome::Drop {
                            item: s.block_key.into(),
                            count: if kind == "double" { 2 } else { 1 }
                        }
                    );
                }
            }
            assert_eq!(
                ordinary_player_drop(id, ConfirmedIneligible),
                Outcome::NoDrop
            );
            assert!(matches!(
                ordinary_player_drop(id, Unknown),
                Outcome::Unsupported(_)
            ));
        }
        assert!(observed[0] >= 723 && observed[1] >= 318);
        assert_eq!(slabs.len(), 106 * 3);
    }

    #[test]
    fn ordinary_vs_harvest_gate_and_double_slab() {
        assert_eq!(
            ordinary_player_drop(state("oak_planks"), ConfirmedEligible),
            expected("oak_planks", 1)
        );
        assert_eq!(
            ordinary_player_drop(state("ancient_debris"), ConfirmedIneligible),
            Outcome::NoDrop
        );
        let id = registry()
            .state_id(
                "minecraft:oak_slab",
                &[("type", "double"), ("waterlogged", "false")],
            )
            .unwrap();
        assert_eq!(
            ordinary_player_drop(id, ConfirmedEligible),
            expected("oak_slab", 2)
        );
        assert_eq!(
            ordinary_player_drop(id, ConfirmedIneligible),
            Outcome::NoDrop
        );
        assert!(matches!(
            ordinary_player_drop(id, Unknown),
            Outcome::Unsupported(_)
        ));
    }
}
