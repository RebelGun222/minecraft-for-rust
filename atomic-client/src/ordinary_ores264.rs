//! Ordinary dry, unenchanted ore admission. Ten deterministic vanilla-data
//! ore identities, not the full ore generation or RNG/XP system.
use crate::{
    catalog::{Item, catalog},
    geometry::Aabb,
    harvest264::{HarvestPlan, dry_plan},
    loot_program264::{self, PlainTool},
    loot264::{HarvestEligibility, Outcome},
    registry264::registry,
    shapes264::{Channel, Evidence, shapes},
    shared_cubes::CubeEntry,
    survival::Stack,
};
use std::sync::OnceLock;

// Java IDs, default state IDs, canonical output, least verified pick tier.
// IDs and tags from registry/harvest 26.4; complete table fingerprints are
// checked in tests against Minestom rv1 / mcmeta 71611968.
const ROWS: [(&str, u16, &str, &str); 10] = [
    ("minecraft:coal_ore", 136, "minecraft:coal", "wooden"),
    (
        "minecraft:deepslate_coal_ore",
        137,
        "minecraft:coal",
        "wooden",
    ),
    ("minecraft:iron_ore", 134, "minecraft:raw_iron", "stone"),
    (
        "minecraft:deepslate_iron_ore",
        135,
        "minecraft:raw_iron",
        "stone",
    ),
    ("minecraft:gold_ore", 132, "minecraft:raw_gold", "iron"),
    (
        "minecraft:deepslate_gold_ore",
        133,
        "minecraft:raw_gold",
        "iron",
    ),
    ("minecraft:diamond_ore", 6863, "minecraft:diamond", "iron"),
    (
        "minecraft:deepslate_diamond_ore",
        6864,
        "minecraft:diamond",
        "iron",
    ),
    ("minecraft:emerald_ore", 11728, "minecraft:emerald", "iron"),
    (
        "minecraft:deepslate_emerald_ore",
        11729,
        "minecraft:emerald",
        "iron",
    ),
];
const TIERS: [&str; 7] = [
    "wooden",
    "stone",
    "copper",
    "iron",
    "golden",
    "diamond",
    "netherite",
];
fn eligible(min: &str, tier: &str) -> bool {
    match min {
        "wooden" => true,
        "stone" => matches!(tier, "stone" | "copper" | "iron" | "diamond" | "netherite"),
        "iron" => matches!(tier, "iron" | "diamond" | "netherite"),
        _ => false,
    }
}
fn legacy(key: &str) -> bool {
    matches!(key, "minecraft:coal_ore" | "minecraft:iron_ore")
}
fn verify() -> Result<(), String> {
    let r = registry();
    let s = shapes();
    for (key, state, output, min) in ROWS {
        let physical = s.properties(key).ok_or("missing ore physical facts")?;
        let item = r.item(key).ok_or("missing ore item")?;
        let mapped = catalog()
            .item_from_java(key)
            .ok_or("missing ore inventory identity")?;
        let output_item = catalog()
            .item_from_java(output)
            .ok_or("missing ore output identity")?;
        let hardness = if key.starts_with("minecraft:deepslate_") {
            4.5
        } else {
            3.
        };
        if r.state_id(key, &[]) != Some(state)
            || r.default_state(key) != Some(state)
            || item.stack_size != 64
            || item.max_damage != 0
            || item.crafting_remainder.is_some()
            || catalog().item(mapped).java_key != key
            || catalog().item(output_item).java_key != output
            || catalog().item(output_item).stack_limit < 1
            || physical.item != Some(key)
            || !physical.requires_tool
            || physical.position_offset
            || physical.friction != 0.6
            || physical.hardness != hardness
            || physical.blast_resistance != 3.
            || !crate::ore_visual264::has_surface(key)
        {
            return Err(format!(
                "Unverified ore state / item / physical / visual: {key}"
            ));
        }
        for ch in [Channel::Outline, Channel::Collision, Channel::Occlusion] {
            let sm = s.sample(state, ch).ok_or("missing ore shape")?;
            let e = if ch == Channel::Occlusion {
                Evidence::OneStaticTable
            } else {
                Evidence::TwoStaticTables
            };
            if sm.evidence != e || sm.boxes != [Aabb::FULL] {
                return Err(format!("Invalid ore shape: {key}"));
            }
        }
        if !s
            .sample(state, Channel::Interaction)
            .ok_or("missing ore interaction")?
            .boxes
            .is_empty()
        {
            return Err(format!("Interactive ore: {key}"));
        }
        let bare = dry_plan(key, None, 0)?;
        if bare.can_harvest
            || bare.wear != 0
            || bare.hardness != hardness as f32
            || loot_program264::roll(
                state,
                PlainTool::BareHand,
                HarvestEligibility::ConfirmedIneligible,
            ) != Outcome::NoDrop
        {
            return Err(format!("Unexpected bare ore harvest: {key}"));
        }
        for tier in TIERS {
            let tool = format!("minecraft:{tier}_pickaxe");
            let expect = eligible(min, tier);
            let plan = dry_plan(key, Some(&tool), 0)?;
            let e = if expect {
                HarvestEligibility::ConfirmedEligible
            } else {
                HarvestEligibility::ConfirmedIneligible
            };
            let expected = if expect {
                Outcome::Drop {
                    item: output.into(),
                    count: 1,
                }
            } else {
                Outcome::NoDrop
            };
            if plan.can_harvest != expect
                || plan.wear != 1
                || loot_program264::roll(state, PlainTool::PlainItem(&tool), e) != expected
            {
                return Err(format!("Unexpected ore tier or loot: {key}/{tier}"));
            }
        }
    }
    Ok(())
}
fn row(key: &str) -> Option<&'static (&'static str, u16, &'static str, &'static str)> {
    static VERIFIED: OnceLock<Result<(), String>> = OnceLock::new();
    if VERIFIED.get_or_init(verify).is_err() {
        return None;
    }
    ROWS.iter().find(|r| r.0 == key)
}
pub(crate) fn admitted(key: &str) -> bool {
    row(key).is_some()
}
pub(crate) fn cube(key: &str) -> Option<&'static CubeEntry> {
    if legacy(key) || !admitted(key) {
        return None;
    }
    let e = crate::shared_cubes::natural_ore_cubes().get(key)?;
    if e.java_key() != key || e.model_key() != "atomic:model/full_cube" {
        return None;
    }
    Some(e)
}
pub(crate) fn plan(key: &str, held: Option<Stack>) -> Result<HarvestPlan, String> {
    if !admitted(key) {
        return Err(format!("Ordinary ore not admitted: {key}"));
    }
    if matches!(
        crate::ordinary_loot264::plain_tool(held),
        PlainTool::Unknown
    ) {
        return Err("Invalid ore tool stack".into());
    }
    let tool = held.map(|stack| catalog().item(stack.item).java_key.as_str());
    if tool
        .is_some_and(|t| !crate::harvest264::tool(t).is_some_and(|spec| spec.family == "pickaxe"))
    {
        return Err("Unsupported dry ore held tool".into());
    }
    dry_plan(key, tool, held.map_or(0, |s| s.wear))
}
pub(crate) fn drop(
    key: &str,
    plan: &HarvestPlan,
    held: Option<Stack>,
    receipt: &mut Option<String>,
) -> Result<Option<(Item, u8)>, String> {
    let &(_, state, output, _) = row(key).ok_or("Ordinary ore not admitted")?;
    let e = if plan.can_harvest {
        HarvestEligibility::ConfirmedEligible
    } else {
        HarvestEligibility::ConfirmedIneligible
    };
    match crate::ordinary_loot264::resolve_registered_state(state, held, e, receipt)? {
        Some((item, 1)) if plan.can_harvest && catalog().item(item).java_key == output => {
            Ok(Some((item, 1)))
        }
        None if !plan.can_harvest => Ok(None),
        _ => Err("Unexpected ordinary ore outcome".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Material,
        survival::{Mining, Survival},
    };
    fn named(key: &str) -> Item {
        catalog().item_from_java(key).unwrap()
    }

    #[test]
    fn exact_family_admission_and_source_coverage() {
        verify().unwrap();
        let idx = crate::loot264::index();
        for (key, state, output, min) in ROWS {
            assert!(admitted(key));
            assert_eq!(registry().default_state(key), Some(state));
            let t = idx
                .table(&format!(
                    "minecraft:blocks/{}",
                    key.trim_start_matches("minecraft:")
                ))
                .unwrap();
            assert_eq!(t.context, "minecraft:block");
            assert_eq!(t.sha256.len(), 64);
            let tool = format!("minecraft:{min}_pickaxe");
            assert_eq!(
                loot_program264::roll(
                    state,
                    PlainTool::PlainItem(&tool),
                    HarvestEligibility::ConfirmedEligible
                ),
                Outcome::Drop {
                    item: output.into(),
                    count: 1
                }
            );
            assert_eq!(cube(key).is_none(), legacy(key));
        }
        assert_eq!(crate::shared_cubes::natural_ore_cubes().len(), 8);
        assert_eq!(crate::shared_cubes::CubeRegistry::embedded().len(), 99);
        for key in [
            "copper_ore",
            "deepslate_copper_ore",
            "lapis_ore",
            "deepslate_lapis_ore",
            "redstone_ore",
            "deepslate_redstone_ore",
            "nether_gold_ore",
            "nether_quartz_ore",
            "ancient_debris",
        ] {
            let k = format!("minecraft:{key}");
            assert!(!admitted(&k));
            assert!(cube(&k).is_none());
        }
    }

    // Prepared block stocks in a disposable ordinary world, not a claim that
    // plain mining yields ore block items or every ore appears in fresh terrain.
    #[test]
    fn ordinary_all_ten_ores_tool_commit_drop_pickup_and_save() {
        for (key, _, output, min) in ROWS {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("survival.json");
            let (mut w, mut s) = Survival::new_ordinary_v15().unwrap();
            assert!(w.ore_geology);
            let anchor = [3, 0, 5];
            let target = [3, 1, 5];
            // Fixture block stock only, actual ordinary placement and mining.
            w.set(target, false);
            if !w.solid(anchor) {
                assert!(w.place(anchor, Material::Stone));
            }
            assert_eq!(s.add(named(key), 2), 0);
            let first = 0;
            assert!(!s.place_against(&mut w, target, [3, 0, 3], first));
            assert_eq!(s.count(named(key)), 2);
            assert!(s.place_against(&mut w, target, anchor, first));
            assert!(!s.place_against(&mut w, target, anchor, first));
            // Physical ore plus remaining inventory must survive an actual
            // document roundtrip before any break, including all 8 new IDs.
            s.save(&w, &path).unwrap();
            let (mut w, mut s) = Survival::open(&path).unwrap();
            assert_eq!(s.count(named(key)), 1);
            let actual = w.block_at(target).expect("placed ore survived reopen");
            match actual {
                crate::BlockAt::Legacy(material) => assert_eq!(
                    catalog()
                        .state(material.catalog_id(), w.state_id(target))
                        .unwrap()
                        .java_key,
                    key
                ),
                crate::BlockAt::Shared(entry) => assert_eq!(entry.java_key(), key),
            }
            let wrong = if min == "wooden" {
                None
            } else {
                Some(Item::WoodenPickaxe)
            };
            if let Some(tool) = wrong {
                assert_eq!(s.add(tool, 1), 0);
            }
            let wrong_slot = if wrong.is_some() { 1 } else { 8 };
            let p = plan(key, s.slots[wrong_slot]).unwrap();
            assert!(!p.can_harvest);
            assert_eq!(
                s.mine_with_grounded(
                    &mut w,
                    Some(target),
                    true,
                    wrong_slot,
                    (p.ticks - 1) as u16,
                    true
                ),
                Mining::Progress((p.ticks - 1) as u16, p.ticks as u16)
            );
            assert!(w.solid(target));
            assert!(s.drops.is_empty());
            assert_eq!(
                s.mine_with_grounded(&mut w, Some(target), true, wrong_slot, 1, true),
                Mining::Broken
            );
            assert!(!w.solid(target));
            assert!(s.drops.is_empty());
            if wrong.is_some() {
                assert_eq!(s.slots[wrong_slot].unwrap().wear, 1);
            }
            assert!(s.place_against(&mut w, target, anchor, first));
            let tool = named(&format!("minecraft:{min}_pickaxe"));
            assert_eq!(s.add(tool, 1), 0);
            let slot = s
                .slots
                .iter()
                .position(|v| v.is_some_and(|x| x.item == tool && x.wear == 0))
                .unwrap();
            let p = plan(key, s.slots[slot]).unwrap();
            assert!(p.can_harvest);
            assert_eq!(
                s.mine_with_grounded(&mut w, Some(target), true, slot, 1, false),
                Mining::Progress(1, p.airborne_ticks as u16)
            );
            assert!(w.solid(target) && s.drops.is_empty());
            assert_eq!(s.slots[slot].unwrap().wear, 0);
            // Already-broken tools must not consume the ore or make a drop.
            s.slots[slot].as_mut().unwrap().wear = p.max_damage;
            assert!(matches!(
                s.mine_with_grounded(&mut w, Some(target), true, slot, p.ticks as u16, true),
                Mining::Failed(_)
            ));
            assert!(w.solid(target));
            assert!(s.drops.is_empty());
            s.slots[slot].as_mut().unwrap().wear = 0;
            assert_eq!(
                s.mine_with_grounded(&mut w, Some(target), true, slot, p.ticks as u16, true),
                Mining::Broken
            );
            assert_eq!(s.slots[slot].unwrap().wear, 1);
            assert_eq!(s.count(named(output)), 0);
            assert_eq!(s.count(named(key)), 0);
            assert_eq!(s.drops.len(), 1);
            assert_eq!((s.drops[0].item, s.drops[0].count), (named(output), 1));
            // Reopen before pickup, then two reopen cycles after pickup.
            s.save(&w, &path).unwrap();
            let (w, mut s) = Survival::open(&path).unwrap();
            assert_eq!(s.pickup(target.map(|n| n as f32 + 0.5), 10), 1);
            assert_eq!(s.count(named(output)), 1);
            assert!(s.drops.is_empty());
            s.save(&w, &path).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            for _ in 0..2 {
                let (w, mut s) = Survival::open(&path).unwrap();
                assert!(!w.solid(target));
                assert_eq!(s.count(named(output)), 1);
                assert_eq!(s.count(named(key)), 0);
                assert_eq!(s.pickup(target.map(|n| n as f32 + 0.5), 10), 0);
                s.save(&w, &path).unwrap();
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            }
        }
    }

    #[test]
    fn coal_denied_in_legacy_ordinary_not_teaching() {
        let (mut w, mut s) = Survival::new_ordinary_legacy();
        let target = [3, 1, 5];
        assert!(w.place(target, Material::CoalOre));
        assert_eq!(s.add(Item::WoodenPickaxe, 1), 0);
        assert!(matches!(
            s.mine(&mut w, Some(target), true, 0, 300),
            Mining::Failed(_)
        ));
        assert_eq!(w.material(target), Some(Material::CoalOre));
        assert!(s.drops.is_empty());
        assert_eq!(s.slots[0].unwrap().wear, 0);
    }
}
