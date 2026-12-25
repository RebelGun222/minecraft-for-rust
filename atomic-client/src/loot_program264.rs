//! Deterministic subset adapted from VoxelCraft MIT
//! af4618ba05e64ba59d168053767733027af32488, src/loot_data/table.rs,
//! condition.rs and function.rs (see third_party/voxel-loot).
//! The original expand/choice/emit structure is retained; stochastic
//! choices, donor world, tags and component implementations are excluded.
//! Every program is precompiled from a whole structurally verified 26.4 row.
use crate::{
    loot264::{HarvestEligibility, Outcome},
    registry264::registry,
};
use serde::Deserialize;
#[cfg(test)]
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::OnceLock};

const ASSET: &[u8] = include_bytes!("../assets/loot-programs-26.4.json");
const COMPONENT_ASSET: &[u8] = include_bytes!("../assets/loot-component-programs-26.4.json");
pub const LICENSE: &str = include_str!("../../third_party/voxel-loot/LICENSE-MIT");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    version: String,
    silk_sha256: String,
    rows: Vec<(String, String, Option<Pool>)>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ComponentAsset {
    version: String,
    rows: Vec<(String, String, Option<Pool>)>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pool {
    test: Condition,
    entry: Entry,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    test: Condition,
    kind: EntryKind,
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Condition {
    Always,
    SurvivesExplosion,
    SilkTouch,
    State { properties: Vec<(String, String)> },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum EntryKind {
    Empty,
    Item {
        item: String,
        modifiers: Vec<Modifier>,
    },
    Alternatives {
        children: Vec<Entry>,
    },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Modifier {
    ExplosionDecay,
    FortuneOreDropsPlain,
    CopyCustomName,
    SetCount { count: u16, test: Condition },
}
struct Program {
    source_sha256: String,
    pool: Option<Pool>,
}
static PROGRAMS: OnceLock<Result<BTreeMap<String, Program>, String>> = OnceLock::new();
fn programs() -> Result<&'static BTreeMap<String, Program>, String> {
    PROGRAMS
        .get_or_init(|| {
            // Embed the license notice as bytes in every build using this engine.
            std::hint::black_box(LICENSE);
            let file: Asset = serde_json::from_slice(ASSET).map_err(|e| e.to_string())?;
            if file.version != "26.4"
                || file.silk_sha256
                    != "83040d391fb384272844606e05ed7dc1e02d966e55e41c1c3ad2eb614c5f35f5"
            {
                return Err("unsupported loot program source".into());
            }
            load_rows(file.rows, 1039)
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn load_rows(
    rows: Vec<(String, String, Option<Pool>)>,
    expected: usize,
) -> Result<BTreeMap<String, Program>, String> {
    let mut out = BTreeMap::new();
    for (key, source_sha256, pool) in rows {
        if registry().block_id(&key).is_none()
            || source_sha256.len() != 64
            || !source_sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("invalid loot program identity".into());
        }
        if out
            .insert(
                key,
                Program {
                    source_sha256,
                    pool,
                },
            )
            .is_some()
        {
            return Err("duplicate loot program".into());
        }
    }
    if out.len() != expected {
        return Err("wrong compiled loot family size".into());
    }
    Ok(out)
}
static COMPONENT_PROGRAMS: OnceLock<Result<BTreeMap<String, Program>, String>> = OnceLock::new();
fn component_programs() -> Result<&'static BTreeMap<String, Program>, String> {
    COMPONENT_PROGRAMS
        .get_or_init(|| {
            let file: ComponentAsset =
                serde_json::from_slice(COMPONENT_ASSET).map_err(|e| e.to_string())?;
            if file.version != "26.4" {
                return Err("unsupported component source".into());
            }
            let out = load_rows(file.rows, 26)?;
            // Every compiled template is a state-INDEPENDENT singleton, so no
            // made-up registry state ID can accidentally be used.
            for (key, program) in &out {
                let Some(pool) = program.pool.as_ref() else {
                    return Err("empty component template".into());
                };
                if !matches!(pool.test, Condition::Always | Condition::SurvivesExplosion)
                    || !matches!(pool.entry.test, Condition::Always)
                    || !matches!(&pool.entry.kind,EntryKind::Item{item,modifiers}
                    if item==key && matches!(modifiers.as_slice(),[Modifier::CopyCustomName]))
                {
                    return Err("non-invariant component template".into());
                }
            }
            Ok(out)
        })
        .as_ref()
        .map_err(Clone::clone)
}

// A known empty hand differs from absent/unknown tool context. The caller
// constructs Plain only from Atomic's currently plain Stack schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlainTool<'a> {
    BareHand,
    PlainItem(&'a str),
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NameKnowledge {
    KnownAbsent,
    // Existing Atomic item/drop formats cannot carry a known name.
    #[allow(dead_code)]
    KnownPresent,
    Unknown,
}
struct Context {
    state: Option<u16>,
    custom_name: NameKnowledge,
    // This context is constructed only after validating a known plain Stack
    // or bare hand. No enchantment-bearing or unknown context is admitted.
    fortune_level: u8,
}

// VoxelCraft MIT function.rs Formula::OreDrops: level zero returns the
// input without invoking the generator. Kept as an explicit separate
// primitive so the no-draw property can be tested with a counted generator.
fn ore_drops_count(
    count: u16,
    fortune_level: u8,
    mut bounded: impl FnMut(u32) -> Result<u32, String>,
) -> Result<u16, String> {
    if fortune_level == 0 {
        return Ok(count);
    }
    let bound = u32::from(fortune_level) + 2;
    let draw = bounded(bound)?;
    if draw >= bound {
        return Err("ore bonus RNG outside bound".into());
    }
    let multiplier = draw.saturating_sub(1) + 1;
    count
        .checked_mul(u16::try_from(multiplier).map_err(|_| "ore bonus multiplier overflow")?)
        .ok_or("ore bonus count overflow".into())
}

impl Condition {
    fn test(&self, ctx: &Context) -> Result<bool, String> {
        Ok(match self {
            Self::Always | Self::SurvivesExplosion => true, // ordinary non-explosion only
            Self::SilkTouch => false, // independently verified predicate, only known plain tools
            Self::State { properties } => {
                let mut equal = true;
                for (p, v) in properties {
                    let id = ctx
                        .state
                        .ok_or("state-dependent test without confirmed state")?;
                    let actual = registry()
                        .state_property(id, p)
                        .ok_or("state property absent")?;
                    equal &= actual == v;
                }
                equal
            }
        })
    }
}
enum Choice<'a> {
    Empty,
    Item(&'a str, &'a [Modifier]),
}
impl Entry {
    // Adaptation of donor Entry::expand: alternatives short circuit on the
    // first successful *choice*, even if that choice is EMPTY. No RNG draw
    // for a singleton pool. None is a condition failure, not unsupported.
    fn expand(&self, ctx: &Context) -> Result<Option<Choice<'_>>, String> {
        if !self.test.test(ctx)? {
            return Ok(None);
        }
        match &self.kind {
            EntryKind::Empty => Ok(Some(Choice::Empty)),
            EntryKind::Item { item, modifiers } => Ok(Some(Choice::Item(item, modifiers))),
            EntryKind::Alternatives { children } => {
                for child in children {
                    if let Some(choice) = child.expand(ctx)? {
                        return Ok(Some(choice));
                    }
                }
                Ok(None)
            }
        }
    }
}
impl Pool {
    fn roll(&self, ctx: &Context) -> Result<Outcome, String> {
        if !self.test.test(ctx)? {
            return Ok(Outcome::NoDrop);
        }
        let Some(Choice::Item(item, modifiers)) = self.entry.expand(ctx)? else {
            return Ok(Outcome::NoDrop);
        };
        let row = registry().item(item).ok_or("unknown emitted item")?;
        let mut count = 1u16;
        // Adapted donor create/Function::apply order; ordinary non-explosion
        // leaves explosion_decay unchanged. Pure count plan, no mutation.
        for modifier in modifiers {
            match modifier {
                Modifier::ExplosionDecay => {}
                Modifier::CopyCustomName => {
                    // The donor copies only the included component, but its
                    // absent source fallback is not safe here. A known absent
                    // name is identity; present/unknown cannot be represented.
                    if ctx.custom_name != NameKnowledge::KnownAbsent {
                        return Err("custom_name unavailable or not representable".into());
                    }
                }
                Modifier::FortuneOreDropsPlain => {
                    // There is deliberately no RNG in this deterministic program.
                    // An accidental draw attempt or nonplain context fails closed.
                    if ctx.fortune_level != 0 {
                        return Err("nonplain ore bonus context".into());
                    }
                    count = ore_drops_count(count, ctx.fortune_level, |_| {
                        Err("unexpected RNG draw in deterministic ore bonus".into())
                    })?;
                }
                Modifier::SetCount { count: n, test } if test.test(ctx)? => count = *n,
                Modifier::SetCount { .. } => {}
            }
        }
        if count > u16::from(row.stack_size) {
            return Err("loot count exceeds validated item limit".into());
        }
        Ok(if count == 0 {
            Outcome::NoDrop
        } else {
            Outcome::Drop {
                item: item.to_owned(),
                count,
            }
        })
    }
}
fn validate_tool(tool: PlainTool<'_>) -> Result<(), String> {
    match tool {
        PlainTool::Unknown => Err("unknown tool context".into()),
        PlainTool::BareHand => Ok(()),
        PlainTool::PlainItem(key) if key != "minecraft:air" && registry().item(key).is_some() => {
            Ok(())
        }
        PlainTool::PlainItem(_) => Err("unknown tool item".into()),
    }
}

/// Whole deterministic block table. Unknown tool or unsupported table/eligibility
/// is never silently converted into no drop, even if harvest is ineligible.
pub(crate) fn roll(state: u16, tool: PlainTool<'_>, eligibility: HarvestEligibility) -> Outcome {
    let run = || -> Result<Outcome, String> {
        let (_, block) = registry().state_owner(state).ok_or("unknown block state")?;
        let program = programs()?
            .get(block)
            .ok_or("unsupported whole loot table")?;
        validate_tool(tool)?;
        match eligibility {
            HarvestEligibility::Unknown => return Err("unknown harvest eligibility".into()),
            HarvestEligibility::ConfirmedIneligible => return Ok(Outcome::NoDrop),
            HarvestEligibility::ConfirmedEligible => {}
        }
        if let Some(pool) = &program.pool {
            pool.roll(&Context {
                state: Some(state),
                custom_name: NameKnowledge::Unknown,
                fortune_level: 0,
            })
            .map_err(|why| format!("{}: {why}", program.source_sha256))
        } else {
            Ok(Outcome::NoDrop)
        }
    };
    run().unwrap_or_else(Outcome::Unsupported)
}
// Data-only template evaluator; the only production caller is roll_thermal.
fn component_roll(
    block: &str,
    name: NameKnowledge,
    tool: PlainTool<'_>,
    eligibility: HarvestEligibility,
) -> Outcome {
    let run = || -> Result<Outcome, String> {
        let program = component_programs()?
            .get(block)
            .ok_or("unsupported component table")?;
        validate_tool(tool)?;
        // A missing/future name is not proven absent, even if the outer
        // harvest decision would otherwise produce no station item.
        if name != NameKnowledge::KnownAbsent {
            return Err("custom_name unavailable or not representable".into());
        }
        match eligibility {
            HarvestEligibility::Unknown => return Err("unknown harvest eligibility".into()),
            HarvestEligibility::ConfirmedIneligible => return Ok(Outcome::NoDrop),
            HarvestEligibility::ConfirmedEligible => {}
        }
        program
            .pool
            .as_ref()
            .ok_or("missing component pool")?
            .roll(&Context {
                state: None,
                custom_name: name,
                fortune_level: 0,
            })
    };
    run().unwrap_or_else(Outcome::Unsupported)
}
/// The only production witness for component templates: an actual owning
/// ordinary Thermal of the matching block type with validated storage.
/// Thermal/Stack's deny_unknown_fields and closed schema prove no custom_name
/// can enter the current model. Other hosts are explicitly not admitted.
pub(crate) fn roll_thermal(
    material: crate::Material,
    thermal: Option<&crate::thermal264::Thermal>,
    tool: PlainTool<'_>,
    eligibility: HarvestEligibility,
) -> Outcome {
    let Some(station) = crate::ordinary_stations264::station(material) else {
        return Outcome::Unsupported("no admitted thermal component host".into());
    };
    let Some(thermal) = thermal else {
        return Outcome::Unsupported("missing thermal component host".into());
    };
    if thermal.station() != station || thermal.valid().is_err() {
        return Outcome::Unsupported("invalid or wrong thermal component host".into());
    }
    let Some(key) = crate::ordinary_stations264::key(material) else {
        return Outcome::Unsupported("unknown thermal identity".into());
    };
    component_roll(key, NameKnowledge::KnownAbsent, tool, eligibility)
}
/// Read-only post-commit diagnostic, deliberately no fabricated facing/state ID.
pub(crate) fn component_receipt(material: crate::Material, outcome: &Outcome) -> Option<String> {
    if std::env::var("ATOMIC_GUI_PROBE").as_deref() != Ok("1") {
        return None;
    }
    let block = crate::ordinary_stations264::key(material)?;
    let program = component_programs().ok()?.get(block)?;
    let (item, count) = match outcome {
        Outcome::Drop { item, count } => (item.as_str(), *count),
        Outcome::NoDrop => ("none", 0),
        Outcome::Unsupported(_) => return None,
    };
    Some(format!(
        "Atomic loot264 component program: {block} state=state-independent sha256={} custom_name=known-absent drop={item} count={count}",
        program.source_sha256
    ))
}

/// Diagnostic receipt from a validated outcome; callers emit only after
/// world/drop commit. The environment switch only enables the receipt, never
/// changes execution, source selection or data.
pub(crate) fn receipt(state: u16, outcome: &Outcome) -> Option<String> {
    if std::env::var("ATOMIC_GUI_PROBE").as_deref() != Ok("1") {
        return None;
    }
    let (_, block) = registry().state_owner(state)?;
    let program = programs().ok()?.get(block)?;
    let (item, count) = match outcome {
        Outcome::Drop { item, count } => (item.as_str(), *count),
        Outcome::NoDrop => ("none", 0),
        Outcome::Unsupported(_) => return None,
    };
    Some(format!(
        "Atomic loot264 program: {block} state={state} sha256={} drop={item} count={count}",
        program.source_sha256
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use HarvestEligibility::*;
    fn state(key: &str) -> u16 {
        registry().default_state(key).unwrap()
    }
    fn drop(item: &str, count: u16) -> Outcome {
        Outcome::Drop {
            item: item.into(),
            count,
        }
    }
    #[test]
    fn exact_program_provenance_and_all_old_modes_preserved() {
        let programs = programs().unwrap();
        let mut counts = [0usize; 3];
        for (key, program) in programs {
            let table = crate::loot264::index()
                .table(&format!(
                    "minecraft:blocks/{}",
                    key.strip_prefix("minecraft:").unwrap()
                ))
                .unwrap();
            assert_eq!(program.source_sha256, table.sha256);
            match table.mode {
                Some(crate::loot264::Mode::SelfOne) => counts[0] += 1,
                Some(crate::loot264::Mode::SlabState) => counts[1] += 1,
                None => counts[2] += 1,
            }
            let default = state(key);
            let out = roll(default, PlainTool::BareHand, ConfirmedEligible);
            assert!(!matches!(out, Outcome::Unsupported(_)), "{key}: {out:?}");
            if table.mode.is_some() {
                assert_eq!(
                    out,
                    crate::loot264::ordinary_player_drop(default, ConfirmedEligible),
                    "{key}"
                );
            }
        }
        // All 37,840 state IDs, not just defaults. Old plan behavior must
        // match for every supported state (including waterlogged metadata).
        let mut executed = 0;
        for id in 0..37840u16 {
            let (owner, block) = registry().state_owner(id).unwrap();
            if !programs.contains_key(block) {
                continue;
            }
            let out = roll(id, PlainTool::BareHand, ConfirmedEligible);
            assert!(
                !matches!(out, Outcome::Unsupported(_)),
                "{block}/{id}: {out:?}"
            );
            if crate::loot264::admitted_block_mode(owner).is_some() {
                assert_eq!(
                    out,
                    crate::loot264::ordinary_player_drop(id, ConfirmedEligible),
                    "{block}/{id}"
                );
            }
            executed += 1;
        }
        assert_eq!(executed, 34_431);
        assert_eq!(counts, [723, 106, 210]);
        assert_eq!(
            format!("{:x}", Sha256::digest(ASSET)),
            "69a9978523012d0b6ecc65744390ceed56c1434c44440cca4ac4136f5fd8b9ab"
        );
    }
    #[test]
    fn actual_distinct_conditions_and_negative_contexts() {
        let plain = PlainTool::PlainItem("minecraft:wooden_pickaxe");
        assert_eq!(
            roll(state("minecraft:stone"), plain, ConfirmedEligible),
            drop("minecraft:cobblestone", 1)
        );
        assert_eq!(
            roll(state("minecraft:glass"), plain, ConfirmedEligible),
            Outcome::NoDrop
        );
        assert_eq!(
            roll(
                state("minecraft:oak_log"),
                PlainTool::BareHand,
                ConfirmedEligible
            ),
            drop("minecraft:oak_log", 1)
        );
        for (kind, n) in [("bottom", 1), ("top", 1), ("double", 2)] {
            let id = registry()
                .state_id(
                    "minecraft:cobblestone_slab",
                    &[("type", kind), ("waterlogged", "false")],
                )
                .unwrap();
            assert_eq!(
                roll(id, plain, ConfirmedEligible),
                drop("minecraft:cobblestone_slab", n)
            );
            let mut context = crate::rules::LootContext::block("minecraft:cobblestone_slab");
            context.state.insert("type".into(), kind.into());
            context.tool = Some("minecraft:wooden_pickaxe".into());
            let historical = crate::rules::RuleSet::embedded_normal_survival()
                .roll("minecraft:blocks/cobblestone_slab", &context, 0)
                .unwrap();
            assert_eq!(historical.len(), 1);
            assert!(historical[0].is_plain());
            assert_eq!(historical[0].item, "minecraft:cobblestone_slab");
            assert_eq!(historical[0].count, n);
        }
        assert!(matches!(
            roll(
                state("minecraft:stone"),
                PlainTool::Unknown,
                ConfirmedIneligible
            ),
            Outcome::Unsupported(_)
        ));
        assert!(matches!(
            roll(state("minecraft:copper_ore"), plain, ConfirmedIneligible),
            Outcome::Unsupported(_)
        ));
        assert!(matches!(
            roll(state("minecraft:stone"), plain, Unknown),
            Outcome::Unsupported(_)
        ));
        assert!(matches!(
            roll(u16::MAX, plain, ConfirmedEligible),
            Outcome::Unsupported(_)
        ));
        assert_eq!(
            roll(state("minecraft:stone"), plain, ConfirmedIneligible),
            Outcome::NoDrop
        );
    }

    #[test]
    fn ore_formula_level_zero_never_calls_generator() {
        let mut calls = 0usize;
        let mut generator_state = 0x5eeda11u64;
        let initial = generator_state;
        let mut bounded = |bound: u32| {
            assert_eq!(bound, 3);
            calls += 1;
            generator_state = generator_state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1);
            Ok(2)
        };
        // Same source-derived primitive invoked by production, repeated at
        // multiple input counts. The positive-level control calls the spy
        // exactly once; the actual deterministic host never admits it.
        for n in [0, 1, 16, 64] {
            assert_eq!(ore_drops_count(n, 0, &mut bounded).unwrap(), n);
        }
        assert_eq!(calls, 0);
        assert_eq!(generator_state, initial);
        let mut calls = 0;
        let mut generator_state = initial;
        assert_eq!(
            ore_drops_count(2, 1, |bound| {
                assert_eq!(bound, 3);
                calls += 1;
                generator_state = generator_state.wrapping_add(1);
                Ok(2)
            })
            .unwrap(),
            4
        );
        assert_eq!(calls, 1);
        assert_ne!(generator_state, initial);
        let plain = PlainTool::PlainItem("minecraft:stone_pickaxe");
        for (block, item) in [
            ("minecraft:iron_ore", "minecraft:raw_iron"),
            ("minecraft:deepslate_iron_ore", "minecraft:raw_iron"),
            ("minecraft:coal_ore", "minecraft:coal"),
            ("minecraft:diamond_ore", "minecraft:diamond"),
        ] {
            assert_eq!(roll(state(block), plain, ConfirmedEligible), drop(item, 1));
            assert_eq!(
                roll(state(block), plain, ConfirmedIneligible),
                Outcome::NoDrop
            );
            assert!(matches!(
                roll(state(block), PlainTool::Unknown, ConfirmedEligible),
                Outcome::Unsupported(_)
            ));
        }
    }

    #[test]
    fn component_template_data_only_and_three_validated_hosts_are_distinct() {
        use crate::{
            Material,
            thermal264::{Station, Thermal},
        };
        let templates = component_programs().unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(COMPONENT_ASSET)),
            "d6f2d3541dddde56b3858c22432ef7b17f89ad8eaa8cef9696586237df388924"
        );
        assert_eq!(templates.len(), 26);
        let plain = PlainTool::PlainItem("minecraft:stone_pickaxe");
        for (key, program) in templates {
            let source = crate::loot264::index()
                .table(&format!(
                    "minecraft:blocks/{}",
                    key.strip_prefix("minecraft:").unwrap()
                ))
                .unwrap();
            assert_eq!(program.source_sha256, source.sha256);
            // Data-only template assertion, not a real world or block entity.
            assert_eq!(
                component_roll(key, NameKnowledge::KnownAbsent, plain, ConfirmedEligible),
                drop(key, 1)
            );
            for name in [NameKnowledge::Unknown, NameKnowledge::KnownPresent] {
                for eligibility in [ConfirmedEligible, ConfirmedIneligible] {
                    assert!(matches!(
                        component_roll(key, name, plain, eligibility),
                        Outcome::Unsupported(_)
                    ));
                }
            }
            // Never silently available in the prior 1039 plain-state route.
            assert!(matches!(
                roll(state(key), plain, ConfirmedEligible),
                Outcome::Unsupported(_)
            ));
        }
        let mut real_count = 0;
        for (material, station, key) in [
            (Material::Furnace, Station::Furnace, "minecraft:furnace"),
            (
                Material::BlastFurnace,
                Station::BlastFurnace,
                "minecraft:blast_furnace",
            ),
            (Material::Smoker, Station::Smoker, "minecraft:smoker"),
        ] {
            let actual = Thermal::new(station);
            assert_eq!(
                roll_thermal(material, Some(&actual), plain, ConfirmedEligible),
                drop(key, 1)
            );
            assert_eq!(
                roll_thermal(
                    material,
                    Some(&actual),
                    PlainTool::BareHand,
                    ConfirmedIneligible
                ),
                Outcome::NoDrop
            );
            assert!(matches!(
                roll_thermal(
                    material,
                    Some(&actual),
                    PlainTool::Unknown,
                    ConfirmedIneligible
                ),
                Outcome::Unsupported(_)
            ));
            assert!(matches!(
                roll_thermal(material, None, plain, ConfirmedIneligible),
                Outcome::Unsupported(_)
            ));
            let wrong = Thermal::new(if station == Station::Furnace {
                Station::Smoker
            } else {
                Station::Furnace
            });
            assert!(matches!(
                roll_thermal(material, Some(&wrong), plain, ConfirmedIneligible),
                Outcome::Unsupported(_)
            ));
            // Independent sources confirm each complete table has no state
            // predicate, so no actual facing ID is necessary for this host.
            let p = templates[key].pool.as_ref().unwrap();
            let default = registry().default_state(key).unwrap();
            for id in (default - 1)..(default - 1 + 8) {
                assert_eq!(registry().state_owner(id).unwrap().1, key);
                assert_eq!(
                    p.roll(&Context {
                        state: Some(id),
                        custom_name: NameKnowledge::KnownAbsent,
                        fortune_level: 0
                    })
                    .unwrap(),
                    drop(key, 1)
                );
            }
            real_count += 1;
        }
        assert_eq!(real_count, 3);
        assert!(matches!(
            roll_thermal(
                Material::Stone,
                Some(&Thermal::new(Station::Furnace)),
                plain,
                ConfirmedEligible
            ),
            Outcome::Unsupported(_)
        ));
        // A state predicate is never evaluated against an invented default.
        let condition = Condition::State {
            properties: vec![("facing".into(), "north".into())],
        };
        assert!(
            condition
                .test(&Context {
                    state: None,
                    custom_name: NameKnowledge::KnownAbsent,
                    fortune_level: 0
                })
                .is_err()
        );
    }
}
