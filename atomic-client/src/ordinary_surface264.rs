//! Scope: dry grass_block(snowy=false) + dirt, ordinary geology worlds only.
//! Reuse pinned 26.4 harvest and deterministic loot engines; legacy worlds
//! retain their previous no-drop surface behavior. No spread, snow, moisture,
//! enchantments or alternate grass states are represented here.
use crate::{
    Material, World,
    catalog::{Item, catalog},
    harvest264::{self, HarvestPlan},
    loot_program264::PlainTool,
    ordinary_loot264::plain_tool,
    survival::Stack,
};

pub(crate) fn enabled(world: &World, block: Material, practice: bool) -> bool {
    !practice && world.ore_geology && matches!(block, Material::Grass | Material::Dirt)
}

/// Exact dry tool facts are already shared with the other normal mining
/// adapters. Only known plain non-tool stacks use the bare-hand speed; a
/// different/unknown tool must not be silently treated as bare hand.
pub(crate) fn plan(block: Material, held: Option<Stack>) -> Result<HarvestPlan, String> {
    let key = match block {
        Material::Grass => "minecraft:grass_block",
        Material::Dirt => "minecraft:dirt",
        _ => return Err("Not an admitted ordinary surface block".into()),
    };
    match plain_tool(held) {
        PlainTool::Unknown => Err("Invalid ordinary surface tool stack".into()),
        PlainTool::BareHand => harvest264::dry_plan(key, None, 0),
        PlainTool::PlainItem(item_key) => {
            let stack = held.ok_or("Missing plain surface held item")?;
            if harvest264::tool(item_key).is_some() {
                harvest264::dry_plan(key, Some(item_key), stack.wear)
            } else if matches!(
                stack.item,
                Item::Log
                    | Item::Planks
                    | Item::Stick
                    | Item::Workbench
                    | Item::Cobblestone
                    | Item::CobblestoneSlab
                    | Item::RawIron
                    | Item::Coal
                    | Item::Furnace
                    | Item::IronIngot
                    | Item::Named("minecraft:dirt" | "minecraft:stone")
            ) && catalog().item(stack.item).durability == 0
            {
                harvest264::dry_plan(key, None, 0)
            } else {
                Err("Unsupported ordinary surface held item/tool".into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Cell,
        registry264::registry,
        survival::{Mining, Survival},
    };

    #[test]
    fn exact_surface_states_own_textures_harvest_facts_and_tool_refusals() {
        let w = World::starter();
        assert!(!enabled(&w, Material::Grass, false));
        assert!(!enabled(&w, Material::Dirt, true));
        assert_eq!(
            registry().state_id("minecraft:grass_block", &[("snowy", "false")]),
            Some(9)
        );
        assert_eq!(registry().state_id("minecraft:dirt", &[]), Some(10));
        for (block, hardness) in [(Material::Grass, 0.6), (Material::Dirt, 0.5)] {
            let hand = plan(block, None).unwrap();
            assert_eq!(hand.hardness, hardness);
            assert!(hand.can_harvest);
            let held = |item| {
                Some(Stack {
                    item,
                    count: 1,
                    wear: 0,
                })
            };
            let dirt = Item::Named("minecraft:dirt");
            assert_eq!(catalog().item(dirt).place, Some(Material::Dirt));
            assert_eq!(plan(block, held(dirt)).unwrap(), hand);
            let pick = plan(block, held(Item::WoodenPickaxe)).unwrap();
            assert!(
                pick.can_harvest
                    && !pick.correct_tool
                    && pick.wear == 1
                    && pick.ticks == hand.ticks
            );
            let shovel = plan(block, held(Item::Named("minecraft:wooden_shovel"))).unwrap();
            assert!(
                shovel.correct_tool
                    && shovel.can_harvest
                    && shovel.wear == 1
                    && shovel.ticks < hand.ticks
            );
            assert!(plan(block, held(Item::Named("minecraft:wooden_sword"))).is_err());
            assert!(
                plan(
                    block,
                    Some(Stack {
                        item: dirt,
                        count: 65,
                        wear: 0
                    })
                )
                .is_err()
            );
        }
    }
    fn mine_to_end(s: &mut Survival, w: &mut World, target: Cell, slot: usize, r: u16) {
        assert_eq!(
            s.mine(w, Some(target), true, slot, r - 1),
            Mining::Progress(r - 1, r)
        );
        assert_eq!(s.mine(w, Some(target), true, slot, 1), Mining::Broken);
        assert!(!w.solid(target));
    }
    #[test]
    fn fresh_surface_grass_to_dirt_place_mine_two_files_unchanged() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("survival.json");
        let (mut w, mut s) = Survival::open(&path).unwrap();
        let c = [0, 0, 5];
        let anchor = [0, -1, 5];
        let dirt = Item::Named("minecraft:dirt");
        assert!(enabled(&w, Material::Grass, false));
        assert_eq!(w.material(c), Some(Material::Grass));
        assert!(w.solid(anchor));
        assert_eq!(s.count(dirt), 0);
        // No-airborne edit, inventory or pending drop.
        assert!(matches!(
            s.mine_with_grounded(&mut w, Some(c), true, 8, 100, false),
            Mining::Failed(_)
        ));
        assert_eq!(w.material(c), Some(Material::Grass));
        assert!(s.drops.is_empty());
        let r = plan(Material::Grass, None).unwrap().ticks as u16;
        mine_to_end(&mut s, &mut w, c, 8, r);
        assert_eq!(s.drops.len(), 1);
        assert_eq!(s.drops[0].item, dirt);
        assert_eq!(s.drops[0].count, 1);
        let near = c.map(|x| x as f32 + 0.5);
        assert_eq!(s.pickup(near, 9), 0);
        assert_eq!(s.pickup(near, 1), 1);
        assert_eq!(s.count(dirt), 1);
        let slot = s
            .slots
            .iter()
            .position(|v| v.is_some_and(|s| s.item == dirt))
            .unwrap();
        assert!(!s.place_against(&mut w, c, [2, -1, 5], slot));
        assert_eq!(s.count(dirt), 1);
        assert!(s.place_against(&mut w, c, anchor, slot));
        assert_eq!(s.count(dirt), 0);
        assert_eq!(w.material(c), Some(Material::Dirt));
        s.save(&w, &path).unwrap();
        let before = std::fs::read(&path).unwrap();
        let (mut w, mut s) = Survival::open(&path).unwrap();
        assert_eq!(w.material(c), Some(Material::Dirt));
        assert_eq!(s.count(dirt), 0);
        mine_to_end(
            &mut s,
            &mut w,
            c,
            8,
            plan(Material::Dirt, None).unwrap().ticks as u16,
        );
        assert_eq!(s.pickup(near, 10), 1);
        assert_eq!(s.count(dirt), 1);
        s.save(&w, &path).unwrap();
        let expected = std::fs::read(&path).unwrap();
        assert_ne!(before, expected);
        for _ in 0..2 {
            let (w, s) = Survival::open(&path).unwrap();
            assert!(!w.solid(c));
            assert!(w.solid(anchor));
            assert_eq!(s.count(dirt), 1);
            s.save(&w, &path).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), expected);
        }
        let mut old = World::starter();
        let mut old_s = Survival::new();
        assert_eq!(old_s.add(dirt, 1), 0);
        let slot = old_s
            .slots
            .iter()
            .position(|s| s.is_some_and(|x| x.item == dirt))
            .unwrap();
        assert!(!old_s.place_against(&mut old, [0, 1, 1], [0, 0, 1], slot));
        assert_eq!(old_s.count(dirt), 1);
        mine_to_end(&mut old_s, &mut old, [0, 0, 1], 8, 18);
        assert!(old_s.drops.is_empty());
    }
    #[test]
    fn real_tier_shovel_wear_and_rejected_tool_leave_surface_intact() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("survival.json");
        let (mut w, mut s) = Survival::open(&path).unwrap();
        let c = [1, 0, 5];
        let sword = Item::Named("minecraft:wooden_sword");
        assert_eq!(s.add(sword, 1), 0);
        let slot = s
            .slots
            .iter()
            .position(|s| s.is_some_and(|x| x.item == sword))
            .unwrap();
        let old = s.slots[slot];
        assert!(matches!(
            s.mine(&mut w, Some(c), true, slot, 100),
            Mining::Failed(_)
        ));
        assert_eq!(s.slots[slot], old);
        assert_eq!(w.material(c), Some(Material::Grass));
        assert!(s.drops.is_empty());
        let shovel = Item::Named("minecraft:wooden_shovel");
        assert_eq!(s.add(shovel, 1), 0);
        let slot = s
            .slots
            .iter()
            .position(|s| s.is_some_and(|x| x.item == shovel))
            .unwrap();
        let r = plan(Material::Grass, s.slots[slot]).unwrap().ticks as u16;
        mine_to_end(&mut s, &mut w, c, slot, r);
        assert_eq!(s.slots[slot].unwrap().wear, 1);
        assert_eq!(s.pickup(c.map(|x| x as f32 + 0.5), 10), 1);
        assert_eq!(s.count(Item::Named("minecraft:dirt")), 1);
        s.save(&w, &path).unwrap();
        let expected = std::fs::read(&path).unwrap();
        for _ in 0..2 {
            let (w, s) = Survival::open(&path).unwrap();
            assert_eq!(s.slots[slot].unwrap().wear, 1);
            assert_eq!(s.count(Item::Named("minecraft:dirt")), 1);
            assert!(!w.solid(c));
            s.save(&w, &path).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), expected);
        }
    }
}
