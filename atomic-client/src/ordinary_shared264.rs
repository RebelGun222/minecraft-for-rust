//! Verified ordinary dry full-cube family: one compiled admission set and
//! one placement/mining template. Existing Creative surface/model/identity,
//! 26.4 static shape, harvest and common self-one loot are independently
//! cross-checked. No acquisition, fire, note-block or shears simulation.
use crate::{
    catalog::{Item, catalog},
    geometry::Aabb,
    harvest264::{self, HarvestPlan},
    loot_program264::{self, PlainTool},
    loot264::{self, HarvestEligibility},
    registry264::registry,
    shapes264::{self, Channel, Evidence},
    shared_cubes::{CubeEntry, CubeRegistry},
};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

pub(crate) const LEGACY_KEYS: [&str; 3] = [
    "minecraft:stone_bricks",
    "minecraft:chiseled_stone_bricks",
    "minecraft:cracked_stone_bricks",
];
const ASSET: &[u8] = include_bytes!("../assets/ordinary-shared-26.4.json");
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Admission {
    version: String,
    rows: Vec<Row>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    java: String,
    block: u16,
    state: u16,
    item: u16,
    requires_tool: bool,
    flammable: bool,
    instrument: String,
}
static ADMITTED: OnceLock<Result<BTreeMap<String, &'static CubeEntry>, String>> = OnceLock::new();
fn verified() -> Result<&'static BTreeMap<String, &'static CubeEntry>, String> {
    ADMITTED
        .get_or_init(|| {
            let d: Admission = serde_json::from_slice(ASSET).map_err(|e| e.to_string())?;
            if d.version != "26.4" || d.rows.len() != 66 {
                return Err("wrong ordinary cube admission".into());
            }
            let reg = registry();
            let physical = shapes264::shapes();
            let mut out = BTreeMap::new();
            let mut fire_count = 0;
            for row in d.rows {
                // The flammable flag and note-block instrument are explicit
                // source facts; neither is simulated by this dry ordinary route.
                fire_count += usize::from(row.flammable);
                if row.instrument.is_empty() {
                    return Err("missing note instrument fact".into());
                }
                let key = row.java.as_str();
                let entry = CubeRegistry::embedded()
                    .by_java(key)
                    .ok_or("missing shared identity")?;
                let props = physical.properties(key).ok_or("missing physical facts")?;
                let state = reg
                    .state_id(key, &[])
                    .ok_or("stateful block not admitted")?;
                let item = reg.item(key).ok_or("missing item fact")?;
                let mapped = catalog()
                    .item_from_java(key)
                    .ok_or("missing ordinary item mapping")?;
                let def = catalog().item(mapped);
                if entry.model_key() != "atomic:model/full_cube"
                    || entry.creative_version() < 7
                    || !crate::render_assets::has_original_shared_surface(entry)
                    || reg.default_state(key) != Some(state)
                    || state != row.state
                    || reg.block_id(key) != Some(row.block)
                    || reg.item_keys().nth(row.item as usize) != Some(key)
                    || item.stack_size != 64
                    || item.max_damage != 0
                    || item.crafting_remainder.is_some()
                    || !matches!(mapped,Item::Named(k) if k==key)
                    || def.java_key != key
                    || def.place.is_some()
                    || def.stack_limit != 64
                    || def.durability != 0
                    || props.item != Some(key)
                    || props.position_offset
                    || props.friction != 0.6
                    || row.requires_tool != props.requires_tool
                    || loot264::admitted_block_mode(usize::from(row.block))
                        != Some(loot264::Mode::SelfOne)
                {
                    return Err(format!("invalid ordinary shared identity/surface: {key}"));
                }
                for ch in [Channel::Outline, Channel::Collision, Channel::Occlusion] {
                    let sample = physical.sample(state, ch).ok_or("missing shared shape")?;
                    let expected = if ch == Channel::Occlusion {
                        Evidence::OneStaticTable
                    } else {
                        Evidence::TwoStaticTables
                    };
                    if sample.evidence != expected || sample.boxes != [Aabb::FULL] {
                        return Err(format!("unsupported shared physical shape: {key}"));
                    }
                }
                if !physical
                    .sample(state, Channel::Interaction)
                    .ok_or("missing interaction shape")?
                    .boxes
                    .is_empty()
                {
                    return Err(format!("interactive shared cube not admitted: {key}"));
                }
                let bare = harvest264::dry_plan(key, None, 0)?;
                let pick = harvest264::dry_plan(key, Some("minecraft:wooden_pickaxe"), 0)?;
                if bare.hardness != props.hardness as f32
                    || bare.can_harvest == row.requires_tool
                    || (row.requires_tool && !pick.can_harvest)
                    || loot_program264::roll(
                        state,
                        PlainTool::BareHand,
                        HarvestEligibility::ConfirmedEligible,
                    ) != (loot264::Outcome::Drop {
                        item: key.into(),
                        count: 1,
                    })
                    || loot_program264::roll(
                        state,
                        PlainTool::BareHand,
                        HarvestEligibility::ConfirmedIneligible,
                    ) != loot264::Outcome::NoDrop
                {
                    return Err(format!("unsupported ordinary harvest/loot: {key}"));
                }
                if out.insert(row.java, entry).is_some() {
                    return Err("duplicate ordinary cube".into());
                }
            }
            if out.len() != 66
                || fire_count != 26
                || !LEGACY_KEYS.iter().all(|k| out.contains_key(*k))
            {
                return Err("ordinary cube count drift".into());
            }
            Ok(out)
        })
        .as_ref()
        .map_err(Clone::clone)
}
pub(crate) fn cube(key: &str) -> Option<&'static CubeEntry> {
    verified().ok()?.get(key).copied()
}
pub(crate) fn legacy(key: &str) -> bool {
    LEGACY_KEYS.contains(&key)
}
pub(crate) fn plan(
    entry: &CubeEntry,
    held: Option<&str>,
    wear: u16,
) -> Result<HarvestPlan, String> {
    if cube(entry.java_key()).is_none() {
        return Err("Ordinary shared cube not admitted".into());
    }
    // Unsupported shears, swords or component-bearing tools fail at the
    // existing strict harvest gate; no invented speed or fallback wear.
    harvest264::dry_plan(entry.java_key(), held, wear)
}
pub(crate) fn drop(
    entry: &CubeEntry,
    plan: &HarvestPlan,
    held: Option<crate::survival::Stack>,
    receipt: &mut Option<String>,
) -> Result<Option<(Item, u8)>, String> {
    let key = entry.java_key();
    let state = registry()
        .state_id(key, &[])
        .ok_or("Missing shared cube state")?;
    let eligibility = if plan.can_harvest {
        HarvestEligibility::ConfirmedEligible
    } else {
        HarvestEligibility::ConfirmedIneligible
    };
    let result =
        crate::ordinary_loot264::resolve_registered_state(state, held, eligibility, receipt)?;
    match result {
        Some((item, 1)) if plan.can_harvest && catalog().item(item).java_key == key => {
            Ok(Some((item, 1)))
        }
        None if !plan.can_harvest => Ok(None),
        _ => Err("Unsupported ordinary shared cube outcome".into()),
    }
}
