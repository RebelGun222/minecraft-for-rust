//! One deliberately narrow 26.4 ordinary full-cube family.
//! Existing Creative identity/geometry, exact harvest and loot projections;
//! no access to the other 96 Creative cubes, no recipe or visual fallback.
use crate::{
    harvest264::{self, HarvestPlan},
    loot264::{self, HarvestEligibility},
    registry264::registry,
    shared_cubes::{CubeEntry, CubeRegistry},
};

pub(crate) const KEYS: [&str; 3] = [
    "minecraft:stone_bricks",
    "minecraft:chiseled_stone_bricks",
    "minecraft:cracked_stone_bricks",
];
pub(crate) fn cube(key: &str) -> Option<&'static CubeEntry> {
    if !KEYS.contains(&key) {
        return None;
    }
    let entry = CubeRegistry::embedded().by_java(key)?;
    let reg = registry();
    let state = reg.state_id(key, &[])?;
    if entry.family_name() != "stone_bricks"
        || reg.default_state(key) != Some(state)
        || loot264::admitted_block_mode(usize::from(reg.block_id(key)?))
            != Some(loot264::Mode::SelfOne)
    {
        return None;
    }
    Some(entry)
}
pub(crate) fn plan(
    entry: &CubeEntry,
    held: Option<&str>,
    wear: u16,
) -> Result<HarvestPlan, String> {
    if cube(entry.java_key()).is_none() {
        return Err("Ordinary shared cube not admitted".into());
    }
    harvest264::dry_plan(entry.java_key(), held, wear)
}
pub(crate) fn drop(
    entry: &CubeEntry,
    plan: &HarvestPlan,
    held: Option<crate::survival::Stack>,
    receipt: &mut Option<String>,
) -> Result<Option<(crate::catalog::Item, u8)>, String> {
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
        Some((item, 1))
            if plan.can_harvest && crate::catalog::catalog().item(item).java_key == key =>
        {
            Ok(Some((item, 1)))
        }
        None if !plan.can_harvest => Ok(None),
        _ => Err("Unsupported ordinary shared cube outcome".into()),
    }
}
