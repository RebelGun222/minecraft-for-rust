//! Ordinary Survival adapter for already playable, plain block routes.
//! The table engine receives actual registry state, known plain tool and
//! the outer mining result; no fallback is allowed for a claimed route.
use crate::{
    Axis, Cell, Material, World,
    catalog::{Item, catalog},
    geometry::SlabKind,
    loot_program264::{self, PlainTool},
    loot264::{HarvestEligibility, Outcome},
    registry264::registry,
    survival::Stack,
};

/// Single admission predicate shared by the block's mining plan and its
/// loot transaction. No new legacy per-block speed table or alternate route.
pub(crate) fn admitted(world: &World, cell: Cell, practice: bool) -> bool {
    if practice {
        return false;
    }
    world.material(cell).is_some_and(|material| {
        world.slab(cell).is_some()
            || crate::ordinary_surface264::enabled(world, material, practice)
            || matches!(
                material,
                Material::Wood
                    | Material::Stone
                    | Material::Cobblestone
                    | Material::Planks
                    | Material::CraftingTable
                    | Material::IronOre
            )
    })
}
pub(crate) fn ordinary_block(
    world: &World,
    cell: Cell,
    practice: bool,
    held: Option<Stack>,
    eligibility: HarvestEligibility,
    receipt: &mut Option<String>,
) -> Option<Result<Option<(Item, u8)>, String>> {
    if !admitted(world, cell, practice) {
        return None;
    }
    let material = world.material(cell)?;
    let slab = world.slab(cell);
    Some(resolve(
        world,
        cell,
        material,
        slab,
        held,
        eligibility,
        receipt,
    ))
}
/// Actual currently-plain Atomic stack validation, shared by ordinary
/// block and thermal adapters. Unknown/invalid stack never assumes absence.
pub(crate) fn plain_tool(held: Option<Stack>) -> PlainTool<'static> {
    match held {
        None => PlainTool::BareHand,
        Some(s) => {
            let item = catalog().item(s.item);
            if s.count == 0
                || s.count > item.stack_limit
                || (item.durability == 0 && s.wear != 0)
                || (item.durability > 0 && s.wear >= item.durability)
            {
                PlainTool::Unknown
            } else {
                PlainTool::PlainItem(&item.java_key)
            }
        }
    }
}
/// Ores and stations accept the bare hand or one of the 28 audited
/// tools. The plan decides speed and drop eligibility independently.
/// A valid tool of the wrong family still spends time and durability.
pub(crate) fn tier_harvest_plan(
    key: &str,
    held: Option<Stack>,
) -> Result<crate::harvest264::HarvestPlan, String> {
    use crate::harvest264::dry_plan;
    match (plain_tool(held), held) {
        (PlainTool::BareHand, None) => dry_plan(key, None, 0),
        (PlainTool::PlainItem(tool), Some(stack)) => dry_plan(key, Some(tool), stack.wear),
        _ => Err("Invalid ordinary tool stack".into()),
    }
}

/// One exact dry plan for already admitted ordinary block identities. The
/// plain-tool census determines whether a held item is a validated tier tool,
/// a known non-tool, or an unsupported default tool. Do not silently flatten
/// an excluded tool into bare-hand behavior or charge fictitious durability.
pub(crate) fn plain_harvest_plan(
    block_key: &str,
    held: Option<Stack>,
) -> Result<crate::harvest264::HarvestPlan, String> {
    use crate::harvest264;
    match plain_tool(held) {
        PlainTool::Unknown => Err("Invalid ordinary plain tool stack".into()),
        PlainTool::BareHand => harvest264::dry_plan(block_key, None, 0),
        PlainTool::PlainItem(item_key) => {
            if harvest264::tool(item_key).is_some() {
                let stack = held.ok_or("Missing plain tool stack")?;
                harvest264::dry_plan(block_key, Some(item_key), stack.wear)
            } else if harvest264::plain_non_tool(item_key) {
                harvest264::dry_plan(block_key, None, 0)
            } else {
                Err("Unsupported ordinary held item/tool".into())
            }
        }
    }
}
fn resolve(
    world: &World,
    cell: Cell,
    material: Material,
    slab: Option<SlabKind>,
    held: Option<Stack>,
    eligibility: HarvestEligibility,
    receipt: &mut Option<String>,
) -> Result<Option<(Item, u8)>, String> {
    let state = if let Some(shape) = slab {
        if material != Material::Cobblestone {
            return Err("unsupported slab base".into());
        }
        let kind = match shape {
            SlabKind::Bottom => "bottom",
            SlabKind::Top => "top",
            SlabKind::Double => "double",
        };
        // Atomic slabs only carry shape; their implemented ordinary world has
        // no fluid state. This is the actual dry state, not a waterlogged claim.
        registry().state_id(
            "minecraft:cobblestone_slab",
            &[("type", kind), ("waterlogged", "false")],
        )
    } else if material == Material::Grass {
        // Atomic grass has only dry, non-snowy state. Do not select the other
        // Java state by assuming a propertyless default.
        registry().state_id("minecraft:grass_block", &[("snowy", "false")])
    } else if material == Material::Wood {
        let axis = match world.wood_axis(cell).ok_or("Missing oak log axis")? {
            Axis::X => "x",
            Axis::Y => "y",
            Axis::Z => "z",
        };
        registry().state_id("minecraft:oak_log", &[("axis", axis)])
    } else {
        let d = catalog()
            .state(material.catalog_id(), world.state_id(cell))
            .ok_or("unknown Atomic block state")?;
        // These ordinary route definitions have no active state properties.
        let id = registry().state_id(&d.java_key, &[]);
        id
    }
    .ok_or("Missing confirmed registry state")?;
    resolve_registered_state(state, held, eligibility, receipt)
}
pub(crate) fn resolve_registered_state(
    state: u16,
    held: Option<Stack>,
    eligibility: HarvestEligibility,
    receipt: &mut Option<String>,
) -> Result<Option<(Item, u8)>, String> {
    let tool = plain_tool(held);
    #[cfg(test)]
    HITS.with(|n| n.set(n.get() + 1));
    let outcome = loot_program264::roll(state, tool, eligibility);
    match &outcome {
        Outcome::Drop { item, count } => {
            let mapped = catalog()
                .item_from_java(&item)
                .ok_or("loot item unavailable in inventory")?;
            let n = u8::try_from(*count).map_err(|_| "loot count overflow")?;
            if catalog().item(mapped).java_key != *item
                || n == 0
                || n > catalog().item(mapped).stack_limit
            {
                return Err("unrepresentable loot plan".into());
            }
            *receipt = loot_program264::receipt(state, &outcome);
            Ok(Some((mapped, n)))
        }
        Outcome::NoDrop => {
            *receipt = loot_program264::receipt(state, &outcome);
            Ok(None)
        }
        Outcome::Unsupported(reason) => Err(format!("26.4 loot unsupported: {reason}")),
    }
}

// Witness the actual Survival::mine path in one test thread. Production has
// no counters, global side effects, or alternate gameplay route.
#[cfg(test)]
thread_local! {
    static HITS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survival::{Mining, Survival};
    const AXES: [(Cell, Axis, u16); 3] = [
        ([4, 1, 3], Axis::X, 139),
        ([3, 2, 3], Axis::Y, 140),
        ([3, 1, 4], Axis::Z, 141),
    ];
    const ANCHOR: Cell = [3, 1, 3];

    fn setup() -> World {
        let mut world = World::starter();
        assert!(world.place(ANCHOR, Material::Stone));
        for (cell, _, _) in AXES {
            assert!(world.place_against(cell, ANCHOR, Material::Wood));
        }
        world
    }

    #[test]
    fn exact_axes_and_no_claim_for_practice() {
        let world = setup();
        for (cell, axis, id) in AXES {
            assert_eq!(world.wood_axis(cell), Some(axis));
            assert_eq!(
                registry().state_id(
                    "minecraft:oak_log",
                    &[(
                        "axis",
                        match axis {
                            Axis::X => "x",
                            Axis::Y => "y",
                            Axis::Z => "z",
                        }
                    )]
                ),
                Some(id)
            );
            assert_eq!(
                ordinary_block(
                    &world,
                    cell,
                    false,
                    None,
                    HarvestEligibility::ConfirmedEligible,
                    &mut None,
                ),
                Some(Ok(Some((Item::Log, 1))))
            );
            assert_eq!(
                ordinary_block(
                    &world,
                    cell,
                    true,
                    None,
                    HarvestEligibility::ConfirmedEligible,
                    &mut None,
                ),
                None
            );
        }
        assert_eq!(
            ordinary_block(
                &world,
                ANCHOR,
                false,
                None,
                HarvestEligibility::ConfirmedIneligible,
                &mut None,
            ),
            Some(Ok(None))
        );
    }

    #[test]
    fn ordinary_real_mine_saved_axes_single_drop_pickup_and_reopen() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("ordinary-oak.json");
        let world = setup();
        Survival::new().save(&world, &path).unwrap();
        let (mut world, mut survivor) = Survival::open(&path).unwrap();
        HITS.with(|n| n.set(0));
        for (i, (cell, axis, _)) in AXES.into_iter().enumerate() {
            assert_eq!(world.wood_axis(cell), Some(axis), "axis survives loading");
            assert_eq!(
                survivor.mine(&mut world, Some(cell), true, 8, 59),
                Mining::Progress(59, 60)
            );
            assert_eq!(HITS.with(|n| n.get()), i as u32);
            assert_eq!(
                survivor.mine(&mut world, Some(cell), true, 8, 1),
                Mining::Broken
            );
            assert_eq!(
                HITS.with(|n| n.get()),
                i as u32 + 1,
                "actual mine invokes 26.4 resolver once"
            );
            assert!(!world.solid(cell));
            assert_eq!(survivor.drops.len(), i + 1);
            let d = survivor.drops.last().unwrap();
            assert_eq!((d.cell, d.item, d.count), (cell, Item::Log, 1));
            assert_eq!(
                survivor.mine(&mut world, Some(cell), true, 8, 60),
                Mining::Idle
            );
            assert_eq!(survivor.drops.len(), i + 1, "second mine cannot duplicate");
            assert_eq!(HITS.with(|n| n.get()), i as u32 + 1);
        }
        survivor.save(&world, &path).unwrap();
        let (world, mut survivor) = Survival::open(&path).unwrap();
        assert_eq!(survivor.drops.len(), 3);
        assert!(
            survivor
                .drops
                .iter()
                .all(|d| d.item == Item::Log && d.count == 1)
        );
        assert_eq!(survivor.pickup([3.5, 1.5, 3.5], 10), 3);
        assert_eq!(survivor.count(Item::Log), 3);
        assert!(survivor.drops.is_empty());
        survivor.save(&world, &path).unwrap();
        let (world, survivor) = Survival::open(&path).unwrap();
        assert_eq!(survivor.count(Item::Log), 3);
        assert!(survivor.drops.is_empty());
        assert!(AXES.into_iter().all(|(cell, _, _)| !world.solid(cell)));
    }

    #[test]
    fn actual_common_engine_stone_slab_and_plain_routes_survive_two_reopens() {
        use crate::{geometry::SlabKind, slab_practice};
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("ordinary-loot-program.json");
        let (mut world, mut s) = Survival::open(&path).unwrap();
        let stone = [3, 1, 3];
        let planks = [4, 1, 3];
        let slab = [1, 1, 3];
        assert!(world.place(stone, Material::Stone));
        assert!(world.place(planks, Material::Planks));
        assert_eq!(s.add(Item::CobblestoneSlab, 2), 0);
        assert_eq!(s.add(Item::WoodenPickaxe, 1), 0);
        for form in [SlabKind::Bottom, SlabKind::Double] {
            let hit = slab_practice::select(&world, [1.5, 4., 3.5], [0., -1., 0.], 5.).unwrap();
            assert!(s.place_slab(&mut world, hit, 0, None));
            assert_eq!(world.slab(slab), Some(form));
        }
        s.save(&world, &path).unwrap();
        let (mut world, mut s) = Survival::open(&path).unwrap();
        HITS.with(|n| n.set(0));
        for (i, (cell, slot, expected, count)) in [
            (stone, 1, Item::Cobblestone, 1),
            (slab, 1, Item::CobblestoneSlab, 2),
            (planks, 8, Item::Planks, 1),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                s.mine(&mut world, Some(cell), true, slot, u16::MAX),
                Mining::Broken
            );
            assert_eq!(HITS.with(|n| n.get()), i as u32 + 1);
            let d = s.drops.last().unwrap();
            assert_eq!((d.cell, d.item, d.count), (cell, expected, count));
            assert_eq!(
                s.mine(&mut world, Some(cell), true, slot, u16::MAX),
                Mining::Idle
            );
        }
        assert_eq!(s.drops.len(), 3);
        s.save(&world, &path).unwrap();
        let (world, mut s) = Survival::open(&path).unwrap();
        assert_eq!(s.drops.len(), 3);
        for cell in [stone, slab, planks] {
            s.pickup(cell.map(|n| n as f32 + 0.5), u16::MAX);
        }
        assert_eq!(s.count(Item::Cobblestone), 1);
        assert_eq!(s.count(Item::CobblestoneSlab), 2);
        assert_eq!(s.count(Item::Planks), 1);
        assert!(s.drops.is_empty());
        s.save(&world, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        for _ in 0..2 {
            let (w, s) = Survival::open(&path).unwrap();
            assert_eq!(s.count(Item::Cobblestone), 1);
            assert_eq!(s.count(Item::CobblestoneSlab), 2);
            assert_eq!(s.count(Item::Planks), 1);
            assert!(s.drops.is_empty());
            assert!([stone, slab, planks].into_iter().all(|c| !w.solid(c)));
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn actual_invalid_plain_tool_fails_before_removal_or_wear() {
        let mut world = World::starter();
        let target = [3, 1, 3];
        assert!(world.place(target, Material::Stone));
        let mut s = Survival::new();
        s.slots[0] = Some(Stack {
            item: Item::WoodenPickaxe,
            count: 1,
            wear: catalog().item(Item::WoodenPickaxe).durability,
        });
        let before = s.slots;
        assert!(matches!(
            s.mine(&mut world, Some(target), true, 0, u16::MAX),
            Mining::Failed(_)
        ));
        assert_eq!(s.slots, before);
        assert!(world.solid(target));
        assert!(s.drops.is_empty());
    }

    #[test]
    fn ordinary_iron_uses_same_program_for_no_drop_and_raw_iron_save_cycle() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("survival.json");
        let (w, mut s) = Survival::new_ordinary_legacy();
        assert_eq!(s.add(Item::WoodenPickaxe, 1), 0);
        assert_eq!(s.add(Item::StonePickaxe, 1), 0);
        let denied = [6, 1, 1];
        let good = [6, 1, 2];
        let invalid = [6, 1, 3];
        s.save(&w, &path).unwrap();
        let (mut w, mut s) = Survival::open(&path).unwrap();
        HITS.with(|n| n.set(0));
        // Real outer dry harvest eligibility: wooden pick breaks but no loot.
        assert_eq!(
            s.mine(&mut w, Some(denied), true, 0, u16::MAX),
            Mining::Broken
        );
        assert!(!w.solid(denied));
        assert!(s.drops.is_empty());
        assert_eq!(s.slots[0].unwrap().wear, 1);
        assert_eq!(HITS.with(|n| n.get()), 1);
        assert_eq!(s.mine(&mut w, Some(good), true, 1, 23), Mining::Broken);
        assert_eq!(HITS.with(|n| n.get()), 2);
        assert_eq!(s.slots[1].unwrap().wear, 1);
        assert_eq!(s.drops.len(), 1);
        assert_eq!((s.drops[0].item, s.drops[0].count), (Item::RawIron, 1));
        assert_eq!(s.mine(&mut w, Some(good), true, 1, u16::MAX), Mining::Idle);
        assert_eq!(s.drops.len(), 1);
        // Unknown/invalid tool context cannot remove the third ore or change
        // wear or accepted loot. Existing dry harvest preflight refuses it.
        let original = s.slots[1];
        s.slots[1].as_mut().unwrap().wear = catalog().item(Item::StonePickaxe).durability;
        let before = s.slots;
        assert!(matches!(
            s.mine(&mut w, Some(invalid), true, 1, u16::MAX),
            Mining::Failed(_)
        ));
        assert_eq!(s.slots, before);
        assert!(w.solid(invalid));
        assert_eq!(s.drops.len(), 1);
        s.slots[1] = original;
        s.save(&w, &path).unwrap();
        let (w, mut s) = Survival::open(&path).unwrap();
        assert_eq!(s.pickup(good.map(|n| n as f32 + 0.5), 10), 1);
        assert_eq!(s.pickup(good.map(|n| n as f32 + 0.5), 10), 0);
        s.save(&w, &path).unwrap();
        let saved = std::fs::read(&path).unwrap();
        for _ in 0..2 {
            let (w, s) = Survival::open(&path).unwrap();
            assert_eq!(s.count(Item::RawIron), 1);
            assert!(s.drops.is_empty());
            assert!(!w.solid(denied) && !w.solid(good) && w.solid(invalid));
            assert_eq!(s.slots[0].unwrap().wear, 1);
            assert_eq!(s.slots[1].unwrap().wear, 1);
            assert_eq!(std::fs::read(&path).unwrap(), saved);
        }
    }
}

#[cfg(test)]
#[path = "ordinary_plain_harvest_tests.rs"]
mod ordinary_plain_harvest_tests;
