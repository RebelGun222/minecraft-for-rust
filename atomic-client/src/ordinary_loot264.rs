//! Small ordinary Survival adapter: only the already playable bare-hand oak
//! log is admitted. No fallback is authorized once this resolver claims a
//! block. The pinned 26.4 Minestom oak_log row says requiresTool=false; its
//! explicit axis states x/y/z are resolved through registry264. The loot
//! table is the separately cross-checked 26.4 self_one rule, not 26.3 loot.
//! The existing mining-time comparator is intentionally unchanged.
use crate::{
    Axis, Cell, Material, World,
    catalog::{Item, catalog},
    loot264::{HarvestEligibility, Outcome, ordinary_player_drop},
    registry264::registry,
};

/// None: leave all existing routes untouched (including practice and tools).
/// Some(Err): claimed context failed validation; do not fall back or emit.
/// Some(Ok): typed existing inventory item and count for the single existing
/// world-break transaction, never an independent inventory/drop mutation.
pub(crate) fn oak_log_hand(
    world: &World,
    cell: Cell,
    practice: bool,
    bare_hand: bool,
) -> Option<Result<(Item, u8), String>> {
    if practice
        || !bare_hand
        || world.material(cell) != Some(Material::Wood)
        || world.slab(cell).is_some()
    {
        return None;
    }
    Some(resolve_oak_log(world, cell))
}
fn resolve_oak_log(world: &World, cell: Cell) -> Result<(Item, u8), String> {
    let axis = match world.wood_axis(cell).ok_or("Missing oak log axis")? {
        Axis::X => "x",
        Axis::Y => "y",
        Axis::Z => "z",
    };
    let state = registry()
        .state_id("minecraft:oak_log", &[("axis", axis)])
        .ok_or("Unknown 26.4 oak log state")?;
    match ordinary_player_drop(state, HarvestEligibility::ConfirmedEligible) {
        Outcome::Drop { item, count } if item == "minecraft:oak_log" && count == 1 => {
            let item = catalog()
                .item_from_java(&item)
                .ok_or("Oak log drop not available in inventory")?;
            if item != Item::Log {
                return Err("Unexpected oak log inventory mapping".into());
            }
            #[cfg(test)]
            HITS.with(|n| n.set(n.get() + 1));
            Ok((item, 1))
        }
        Outcome::Unsupported(reason) => Err(format!("26.4 oak log drop unsupported: {reason}")),
        _ => Err("Unexpected 26.4 oak log drop".into()),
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
    fn exact_axes_and_no_claim_for_other_contexts() {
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
                oak_log_hand(&world, cell, false, true),
                Some(Ok((Item::Log, 1)))
            );
            assert_eq!(oak_log_hand(&world, cell, true, true), None);
            assert_eq!(oak_log_hand(&world, cell, false, false), None);
        }
        assert_eq!(oak_log_hand(&world, ANCHOR, false, true), None);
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
}
