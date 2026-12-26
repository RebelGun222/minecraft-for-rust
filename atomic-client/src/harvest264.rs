//! Dry ordinary 26.4 mining plan, not a world-break action.
//! Data: pinned Minestom 26.4-rv1 + go-mclib/data 26.4 (hardness, gate,
//! ordered tool components/defaults), plus exact resolved mcmeta tag closure.
//! The numerical progress algorithm was independently compared to Azalea MIT,
//! revision 2eb043fc973200e4bc363c03a0d5c30958bc65b0,
//! azalea-entity/src/mining.rs (26.4.1 algorithm ONLY, no cross-version data).
//! The source obtains speed and drop eligibility separately from ordered
//! tool rules, divides progress by hardness and by either 30 or 100, and
//! documents the inverse rounded up as the nominal mining tick count.
//! This is an analytical comparator, not an actual Java server replay.
use crate::registry264::registry;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolSpec {
    pub family: String,
    pub tier: String,
    pub mineable: String,
    pub incorrect: String,
    pub speed: f32,
    pub max_damage: u16,
    /// Durability cost per successful non-instant break.
    pub wear: u16,
}

#[derive(Debug, Deserialize)]
struct Data {
    version: String,
    checked_blocks: usize,
    checked_tool_rules: usize,
    checked_tags: BTreeMap<String, usize>,
    blocks: BTreeMap<String, (f32, bool)>,
    tools: BTreeMap<String, ToolSpec>,
    excluded_tools: Vec<String>,
    excluded_blocks: BTreeMap<String, String>,
}

fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        let d: Data = serde_json::from_slice(include_bytes!("../assets/harvest-26.4.json"))
            .expect("pinned dry harvest facts");
        assert_eq!(d.version, "26.4");
        assert_eq!(
            (d.checked_blocks, d.blocks.len(), d.excluded_blocks.len()),
            (1311, 1108, 203)
        );
        assert_eq!(
            (d.checked_tool_rules, d.tools.len(), d.excluded_tools.len()),
            (28, 28, 10)
        );
        assert_eq!(d.checked_tags.len(), 60);
        for (k, (h, _)) in &d.blocks {
            assert!(registry().block_id(k).is_some() && h.is_finite() && *h > 0.);
        }
        for (key, t) in &d.tools {
            let item = registry().item(key).expect("known versioned tool");
            assert!(
                item.stack_size == 1
                    && item.max_damage == t.max_damage
                    && t.max_damage > 1
                    && t.wear == 1
                    && t.speed > 1.
            );
            assert!(
                d.checked_tags.contains_key(&t.mineable)
                    && d.checked_tags.contains_key(&t.incorrect)
            );
        }
        d
    })
}
pub(crate) fn is_instant_block(key:&str)->bool {
    data().excluded_blocks.get(key).is_some_and(|s|s=="instant")
}
pub fn tool(key: &str) -> Option<&'static ToolSpec> {
    data().tools.get(key)
}
/// The imported 26.4 tool-component census is exhaustive: 28 admitted and
/// 10 rejected tool defaults. All remaining known registry items have no
/// default Tool component or mining attribute, as checked by the importer.
/// This means a plain, unmodified held non-tool can use bare-hand progress.
pub(crate) fn plain_non_tool(key: &str) -> bool {
    let d = data();
    key != "minecraft:air"
        && registry().item(key).is_some()
        && !d.tools.contains_key(key)
        && !d.excluded_tools.iter().any(|k| k == key)
}
/// Counts: checked block types, admitted positive nonfluid block types,
/// admitted ordinary tier tools, excluded tool-component item types.
pub fn counts() -> [usize; 4] {
    let d = data();
    [
        d.checked_blocks,
        d.blocks.len(),
        d.tools.len(),
        d.excluded_tools.len(),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarvestPlan {
    pub hardness: f32,
    pub speed: f32,
    /// Actual matching tool rule (false even if bare hand may harvest).
    pub correct_tool: bool,
    /// Drop eligibility after applying requires-correct-tool gate.
    pub can_harvest: bool,
    /// Donor nominal dry progress inverse, rounded up in f32.
    pub ticks: u32,
    /// Work in fifths of a grounded tick, rounded once after scaling.
    pub airborne_ticks: u32,
    /// Durability cost on successful break, not current accumulated wear.
    pub wear: u16,
    pub max_damage: u16,
}

/// Only plain canonical ordinary tier tools with no extra components, and
/// bare hand. Caller must establish an ordinary player, dry block
/// state and player, neutral attribute values, no effects/enchantments or
/// overrides; unknown contextual states must not call this comparator.
/// State-specific fluid, block entity handling and loot are separate
/// systems. A returned plan never mutates world, inventory, or durability.
pub fn dry_plan(block_key: &str, held: Option<&str>, wear: u16) -> Result<HarvestPlan, String> {
    let d = data();
    let &(hardness, requires) = d.blocks.get(block_key).ok_or_else(|| {
        format!(
            "unsupported 26.4 block {block_key}: {}",
            d.excluded_blocks
                .get(block_key)
                .map_or("unknown", String::as_str)
        )
    })?;
    let (speed, correct_tool, cost, max_damage) = match held {
        None => {
            if wear != 0 {
                return Err("bare hand cannot have wear".into());
            }
            (1., false, 0, 0)
        }
        Some(key) => {
            let t = tool(key).ok_or_else(|| format!("unsupported 26.4 tool {key}"))?;
            if wear >= t.max_damage {
                return Err("invalid or already broken tool".into());
            }
            let mineable = registry()
                .in_block_tag(&t.mineable, block_key)
                .ok_or("missing mining family tag")?;
            let incorrect = registry()
                .in_block_tag(&t.incorrect, block_key)
                .ok_or("missing incorrect tier tag")?;
            // An incorrect-tier rule says only "not correct for drops"; it
            // does not override the speed from the later matching rule.
            (
                if mineable { t.speed } else { 1. },
                mineable && !incorrect,
                t.wear,
                t.max_damage,
            )
        }
    };
    let can_harvest = !requires || correct_tool;
    let divisor = if can_harvest { 30. } else { 100. };
    let progress = (speed / hardness) / divisor;
    if !progress.is_finite() || progress <= 0. || progress >= 1. {
        return Err("unsupported zero or instant mining progress".into());
    }
    // Keep the original f32 inverse, including its near-integer edges.
    // Widen before scaling so ceil(airborne_ticks / 5) still equals ticks.
    let duration = f64::from(1. / progress);
    let airborne_ticks = (duration * 5.).ceil();
    if !airborne_ticks.is_finite() || airborne_ticks > f64::from(u32::MAX) {
        return Err("mining ticks overflow".into());
    }
    Ok(HarvestPlan {
        hardness,
        speed,
        correct_tool,
        can_harvest,
        ticks: duration.ceil() as u32,
        airborne_ticks: airborne_ticks as u32,
        wear: cost,
        max_damage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(block: &str, tool: Option<&str>) -> HarvestPlan {
        let key = format!("minecraft:{block}");
        let held = tool.map(|t| format!("minecraft:{t}"));
        dry_plan(&key, held.as_deref(), 0).unwrap()
    }
    #[test]
    fn exact_tiers_speed_and_wrong_tool_boundary() {
        assert_eq!(counts(), [1311, 1108, 28, 10]);
        let hand = p("oak_log", None);
        assert_eq!(
            (
                hand.hardness,
                hand.speed,
                hand.correct_tool,
                hand.can_harvest,
                hand.ticks,
                hand.wear
            ),
            (2., 1., false, true, 60, 0)
        );
        let axe = p("oak_log", Some("wooden_axe"));
        assert_eq!(
            (
                axe.speed,
                axe.correct_tool,
                axe.can_harvest,
                axe.ticks,
                axe.wear,
                axe.max_damage
            ),
            (2., true, true, 30, 1, 59)
        );
        let wrong = p("iron_ore", Some("wooden_pickaxe"));
        assert_eq!(
            (
                wrong.speed,
                wrong.correct_tool,
                wrong.can_harvest,
                wrong.ticks,
                wrong.wear
            ),
            (2., false, false, 150, 1)
        );
        let stone = p("iron_ore", Some("stone_pickaxe"));
        assert_eq!(
            (
                stone.speed,
                stone.correct_tool,
                stone.can_harvest,
                stone.ticks
            ),
            (4., true, true, 23)
        );
        let copper = p("iron_ore", Some("copper_pickaxe"));
        assert_eq!(
            (copper.speed, copper.can_harvest, copper.ticks),
            (5., true, 18)
        );
        let gold = p("iron_ore", Some("golden_pickaxe"));
        assert_eq!((gold.speed, gold.can_harvest, gold.ticks), (12., false, 25));
        assert_eq!(p("ancient_debris", Some("iron_pickaxe")).can_harvest, false);
        assert_eq!(
            p("ancient_debris", Some("diamond_pickaxe")).can_harvest,
            true
        );
        assert_eq!(p("gold_ore", Some("copper_pickaxe")).ticks, 61); // f32 inverse edge
        let wrong_family = p("iron_ore", Some("diamond_axe"));
        assert_eq!(
            (
                wrong_family.speed,
                wrong_family.can_harvest,
                wrong_family.ticks,
                wrong_family.wear
            ),
            (1., false, 300, 1)
        );
    }
    #[test]
    fn disabled_contexts_and_last_durability() {
        for key in [
            "minecraft:air",
            "minecraft:bedrock",
            "minecraft:water",
            "minecraft:conduit",
            "minecraft:unknown",
        ] {
            assert!(dry_plan(key, None, 0).is_err());
        }
        for key in [
            "minecraft:wooden_sword",
            "minecraft:shears",
            "minecraft:bow",
            "minecraft:unknown",
        ] {
            assert!(dry_plan("minecraft:stone", Some(key), 0).is_err());
        }
        let last = dry_plan("minecraft:iron_ore", Some("minecraft:stone_pickaxe"), 130).unwrap();
        assert_eq!((last.max_damage, last.wear), (131, 1));
        assert!(dry_plan("minecraft:iron_ore", Some("minecraft:stone_pickaxe"), 131).is_err());
        assert!(dry_plan("minecraft:stone", None, 1).is_err());
    }
    #[test]
    fn full_admitted_matrix_never_guesses_or_changes_tags() {
        let d = data();
        let mut supported = 0usize;
        let mut instant = 0usize;
        for (key, _) in &d.blocks {
            for held in std::iter::once(None).chain(d.tools.keys().map(|k| Some(k.as_str()))) {
                match dry_plan(key, held, 0) {
                    Ok(p) => {
                        assert!(p.ticks >= 2 && p.speed > 0.);
                        assert_eq!(p.airborne_ticks.div_ceil(5), p.ticks);
                        assert!(u16::try_from(p.airborne_ticks).is_ok());
                        supported += 1;
                    }
                    Err(e) => {
                        assert_eq!(
                            e, "unsupported zero or instant mining progress",
                            "{key} {held:?}"
                        );
                        instant += 1;
                    }
                }
            }
        }
        assert_eq!(supported + instant, 1108 * 29);
        println!("nominal sustained plans {supported}; excluded instant tool pairs {instant}");
        assert!(supported > 31000 && instant > 0);
    }
}
