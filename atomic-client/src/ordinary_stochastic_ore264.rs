//! Closed first ordinary host for verified V2 dry ore tables. Only stone and
//! deepslate copper/lapis: both state-independent full cube families.
//! Redstone (lit transitions), nether ores and other contexts intentionally
//! not connected until their real mechanics are available.
use crate::{
    catalog::{Item, catalog},
    harvest264::{HarvestPlan, dry_plan},
    loot_program264::PlainTool,
    loot_uniform264,
    loot264::HarvestEligibility,
    ore_rng264::OreRng,
    registry264::registry,
    shared_cubes::CubeEntry,
    survival::Stack,
};
use std::collections::BTreeMap;
use std::sync::OnceLock;
struct Row {
    cube: &'static CubeEntry,
    state: u16,
    item: Item,
    min: u8,
    max: u8,
}
fn low(_: &mut (), _: u32) -> Result<u32, String> {
    Ok(0)
}
fn high(_: &mut (), n: u32) -> Result<u32, String> {
    Ok(n - 1)
}
fn rows() -> Result<&'static BTreeMap<String, Row>, String> {
    static ROWS: OnceLock<Result<BTreeMap<String, Row>, String>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let mut out = BTreeMap::new();
        for (key, cube) in crate::shared_cubes::stochastic_ore_cubes() {
            let state = registry()
                .state_id(key, &[])
                .ok_or("stateful stochastic ore")?;
            if !crate::ore_visual264::has_surface(key)
                || cube.java_key() != key
                || cube.model_key() != "atomic:model/full_cube"
            {
                return Err("unverified stochastic ore visual/model".into());
            }
            // Closed singleton host output facts are derived from the exact V2
            // evaluator, not another table of guessed min/max or random rules.
            // Source independent registry/IR oracle covers all accepted tickets.
            let expected = if key.ends_with("copper_ore") {
                "minecraft:raw_copper"
            } else if key.ends_with("lapis_ore") {
                "minecraft:lapis_lazuli"
            } else {
                return Err("unexpected family".into());
            };
            let known = catalog()
                .item_from_java(expected)
                .ok_or("missing output item")?;
            let a = loot_uniform264::plan_block(
                state,
                PlainTool::PlainItem("minecraft:stone_pickaxe"),
                HarvestEligibility::ConfirmedEligible,
                (),
                low,
            )?;
            let b = loot_uniform264::plan_block(
                state,
                PlainTool::PlainItem("minecraft:stone_pickaxe"),
                HarvestEligibility::ConfirmedEligible,
                (),
                high,
            )?;
            let ([lo], [hi]) = (a.drops(), b.drops()) else {
                return Err("non-singleton ore output".into());
            };
            if lo.item != expected
                || hi.item != expected
                || lo.count == 0
                || lo.count > hi.count
                || hi.count > u16::from(catalog().item(known).stack_limit)
            {
                return Err("invalid verified ore output interval".into());
            }
            out.insert(
                key.clone(),
                Row {
                    cube,
                    state,
                    item: known,
                    min: lo.count as u8,
                    max: hi.count as u8,
                },
            );
        }
        if out.len() != 4 {
            return Err("incomplete stochastic ore family".into());
        }
        Ok(out)
    })
    .as_ref()
    .map_err(Clone::clone)
}
pub(crate) fn cube(key: &str) -> Option<&'static CubeEntry> {
    Some(rows().ok()?.get(key)?.cube)
}
pub(crate) fn admitted(key: &str) -> bool {
    cube(key).is_some()
}
pub(crate) fn plan(key: &str, held: Option<Stack>) -> Result<HarvestPlan, String> {
    if !admitted(key) {
        return Err("unknown stochastic ore".into());
    }
    if matches!(
        crate::ordinary_loot264::plain_tool(held),
        PlainTool::Unknown
    ) {
        return Err("invalid stochastic ore stack".into());
    }
    let tool = held.map(|stack| catalog().item(stack.item).java_key.as_str());
    if tool.is_some_and(|t| !crate::harvest264::tool(t).is_some_and(|s| s.family == "pickaxe")) {
        return Err("unsupported dry ore held tool".into());
    }
    dry_plan(key, tool, held.map_or(0, |s| s.wear))
}
pub(crate) fn staged_drop(
    key: &str,
    plan: &HarvestPlan,
    held: Option<Stack>,
    rng: OreRng,
    receipt: &mut Option<String>,
) -> Result<(Option<(Item, u8)>, OreRng), String> {
    let row = rows()?.get(key).ok_or("unknown stochastic ore")?;
    if !rng.valid() {
        return Err("missing valid ore RNG".into());
    }
    let eligibility = if plan.can_harvest {
        HarvestEligibility::ConfirmedEligible
    } else {
        HarvestEligibility::ConfirmedIneligible
    };
    let staged = loot_uniform264::plan_block(
        row.state,
        crate::ordinary_loot264::plain_tool(held),
        eligibility,
        rng,
        OreRng::draw,
    )?;
    let source = staged.source();
    let result = match staged.drops() {
        [] if !plan.can_harvest => None,
        [d] if plan.can_harvest
            && d.item == catalog().item(row.item).java_key
            && d.count >= u16::from(row.min)
            && d.count <= u16::from(row.max) =>
        {
            Some((row.item, d.count as u8))
        }
        _ => return Err("impossible stochastic ore drop".into()),
    };
    if std::env::var("ATOMIC_GUI_PROBE").as_deref() == Ok("1") {
        let (name, count) = result.map_or(("none", 0), |(i, n)| {
            (catalog().item(i).java_key.as_str(), n)
        });
        *receipt = Some(format!(
            "Atomic loot V2: {} state={} sha256={} item={} count={}; Atomic RNG",
            source.0, row.state, source.1, name, count
        ));
    }
    let (_, next) = staged.into_parts();
    Ok((result, next))
}
/// Ordinary V16's only new count-bearing drop identities. Bounds come
/// from the authenticated plain singleton output plans.
pub(crate) fn valid_count(item: Item, count: u8) -> bool {
    rows().is_ok_and(|r| {
        r.values()
            .any(|row| row.item == item && count > 0 && count <= row.max)
    })
}
