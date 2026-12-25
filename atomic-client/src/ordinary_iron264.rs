//! Narrow ordinary iron-ore / verified pickaxe admission, not generic worldgen.
//! Iron ore table mcmeta 7161196877ca83314bf2ebf209f4def73fe0456f,
//! Minestom 26.4-rv1 (whole block-table structural equality, atomic264_loot.py).
//! Both canonical table hashes are 5454d5a5...c933c. Only unenchanted,
//! non-explosion break with known harvest eligibility is supported.
use crate::{
    catalog::{Item, catalog},
    harvest264::{HarvestPlan, dry_plan},
    survival::Stack,
};

const IRON_ORE_TABLE: &str = "minecraft:blocks/iron_ore";
const IRON_ORE_HASH: &str = "5454d5a53f6ec0c1e21328454028c3ad55c5296008b1135f3e9054997c6c933c";

pub(super) fn named_pick(item: Option<Item>) -> bool {
    matches!(
        item,
        Some(Item::Named(
            "minecraft:copper_pickaxe"
                | "minecraft:iron_pickaxe"
                | "minecraft:golden_pickaxe"
                | "minecraft:diamond_pickaxe"
                | "minecraft:netherite_pickaxe"
        ))
    )
}

pub(super) fn plan(block: &str, held: Option<Stack>) -> Result<HarvestPlan, String> {
    // Deliberately do not infer "pickaxe capability" from an arbitrary named
    // item's durability. Unsupported equipped tools fail closed.
    if held.is_some_and(|s| {
        !matches!(s.item, Item::WoodenPickaxe | Item::StonePickaxe) && !named_pick(Some(s.item))
    }) {
        return Err("Ordinary iron harvest: held item/tool context is unsupported".into());
    }
    let held_key = held.map(|s| catalog().item(s.item).java_key.as_str());
    dry_plan(block, held_key, held.map_or(0, |s| s.wear))
}

pub(super) fn raw_iron_drop() -> Result<(Item, u8), String> {
    let table = crate::loot264::index()
        .table(IRON_ORE_TABLE)
        .ok_or("Missing pinned iron ore table")?;
    // The full canonical hash covers both alternatives, the silk predicate,
    // the fortune ore_drops modifier, and explosion_decay. A plain stack has
    // no enchantments and this path is a direct player break, never explosion.
    if table.sha256 != IRON_ORE_HASH {
        return Err("Unrecognized 26.4 iron ore loot table".into());
    }
    let item = catalog()
        .item_from_java("minecraft:raw_iron")
        .ok_or("Missing raw iron registry item")?;
    if item != Item::RawIron {
        return Err("Unrecognized raw iron mapping".into());
    }
    Ok((item, 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Material, World,
        survival::{Mining, Survival},
    };
    #[test]
    fn legacy_named_iron_pick_migrates_on_first_real_wear_and_preserves_backup() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("survival.json");
        let mut w = World::starter();
        let mut s = Survival::new();
        let target = [0, 1, 2];
        assert!(w.place(target, Material::Stone));
        let pick = catalog().item_from_java("minecraft:iron_pickaxe").unwrap();
        assert_eq!(s.add(pick, 1), 0);
        // Existing v8 inventory already allowed registry wear. This represents
        // a legitimate old worn item, not an item grant in the production path.
        s.slots[0].as_mut().unwrap().wear = 249;
        s.save(&w, &p).unwrap();
        let old = std::fs::read(&p).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&old).unwrap()["version"],
            8
        );
        let (mut w, mut s) = Survival::open(&p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), old);
        assert_eq!(s.slots[0].unwrap().wear, 249);
        assert_eq!(
            s.mine(&mut w, Some(target), true, 0, 7),
            Mining::Progress(7, 8)
        );
        assert_eq!(s.mine(&mut w, Some(target), true, 0, 1), Mining::Broken);
        assert!(s.slots[0].is_none());
        assert_eq!(s.pickup(target.map(|n| n as f32 + 0.5), 10), 1);
        assert_eq!(s.count(Item::Cobblestone), 1);
        s.save(&w, &p).unwrap();
        let normalized = std::fs::read(&p).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&normalized).unwrap()["version"],
            10
        );
        let backup = d.path().join("survival.pre-iron-v10.json");
        assert_eq!(std::fs::read(&backup).unwrap(), old);
        for _ in 0..2 {
            let (w, s) = Survival::open(&p).unwrap();
            assert_eq!(s.count(pick), 0);
            assert_eq!(s.count(Item::Cobblestone), 1);
            assert!(s.slots.iter().flatten().all(|stack| stack.item != pick));
            assert!(!w.solid(target));
            s.save(&w, &p).unwrap();
            assert_eq!(std::fs::read(&p).unwrap(), normalized);
        }
        let restored = d.path().join("restored.json");
        std::fs::copy(&backup, &restored).unwrap();
        let (w, s) = Survival::open(&restored).unwrap();
        assert!(w.solid(target));
        assert_eq!(s.slots[0].unwrap().wear, 249);
        assert_eq!(std::fs::read(&restored).unwrap(), old);
        assert_eq!(std::fs::read(&p).unwrap(), normalized);
    }

    #[test]
    fn airborne_exact_iron_harvest_fails_without_edit_or_wear_and_resets_progress() {
        let (mut w, mut s) = Survival::new_ordinary();
        let cell = [6, 1, 1];
        s.add(Item::StonePickaxe, 1);
        assert_eq!(
            s.mine_with_grounded(&mut w, Some(cell), true, 0, 22, true),
            Mining::Progress(22, 23)
        );
        assert!(matches!(
            s.mine_with_grounded(&mut w, Some(cell), true, 0, 100, false),
            Mining::Failed(_)
        ));
        assert_eq!(w.material(cell), Some(Material::IronOre));
        assert!(s.drops.is_empty());
        assert_eq!(s.slots[0].unwrap().wear, 0);
        assert_eq!(
            s.mine_with_grounded(&mut w, Some(cell), true, 0, 1, true),
            Mining::Progress(1, 23)
        );
        assert_eq!(
            s.mine_with_grounded(&mut w, Some(cell), true, 0, 22, true),
            Mining::Broken
        );
        assert_eq!(s.slots[0].unwrap().wear, 1);
    }

    #[test]
    fn ordinary_starter_short_press_changes_no_bytes_or_drops_then_breaks_only_after_60_ticks() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("survival.json");
        let (mut w, mut s) = Survival::open(&p).unwrap();
        let cells = [[0, 1, 2], [0, 1, 3], [0, 2, 4], [4, 1, 1], [5, 1, 1]];
        let first = cells[2];
        s.save(&w, &p).unwrap();
        let before = std::fs::read(&p).unwrap();
        let actual: serde_json::Value = serde_json::from_slice(&before).unwrap();
        let mut wood: Vec<_> = actual["world"]["materials"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|pair| pair[1] == "wood")
            .map(|pair| serde_json::from_value::<[i32; 3]>(pair[0].clone()).unwrap())
            .collect();
        wood.sort();
        assert_eq!(wood, cells);
        assert_eq!(
            s.mine(&mut w, Some(first), true, 0, 16),
            Mining::Progress(16, 60)
        );
        assert_eq!(
            s.mine(&mut w, Some(first), true, 0, 43),
            Mining::Progress(59, 60)
        );
        assert!(s.drops.is_empty());
        assert_eq!(s.count(Item::Log), 0);
        s.save(&w, &p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), before);
        assert_eq!(s.mine(&mut w, Some(first), true, 0, 1), Mining::Broken);
        assert_eq!(s.drops.len(), 1);
        assert!(!w.solid(first));
        for cell in cells.into_iter().filter(|c| *c != first) {
            assert_eq!(w.material(cell), Some(Material::Wood));
        }
        assert_eq!(s.pickup([0.5, 1.0, 5.5], 10), 1);
        assert_eq!(s.count(Item::Log), 1);
        assert!(s.drops.is_empty());
    }

    #[test]
    fn v10_first_log_axis_backup_is_exact_and_retains_new_ore() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("survival.json");
        let (mut w, mut s) = Survival::open(&p).unwrap();
        assert_eq!(s.mine(&mut w, Some([0, 2, 4]), true, 8, 60), Mining::Broken);
        assert_eq!(s.pickup([0.5, 1.0, 5.5], 10), 1);
        s.save(&w, &p).unwrap();
        let before = std::fs::read(&p).unwrap();
        assert!(s.place_against(&mut w, [0, 1, 4], [0, 1, 3], 0));
        s.save(&w, &p).unwrap();
        assert_eq!(
            std::fs::read(d.path().join("survival.pre-v3.json")).unwrap(),
            before
        );
        let (w, s) = Survival::open(&p).unwrap();
        assert_eq!(w.wood_axis([0, 1, 4]), Some(crate::Axis::Z));
        assert_eq!(w.material([6, 1, 2]), Some(Material::IronOre));
        assert_eq!(s.count(Item::Log), 0);
    }

    #[test]
    fn new_normal_ore_schema_cannot_be_read_as_old_or_mine() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("survival.json");
        let (w, s) = Survival::open(&p).unwrap();
        assert_eq!(w.material([6, 1, 2]), Some(Material::IronOre));
        s.save(&w, &p).unwrap();
        let old = std::fs::read(&p).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&old).unwrap()["version"],
            10
        );
        // v11 is now an admitted superschema; v12 remains unknown.
        for version in [1, 8, 9, 12, 255] {
            let mut raw: serde_json::Value = serde_json::from_slice(&old).unwrap();
            raw["version"] = version.into();
            let bytes = serde_json::to_vec(&raw).unwrap();
            std::fs::write(&p, &bytes).unwrap();
            assert!(Survival::open(&p).is_err());
            assert!(s.save(&w, &p).is_err());
            assert_eq!(std::fs::read(&p).unwrap(), bytes);
        }
        std::fs::write(&p, &old).unwrap();
        assert!(Survival::open_mode(&p, true, None).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), old);
    }

    #[test]
    fn ordinary_iron_gui_corridor_uses_same_actual_rays_as_native_script() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("survival.json");
        // Controlled same corridor as the Windows native clicks. See .github/atomic-iron264.ps1.
        let fixture=br#"{"version":10,"world":{"version":2,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,2],[0,1,3]],"materials":[[[0,0,1],"stone"],[[0,0,2],"iron_ore"],[[0,1,2],"iron_ore"],[[0,1,3],"iron_ore"]]},"slots":[{"item":"atomic:stone_pickaxe","count":1,"wear":0},{"item":"atomic:furnace","count":1,"wear":0},{"item":"atomic:crafting_table","count":1,"wear":0},{"item":"atomic:planks","count":2,"wear":0},{"item":"atomic:stick","count":2,"wear":0},null,null,null,null],"drops":[]}"#;
        std::fs::write(&p, fixture).unwrap();
        let (mut w, mut s) = Survival::open(&p).unwrap();
        let player = crate::movement::Player::spawn(&w);
        let look = [0., (-0.55_f64).sin(), -0.55_f64.cos()];
        let aim = |w: &World| {
            crate::slab_practice::select(w, player.eye().to_array().map(f64::from), look, 5.)
                .unwrap()
        };
        for cell in [[0, 1, 3], [0, 1, 2], [0, 0, 2]] {
            let target = aim(&w);
            assert_eq!(target.cell, cell);
            assert_eq!(s.mine(&mut w, Some(cell), true, 0, 23), Mining::Broken);
            assert_eq!(s.pickup(player.position().to_array(), 10), 1);
        }
        let target = aim(&w);
        assert_eq!(target.cell, [0, 0, 1]);
        let face = target.hit.face.unwrap();
        let mut place = target.cell;
        place[face.axis] += if face.positive { 1 } else { -1 };
        assert_eq!(place, [0, 0, 2]);
        assert!(player.can_place(place));
        assert!(s.place_against(&mut w, place, target.cell, 1));
        assert_eq!(aim(&w).cell, place);
        assert_eq!(s.count(Item::RawIron), 3);
        assert_eq!(s.slots[0].unwrap().wear, 3);
    }
}
