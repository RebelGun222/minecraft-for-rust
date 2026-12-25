use super::{Editor, Slot as TSlot};
use crate::{
    Cell, Material,
    catalog::{Item, Station, catalog},
    normal_crafting::{Crafting, Mouse, Slot as CSlot},
    survival::{Mining, Survival},
};
fn item(k: &str) -> Item {
    catalog().item_from_java(k).unwrap()
}
fn hot(s: &Survival, item: Item) -> usize {
    s.slots
        .iter()
        .position(|v| v.is_some_and(|x| x.item == item))
        .unwrap()
}
fn craft(s: &mut Survival, station: Station, ing: &[(Item, &[usize])], out: Item, amount: u8) {
    let mut e = Crafting::new(s, station);
    for &(i, positions) in ing {
        let n = e
            .hot
            .iter()
            .position(|v| v.is_some_and(|x| x.item == i))
            .unwrap();
        e.click(CSlot::Hot(n), Mouse::Left).unwrap();
        for &c in positions {
            e.click(CSlot::Ingredient(c), Mouse::Right).unwrap();
        }
        if e.cursor().is_some() {
            e.click(CSlot::Hot(n), Mouse::Left).unwrap();
        }
    }
    let p = e.preview().unwrap();
    assert_eq!((p.item, p.count), (out, amount));
    e.click(CSlot::Output, Mouse::Left).unwrap();
    e.close(s).unwrap();
}
fn smelt(s: &mut Survival, cell: Cell, input: Item, output: Item, count: u8) {
    let n = hot(s, input);
    let mut e = Editor::new(cell);
    e.click(s, TSlot::Hot(n), Mouse::Left).unwrap();
    e.click(s, TSlot::Input, Mouse::Left).unwrap();
    if s.thermal[&cell].burn() == 0 {
        let fuel = hot(s, Item::Planks);
        e.click(s, TSlot::Hot(fuel), Mouse::Left).unwrap();
        e.click(s, TSlot::Fuel, Mouse::Left).unwrap();
    }
    e.close(s).unwrap();
    assert_eq!(s.tick_thermal(u16::from(count) * 200), usize::from(count));
    let mut e = Editor::new(cell);
    e.click_with_roll(s, TSlot::Output, Mouse::Left, || 0.)
        .unwrap();
    e.close(s).unwrap();
    assert_eq!(s.count(output), u16::from(count));
}
// Shared real empty-inventory bootstrap; all actions remain the same ordinary
// controllers used by the original stone-brick route (not a prepared fixture).
fn fresh_stone_furnace(p: &std::path::Path) -> (crate::World, Survival, Cell, usize) {
    let (mut w, mut s) = Survival::open(p).unwrap();
    assert!(s.slots.iter().all(Option::is_none));
    for c in [[0, 2, 4], [0, 1, 3], [0, 1, 2], [4, 1, 1], [5, 1, 1]] {
        assert_eq!(s.mine(&mut w, Some(c), true, 8, u16::MAX), Mining::Broken);
        assert_eq!(s.pickup(c.map(|v| v as f32 + 0.5), 10), 1);
    }
    for _ in 0..5 {
        craft(
            &mut s,
            Station::Hands,
            &[(Item::Log, &[0])],
            Item::Planks,
            4,
        );
    }
    craft(
        &mut s,
        Station::Hands,
        &[(Item::Planks, &[0, 1, 3, 4])],
        Item::Workbench,
        1,
    );
    craft(
        &mut s,
        Station::Hands,
        &[(Item::Planks, &[0, 3])],
        Item::Stick,
        4,
    );
    let b = [0, 1, 5];
    assert!(s.place_against(&mut w, b, [0, 0, 5], hot(&s, Item::Workbench)));
    craft(
        &mut s,
        Station::Workbench,
        &[(Item::Planks, &[0, 1, 2]), (Item::Stick, &[4, 7])],
        Item::WoodenPickaxe,
        1,
    );
    let pick = hot(&s, Item::WoodenPickaxe);
    for c in [
        [0, 0, 2],
        [-1, 0, 2],
        [1, 0, 2],
        [3, 0, 2],
        [3, 0, 3],
        [3, 0, 4],
        [4, 0, 2],
        [4, 0, 3],
        [4, -1, 3],
        [5, 0, 2],
        [5, 0, 3],
        [5, 0, 4],
    ] {
        // Only actual stone cells may be used, no artificial material.
        assert_eq!(
            w.material(c),
            Some(Material::Stone),
            "missing fresh stone {c:?}"
        );
        assert_eq!(
            s.mine(&mut w, Some(c), true, pick, u16::MAX),
            Mining::Broken
        );
        assert_eq!(s.pickup(c.map(|v| v as f32 + 0.5), 10), 1);
    }
    craft(
        &mut s,
        Station::Workbench,
        &[(Item::Cobblestone, &[0, 1, 2, 3, 5, 6, 7, 8])],
        Item::Furnace,
        1,
    );
    let f = [1, 1, 5];
    assert!(s.place_against(&mut w, f, [1, 0, 5], hot(&s, Item::Furnace)));
    (w, s, f, pick)
}
#[test]
fn fresh_smelting_stone_roundtrip_uses_existing_material_and_plain_loot() {
    use crate::{BlockAt, movement::Player};
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("survival.json");
    let (mut w, mut s, f, pick) = fresh_stone_furnace(&p);
    let stone = item("minecraft:stone");
    assert_eq!(catalog().item(stone).place, Some(Material::Stone));
    assert_eq!(s.count(Item::Cobblestone), 4);
    assert_eq!(s.count(stone), 0);
    smelt(&mut s, f, Item::Cobblestone, stone, 4);
    assert_eq!(s.count(Item::Cobblestone), 0);
    s.save(&w, &p).unwrap();
    let before = std::fs::read(&p).unwrap();
    let player = Player::spawn(&w);
    let at = [2, 1, 5];
    let base = [2, 0, 5];
    let side = [2, 1, 6];
    let selected = hot(&s, stone);
    assert!(player.can_place(at));
    assert!(!player.can_place([0, 2, 5])); // actual body inside this occupied column's next cell
    assert!(!s.place_against(&mut w, at, [1, 0, 5], selected)); // diagonal/nonadjacent
    assert!(!s.place_against(&mut w, base, at, selected)); // occupied
    assert!(!s.place_against(&mut w, side, [2, 2, 6], selected)); // missing support
    assert_eq!(s.count(stone), 4);
    assert!(s.place_against(&mut w, at, base, selected));
    assert!(matches!(
        w.block_at(at),
        Some(BlockAt::Legacy(Material::Stone))
    ));
    assert_eq!(w.state_id(at), "default");
    assert_eq!(w.wood_axis(at), None);
    assert!(!s.place_against(&mut w, at, base, selected)); // no overwrite or count loss
    assert_eq!(s.count(stone), 3);
    assert!(player.can_place(side));
    assert!(s.place_against(&mut w, side, at, selected));
    assert!(matches!(
        w.block_at(side),
        Some(BlockAt::Legacy(Material::Stone))
    ));
    assert_eq!(w.state_id(side), "default");
    assert_eq!(w.wood_axis(side), None);
    assert_eq!(s.count(stone), 2);
    s.save(&w, &p).unwrap();
    let placed = std::fs::read(&p).unwrap();
    assert_ne!(placed, before);
    let a: serde_json::Value = serde_json::from_slice(&before).unwrap();
    let b: serde_json::Value = serde_json::from_slice(&placed).unwrap();
    assert_eq!(a["version"], 16);
    assert_eq!(b["version"], a["version"]);
    assert_eq!(b["world"]["version"], a["world"]["version"]);
    assert_eq!(b["world"]["shared_cubes"],a["world"]["shared_cubes"]);
    assert!(!d.path().join("survival.pre-shared-v12.json").exists());
    for _ in 0..2 {
        let (w, s) = Survival::open(&p).unwrap();
        assert_eq!(w.material(at), Some(Material::Stone));
        assert_eq!(w.material(side), Some(Material::Stone));
        assert_eq!(s.count(stone), 2);
        s.save(&w, &p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), placed);
    }
    let (mut w, mut s) = Survival::open(&p).unwrap();
    let wear = s.slots[pick].unwrap().wear;
    let mut receipt = None;
    assert_eq!(
        crate::ordinary_loot264::ordinary_block(&w, at, false, s.slots[pick],
            crate::loot264::HarvestEligibility::ConfirmedEligible, &mut receipt),
        Some(Ok(Some((Item::Cobblestone, 1))))
    );
    if std::env::var("ATOMIC_GUI_PROBE").as_deref() == Ok("1") {
    assert_eq!(receipt.as_deref(), Some("Atomic loot264 program: minecraft:stone state=1 sha256=5debe1f9b49a5f95946cbbe21ac23200990ab68d7da010cbcf1d316cab8946f5 drop=minecraft:cobblestone count=1"));
    } else {
        assert!(receipt.is_none());
    }
    assert_eq!(
        s.mine(&mut w, Some(at), true, pick, 22),
        Mining::Progress(22, 23)
    );
    assert_eq!(s.mine(&mut w, Some(at), true, pick, 1), Mining::Broken);
    assert_eq!(s.slots[pick].unwrap().wear, wear + 1);
    assert_eq!(s.pickup(at.map(|v| v as f32 + 0.5), 10), 1);
    assert_eq!(s.count(Item::Cobblestone), 1);
    let empty = s.slots.iter().position(Option::is_none).unwrap();
    assert_eq!(
        s.mine(&mut w, Some(side), true, empty, 149),
        Mining::Progress(149, 150)
    );
    assert_eq!(s.mine(&mut w, Some(side), true, empty, 1), Mining::Broken);
    assert_eq!(s.pickup(side.map(|v| v as f32 + 0.5), 10), 0);
    assert!(s.drops.is_empty());
    assert_eq!(s.count(Item::Cobblestone), 1);
    assert_eq!(s.count(stone), 2);
    assert_eq!(s.slots[pick].unwrap().wear, wear + 1);
    assert_eq!(w.material(base), Some(Material::Grass));
    assert!(!w.solid(at) && !w.solid(side));
    s.save(&w, &p).unwrap();
    let final_bytes = std::fs::read(&p).unwrap();
    for _ in 0..2 {
        let (w, s) = Survival::open(&p).unwrap();
        assert_eq!(s.count(Item::Cobblestone), 1);
        assert_eq!(s.count(stone), 2);
        assert!(!w.solid(at) && !w.solid(side));
        s.save(&w, &p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), final_bytes);
    }
}
#[test]
fn ordinary_stone_item_does_not_add_a_practice_placement_route() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("mine-practice.json");
    let (mut w, mut s) = Survival::open_mode(&p, true, None).unwrap();
    let stone = item("minecraft:stone");
    // Synthetic invalid-context negative only; practice must not gain this action.
    assert_eq!(s.add(stone, 1), 0);
    let at = [0, 1, 5];
    let base = [0, 0, 5];
    assert!(w.solid(base));
    assert!(!w.solid(at));
    assert!(!s.place_against(&mut w, at, base, hot(&s, stone)));
    assert!(!w.solid(at));
    assert_eq!(s.count(stone), 1);
}
#[test]
fn fresh_smooth_stone_is_a_real_thermal_item_but_not_an_admitted_world_cube() {
    use crate::{ordinary_shared264, shared_cubes::CubeRegistry};
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("survival.json");
    let (mut w, mut s, f, _) = fresh_stone_furnace(&p);
    let stone = item("minecraft:stone");
    let smooth = item("minecraft:smooth_stone");
    assert_eq!(s.count(Item::Cobblestone), 4);
    assert_eq!(s.count(smooth), 0);
    smelt(&mut s, f, Item::Cobblestone, stone, 4);
    smelt(&mut s, f, stone, smooth, 4);
    assert_eq!(s.count(Item::Cobblestone), 0);
    assert_eq!(s.count(stone), 0);
    assert_eq!(s.count(smooth), 4);
    // The existing 99 Creative cubes contain no smooth-stone row or visual.
    // Do not turn a verified inventory result into a fake placed block.
    assert_eq!(CubeRegistry::embedded().len(), 99);
    assert!(
        CubeRegistry::embedded()
            .by_java("minecraft:smooth_stone")
            .is_none()
    );
    assert!(ordinary_shared264::cube("minecraft:smooth_stone").is_none());
    let selected = hot(&s, smooth);
    let next = [2, 1, 5];
    let base = [2, 0, 5];
    assert!(w.solid(base));
    assert!(!w.solid(next));
    assert!(!s.place_against(&mut w, next, base, selected));
    assert_eq!(s.count(smooth), 4);
    assert!(!w.solid(next));
    s.save(&w, &p).unwrap();
    let bytes = std::fs::read(&p).unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 16);
    // v16 intentionally adds 71 natural copper cells to the exact v15 roster.
    // The failed smooth-stone placement must not add ANY of its own keys.
    let saved=doc["world"]["shared_cubes"].as_array().unwrap();
    assert_eq!(saved.len(),3977+71);
    assert_eq!(saved.iter().filter(|row|row[1]=="atomic:copper_ore").count(),71);
    assert!(saved.iter().all(|row|row[1]!="atomic:smooth_stone"));
    assert!(!d.path().join("survival.pre-shared-v12.json").exists());
    for _ in 0..2 {
        let (w, s) = Survival::open(&p).unwrap();
        assert_eq!(s.count(smooth), 4);
        assert!(!w.solid(next));
        s.save(&w, &p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), bytes);
    }
}
#[test]
fn fresh_stone_brick_route_migrates_only_on_placement() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("survival.json");
    // Historical v10 migration fixture, not the current v14 default.
    let (historical, state)=Survival::new_ordinary_legacy();
    state.save(&historical,&p).unwrap();
    let (mut w, mut s, f, pick) = fresh_stone_furnace(&p);
    let stone = item("minecraft:stone");
    let bricks = item("minecraft:stone_bricks");
    smelt(&mut s, f, Item::Cobblestone, stone, 4);
    craft(&mut s, Station::Hands, &[(stone, &[0, 1, 3, 4])], bricks, 4);
    s.save(&w, &p).unwrap();
    let prior = std::fs::read(&p).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&prior).unwrap()["version"],
        10
    );
    let cell = [2, 1, 5];
    let selected = hot(&s, bricks);
    assert!(!s.place_against(&mut w, cell, [1, 0, 5], selected));
    assert_eq!(s.count(bricks), 4);
    assert!(s.place_against(&mut w, cell, [2, 0, 5], selected));
    assert_eq!(s.count(bricks), 3);
    s.save(&w, &p).unwrap();
    assert_eq!(
        std::fs::read(d.path().join("survival.pre-shared-v12.json")).unwrap(),
        prior
    );
    let (mut w, mut s) = Survival::open(&p).unwrap();
    assert_eq!(
        s.mine(
            &mut w,
            Some(cell),
            true,
            hot(&s, Item::WoodenPickaxe),
            u16::MAX
        ),
        Mining::Broken
    );
    assert_eq!(s.pickup(cell.map(|v| v as f32 + 0.5), 10), 1);
    assert_eq!(s.count(bricks), 4);
    assert_eq!(
        s.mine(&mut w, Some(cell), true, pick, u16::MAX),
        Mining::Idle
    );
    let slab = item("minecraft:stone_brick_slab");
    let chis = item("minecraft:chiseled_stone_bricks");
    let cracked = item("minecraft:cracked_stone_bricks");
    craft(&mut s, Station::Workbench, &[(bricks, &[0, 1, 2])], slab, 6);
    craft(&mut s, Station::Hands, &[(slab, &[0, 3])], chis, 1);
    smelt(&mut s, f, bricks, cracked, 1);
    assert!(s.place_against(&mut w, cell, [2, 0, 5], hot(&s, chis)));
    let c2 = [3, 1, 5];
    assert!(s.place_against(&mut w, c2, [3, 0, 5], hot(&s, cracked)));
    s.save(&w, &p).unwrap();
    let bytes = std::fs::read(&p).unwrap();
    for _ in 0..2 {
        let (w, s) = Survival::open(&p).unwrap();
        assert!(w.solid(cell) && w.solid(c2));
        assert_eq!(s.count(chis), 0);
        assert_eq!(s.count(cracked), 0);
        s.save(&w, &p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), bytes);
    }
}

#[test]
fn shared_save_and_mining_boundaries_are_fail_closed() {
    use crate::{BlockAt, ordinary_shared264, shared_cubes::CubeRegistry};
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("survival.json");
    let (mut w, mut s) = Survival::new_ordinary_legacy();
    let registry = CubeRegistry::embedded();
    assert_eq!(registry.entries().count(), 99);
    for cube in registry.entries() {
        let admitted = cube.creative_version() >= 7; // authored distinct 66, 33 neutral placeholders remain denied
        assert_eq!(
            ordinary_shared264::cube(cube.java_key()).is_some(),
            admitted
        );
        if !admitted {
            let i = item(cube.java_key());
            s.slots[0] = Some(crate::survival::Stack {
                item: i,
                count: 1,
                wear: 0,
            });
            assert!(!s.place_against(&mut w, [2, 1, 5], [2, 0, 5], 0));
            assert_eq!(s.slots[0].unwrap().count, 1);
        }
    }
    let b = item("minecraft:stone_bricks");
    let pick = item("minecraft:stone_pickaxe");
    let axe = item("minecraft:wooden_axe");
    // Controlled fixture for tool boundaries, never supplied by starter.
    s.slots[0] = Some(crate::survival::Stack {
        item: b,
        count: 4,
        wear: 0,
    });
    s.slots[1] = Some(crate::survival::Stack {
        item: pick,
        count: 1,
        wear: 130,
    });
    s.slots[2] = Some(crate::survival::Stack {
        item: axe,
        count: 1,
        wear: 0,
    });
    s.save(&w, &p).unwrap();
    let prior = std::fs::read(&p).unwrap();
    let at = [2, 1, 5];
    assert!(s.place_against(&mut w, at, [2, 0, 5], 0));
    assert!(
        matches!(w.block_at(at),Some(BlockAt::Shared(c)) if c.java_key()=="minecraft:stone_bricks")
    );
    s.save(&w, &p).unwrap();
    let valid = std::fs::read(&p).unwrap();
    let base: serde_json::Value = serde_json::from_slice(&valid).unwrap();
    assert_eq!(base["version"], 12);
    assert_eq!(base["world"]["version"], 9);
    assert_eq!(
        base["world"]["survival_format"],
        "atomic-survival-shared-v12"
    );
    assert_eq!(
        std::fs::read(d.path().join("survival.pre-shared-v12.json")).unwrap(),
        prior
    );
    for bad in [0, 1, 2, 3] {
        let mut doc = base.clone();
        match bad {
            0 => doc["version"] = 11.into(),
            1 => doc["world"]["shared_cubes"][0][1] = "atomic:mossy_stone_bricks".into(),
            2 => {
                doc["world"]["version"] = 7.into();
                doc["world"]
                    .as_object_mut()
                    .unwrap()
                    .remove("survival_format");
            }
            _ => doc["world"]["survival_format"] = "atomic-creative-v8".into(),
        }
        let path = d.path().join(format!("bad-{bad}.json"));
        let source = serde_json::to_vec(&doc).unwrap();
        std::fs::write(&path, &source).unwrap();
        assert!(Survival::open(&path).is_err());
        assert!(s.save(&w, &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), source);
    }
    let (mut w, mut s) = Survival::open(&p).unwrap();
    let plan = crate::harvest264::dry_plan(
        "minecraft:stone_bricks",
        Some("minecraft:stone_pickaxe"),
        130,
    )
    .unwrap();
    assert_eq!(
        s.mine(&mut w, Some(at), true, 1, plan.ticks as u16 - 1),
        Mining::Progress(plan.ticks as u16 - 1, plan.ticks as u16)
    );
    assert_eq!(s.slots[1].unwrap().wear, 130);
    assert!(s.drops.is_empty());
    assert_eq!(s.mine(&mut w, Some(at), true, 1, 1), Mining::Broken);
    assert!(s.slots[1].is_none());
    assert_eq!(s.pickup(at.map(|n| n as f32 + 0.5), 10), 1);
    assert_eq!(s.count(b), 4);
    assert_eq!(s.mine(&mut w, Some(at), true, 1, u16::MAX), Mining::Idle);
    assert!(s.place_against(&mut w, at, [2, 0, 5], 0));
    // Already broken pick in an invalid in-memory fixture must fail closed.
    s.slots[1] = Some(crate::survival::Stack {
        item: pick,
        count: 1,
        wear: 131,
    });
    assert!(matches!(
        s.mine(&mut w, Some(at), true, 1, u16::MAX),
        Mining::Failed(_)
    ));
    assert!(w.solid(at));
    assert_eq!(s.slots[1].unwrap().wear, 131);
    assert!(s.drops.is_empty());
    s.slots[1] = None;
    assert_eq!(s.mine(&mut w, Some(at), true, 2, u16::MAX), Mining::Broken);
    assert!(s.drops.is_empty());
    assert_eq!(s.slots[2].unwrap().wear, 1);
    assert_eq!(s.count(b), 3);
    assert!(s.place_against(&mut w, at, [2, 0, 5], 0));
    assert!(matches!(
        s.mine_with_grounded(&mut w, Some(at), true, 1, u16::MAX, false),
        Mining::Failed(_)
    ));
    assert!(w.solid(at));
    assert_eq!(s.mine(&mut w, Some(at), true, 1, u16::MAX), Mining::Broken);
    assert!(s.drops.is_empty());
    assert_eq!(s.count(b), 2);
    // New format persists after the last block is gone.
    s.save(&w, &p).unwrap();
    let bytes = std::fs::read(&p).unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 12);
    assert!(doc["world"].get("shared_cubes").is_none());
    for _ in 0..2 {
        let (w, s) = Survival::open(&p).unwrap();
        assert!(!w.solid(at));
        assert_eq!(s.count(b), 2);
        assert!(s.drops.is_empty());
        s.save(&w, &p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), bytes);
    }
}

/// Resolve every real ray/slot from the same initial bytes sent to Windows.
/// This is distinct from the separate zero-stock ordinary controller replay.
#[test]
fn gui_fixture_smelt_place_break_exact_existing_stone_with_default_ray() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("survival.json");
    std::fs::write(&path, include_bytes!("../../.github/fixtures/return-stone264.json")).unwrap();
    let (mut w, mut s) = Survival::open(&path).unwrap();
    let feet = [0.5, 1., 5.5];
    let hit = |w: &crate::World| crate::hit(w,[0.5,2.62,5.5],[0.,-0.55_f32.sin(),-0.55_f32.cos()],5.).unwrap();
    let cell=[0,1,2];
    let pick=hot(&s,Item::StonePickaxe);
    let stone=item("minecraft:stone");
    assert_eq!(hit(&w).0,cell);
    let mut oven=Editor::new(cell);
    for slot in [TSlot::Hot(1),TSlot::Input,TSlot::Hot(2),TSlot::Fuel] {oven.click(&mut s,slot,Mouse::Left).unwrap();}
    assert_eq!(s.tick_thermal(200),1);
    oven.click_with_roll(&mut s,TSlot::Output,Mouse::Left,|| 0.).unwrap();
    oven.click(&mut s,TSlot::Hot(1),Mouse::Left).unwrap();
    oven.close(&mut s).unwrap();
    assert_eq!(s.count(stone),1);
    assert_eq!(s.slots[1].unwrap().item,stone);
    assert_eq!(s.mine(&mut w,Some(cell),true,pick,u16::MAX),Mining::Broken);
    assert_eq!(s.pickup(feet,10),1);
    assert_eq!(s.count(Item::Furnace),1);
    assert_eq!(hit(&w),([0,0,2],Some(cell)));
    assert!(s.place_against(&mut w,cell,[0,0,2],hot(&s,stone)));
    s.save(&w,&path).unwrap();
    let (mut w,mut s)=Survival::open(&path).unwrap();
    assert_eq!(w.material(hit(&w).0),Some(Material::Stone));
    assert_eq!(s.mine(&mut w,Some(cell),true,pick,u16::MAX),Mining::Broken);
    assert_eq!(s.pickup(feet,10),1);
    assert_eq!(s.count(Item::Cobblestone),1);
    assert_eq!(s.slots[pick].unwrap().wear,7);
    assert_eq!(s.count(stone),0);
    s.save(&w,&path).unwrap();
    for _ in 0..2 {
        let bytes=std::fs::read(&path).unwrap();
        let (w,s)=Survival::open(&path).unwrap();
        assert_eq!(s.count(Item::Furnace),1);assert_eq!(s.count(Item::Cobblestone),1);
        assert!(s.drops.is_empty());assert!(!w.solid(cell));
        s.save(&w,&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(),bytes);
    }
}

#[test]
fn actual_historical_v10_starter_roundtrips_current_writer_without_upgrading() {
    use sha2::{Digest,Sha256};
    let raw=include_bytes!("../../.github/fixtures/frozen-v10-starter-65046de0.json").as_slice();
    assert_eq!(format!("{:x}",Sha256::digest(raw)),
        "b2e8943f7bd5726cb05e79eda7ab577f249bc0febe8f9e7b4d717a3561e0b2a7");
    let temp=tempfile::tempdir().unwrap();
    let save=temp.path().join("survival.json");
    std::fs::write(&save,raw).unwrap();
    for _ in 0..2 {
        let (w,s)=Survival::open(&save).unwrap();
        assert_eq!(w.cells().count(),1035);
        assert!(s.slots.iter().all(Option::is_none) && s.drops.is_empty());
        s.save(&w,&save).unwrap();
        assert_eq!(std::fs::read(&save).unwrap(),raw);
    }
}
