use super::*;
use crate::{geometry::SlabKind, slab_practice};

fn vertical(world: &World, x: i32, z: i32) -> slab_practice::Selected {
    slab_practice::select(
        world,
        [f64::from(x) + 0.5, 4.0, f64::from(z) + 0.5],
        [0., -1., 0.],
        5.,
    )
    .unwrap()
}

#[test]
fn ordinary_survival_places_two_slabs_and_harvests_one_stack_of_two() {
    let tmp = tempfile::tempdir().unwrap();
    let name = tmp.path().join("survival.json");
    let (mut world, mut s) = Survival::open(&name).unwrap();
    let item = Item::CobblestoneSlab;
    assert_eq!(s.add(item, 6), 0);
    assert_eq!(s.add(Item::WoodenPickaxe, 1), 0);
    for (expected, stock) in [(SlabKind::Bottom, 5), (SlabKind::Double, 4)] {
        let ray = vertical(&world, 1, 3);
        assert!(s.place_slab(&mut world, ray, 0, None));
        assert_eq!(world.slab([1, 1, 3]), Some(expected));
        assert_eq!(s.count(item), stock);
    }
    let ray = vertical(&world, 1, 3);
    let actor = crate::geometry::Aabb::FULL.at([1, 2, 3]);
    assert!(!s.place_slab(&mut world, ray, 0, Some(actor)));
    assert_eq!(s.count(item), 4);
    assert_eq!(
        s.mine(&mut world, Some([1, 1, 3]), true, 1, u16::MAX),
        Mining::Broken
    );
    assert_eq!(s.drops.len(), 1);
    assert_eq!((s.drops[0].item, s.drops[0].count), (item, 2));
    assert_eq!(
        s.mine(&mut world, Some([1, 1, 3]), true, 1, u16::MAX),
        Mining::Idle
    );
    assert_eq!(s.drops.len(), 1);
    assert_eq!(s.pickup([1.5, 1.0, 6.0], u16::MAX), 0);
    s.save(&world, &name).unwrap();
    let (world, mut s) = Survival::open(&name).unwrap();
    assert_eq!(world.slab([1, 1, 3]), None);
    assert_eq!(s.drops[0].count, 2);
    assert_eq!(s.pickup([1.5, 1.0, 3.55], u16::MAX), 2);
    assert_eq!(s.pickup([1.5, 1.0, 3.55], u16::MAX), 0);
    assert_eq!(s.count(item), 6);
    s.save(&world, &name).unwrap();
    let (_, checked) = Survival::open(&name).unwrap();
    assert_eq!(checked.count(item), 6);
    assert!(checked.drops.is_empty());
}

#[test]
fn a_single_and_wrong_tool_keep_the_reference_count_and_do_not_create_more_items() {
    let mut w = Survival::starter_world();
    let mut s = Survival::new();
    let item = Item::CobblestoneSlab;
    s.add(item, 6);
    s.add(Item::WoodenPickaxe, 1);
    let a = [2, 1, 3];
    let b = [3, 1, 3];
    for cell in [a, b] {
        let hit = vertical(&w, cell[0], cell[2]);
        assert!(s.place_slab(&mut w, hit, 0, None));
    }
    assert_eq!(s.mine(&mut w, Some(a), true, 1, u16::MAX), Mining::Broken);
    assert_eq!(s.drops.len(), 1);
    assert_eq!(s.drops[0].count, 1);
    assert_eq!(s.mine(&mut w, Some(b), true, 8, u16::MAX), Mining::Broken);
    assert_eq!(s.drops.len(), 1);
    assert_eq!(s.drops[0].cell, a);
    assert_eq!(s.slots[1].unwrap().wear, 1);
    assert_eq!(s.count(item), 4);
}

#[test]
fn ordinary_saved_slabs_are_reopened_and_never_accepted_as_old_or_mine_records() {
    use std::fs;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("survival.json");
    Survival::new().save(&Survival::starter_world(),&path).unwrap();
    let (mut w, mut s) = Survival::open(&path).unwrap();
    s.save(&w, &path).unwrap();
    let original = fs::read(&path).unwrap();
    s.add(Item::CobblestoneSlab, 2);
    let ray = vertical(&w, -1, 3);
    assert!(s.place_slab(&mut w, ray, 0, None));
    s.save(&w, &path).unwrap();
    let candidate = fs::read(&path).unwrap();
    let backup = tmp.path().join("survival.pre-slab-v7.json");
    assert_eq!(fs::read(&backup).unwrap(), original);
    let (w, s) = Survival::open(&path).unwrap();
    assert_eq!(w.slab([-1, 1, 3]), Some(SlabKind::Bottom));
    assert_eq!(s.count(Item::CobblestoneSlab), 1);
    s.save(&w, &path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), candidate);
    assert!(Survival::open_mode(&path, true, None).is_err());
    let mut wrong: serde_json::Value = serde_json::from_slice(&candidate).unwrap();
    wrong["version"] = serde_json::json!(1);
    let damaged = serde_json::to_vec(&wrong).unwrap();
    fs::write(&path, &damaged).unwrap();
    assert!(Survival::open(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), damaged);
    assert_eq!(fs::read(&backup).unwrap(), original);
}

#[test]
fn ordinary_grid_uses_actual_cursor_stacks_and_matches_the_slab_row_automatically() {
    use crate::normal_crafting::{Crafting, Mouse, Slot};
    let mut s = Survival::new();
    s.add(Item::Cobblestone, 3);
    let mut hand = Crafting::new(&s, Station::Hands);
    hand.click(Slot::Hot(0), Mouse::Left).unwrap();
    for i in [0, 1] {
        hand.click(Slot::Ingredient(i), Mouse::Right).unwrap();
    }
    assert!(hand.click(Slot::Ingredient(2), Mouse::Right).is_err());
    assert_eq!(hand.preview(), None);
    hand.close(&mut s).unwrap();
    assert_eq!(s.count(Item::Cobblestone), 3);
    let mut table = Crafting::new(&s, Station::Workbench);
    table.click(Slot::Hot(0), Mouse::Left).unwrap();
    for i in [3, 4, 5] {
        table.click(Slot::Ingredient(i), Mouse::Right).unwrap();
    }
    assert_eq!(
        table.preview(),
        Some(Stack {
            item: Item::CobblestoneSlab,
            count: 6,
            wear: 0
        })
    );
    assert_eq!(s.count(Item::Cobblestone), 3); // draft never consumes a live slot early
    table.click(Slot::Output, Mouse::Left).unwrap();
    assert_eq!(table.cursor().unwrap().count, 6);
    assert!(table.click(Slot::Output, Mouse::Left).is_err());
    table.click(Slot::Hot(1), Mouse::Left).unwrap();
    table.close(&mut s).unwrap();
    assert_eq!(s.count(Item::Cobblestone), 0);
    assert_eq!(s.slots[1].unwrap().count, 6);
    assert_eq!(s.slots[1].unwrap().item, Item::CobblestoneSlab);
}

#[test]
fn ordinary_inventory_returns_worn_gear_and_bootstrap_recipes_have_real_patterns() {
    use crate::normal_crafting::{Crafting, Mouse, Slot};
    let mut s = Survival::new();
    s.add(Item::Log, 1);
    s.add(Item::WoodenPickaxe, 1);
    s.slots[1].as_mut().unwrap().wear = 7;
    let mut craft = Crafting::new(&s, Station::Hands);
    craft.click(Slot::Hot(0), Mouse::Left).unwrap();
    craft.click(Slot::Ingredient(4), Mouse::Left).unwrap();
    assert_eq!(craft.preview().unwrap().item, Item::Planks);
    assert_eq!(craft.preview().unwrap().count, 4);
    craft.click(Slot::Output, Mouse::Left).unwrap();
    for i in [0, 1, 3, 4] {
        craft.click(Slot::Ingredient(i), Mouse::Right).unwrap();
    }
    assert_eq!(craft.preview().unwrap().item, Item::Workbench);
    craft.click(Slot::Output, Mouse::Left).unwrap();
    craft.click(Slot::Bag(26), Mouse::Left).unwrap();
    craft.click(Slot::Hot(1), Mouse::Left).unwrap();
    craft.close(&mut s).unwrap();
    assert_eq!(s.storage[26].unwrap().item, Item::Workbench);
    assert_eq!(s.count(Item::Log), 0);
    assert_eq!(
        s.slots
            .iter()
            .flatten()
            .find(|t| t.item == Item::WoodenPickaxe)
            .unwrap()
            .wear,
        7
    );
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("survival.json");
    s.save(&Survival::starter_world(), &file).unwrap();
    let (_, loaded) = Survival::open(&file).unwrap();
    assert_eq!(loaded.storage[26].unwrap().item, Item::Workbench);
}

#[test]
fn a_full_survival_grid_rejects_an_output_without_losing_ingredients_or_trapping_the_player() {
    use crate::normal_crafting::{Crafting, Mouse, Slot};
    let mut s = Survival::new();
    let log = Some(Stack {
        item: Item::Log,
        count: 64,
        wear: 0,
    });
    s.storage.fill(log);
    s.slots.fill(log);
    s.slots[0] = Some(Stack {
        item: Item::Cobblestone,
        count: 64,
        wear: 0,
    });
    let mut c = Crafting::new(&s, Station::Workbench);
    c.click(Slot::Hot(0), Mouse::Left).unwrap();
    for i in [3, 4, 5] {
        c.click(Slot::Ingredient(i), Mouse::Right).unwrap();
    }
    c.click(Slot::Hot(0), Mouse::Left).unwrap();
    assert_eq!(c.preview().unwrap().count, 6);
    assert!(c.click(Slot::Output, Mouse::Left).is_err());
    assert_eq!(c.preview().unwrap().count, 6);
    c.close(&mut s).unwrap();
    assert_eq!(s.slots[0].unwrap().count, 64);
    assert_eq!(s.count(Item::CobblestoneSlab), 0);
}

#[test]
fn ordinary_grid_uses_admitted_recipe_ids_from_the_data_not_a_ui_list() {
    use crate::normal_crafting::{Crafting, Mouse, Slot};
    let mut s = Survival::new();
    s.add(Item::Cobblestone, 1);
    let mut editor = Crafting::new(&s, Station::Hands);
    editor.click(Slot::Hot(0), Mouse::Left).unwrap();
    editor.click(Slot::Ingredient(0), Mouse::Right).unwrap();
    let mut packet: serde_json::Value =
        serde_json::from_slice(include_bytes!("../assets/normal-survival-slabs-26.3.json"))
            .unwrap();
    packet["recipes"] = serde_json::json!({"minecraft:synthetic_grid_rule":{
        "kind":"shapeless","station":"hand_or_workbench","ingredients":[["minecraft:cobblestone"]],
        "result":{"item":"minecraft:stick","count":1},"remainders":{}
    }});
    let r = RuleSet::parse(&serde_json::to_vec(&packet).unwrap()).unwrap();
    assert_eq!(editor.preview_from(&r).unwrap().unwrap().item, Item::Stick);
    let conflict = packet["recipes"]["minecraft:synthetic_grid_rule"].clone();
    packet["recipes"]["minecraft:synthetic_same_pattern"] = conflict;
    let r = RuleSet::parse(&serde_json::to_vec(&packet).unwrap()).unwrap();
    assert!(editor.preview_from(&r).is_err());
}

#[test]
fn normal_workbench_executes_only_proven_recipes_from_the_bulk_selection() {
    use crate::normal_crafting::{Crafting, Mouse, Slot};
    let ordinary = if let Some(path) = std::env::var_os("ATOMIC_TEST_BULK_DIRECTORY") {
        crate::bulk_catalog::BulkCatalog::load(std::path::Path::new(&path))
            .unwrap()
            .ordinary_rules()
            .unwrap()
    } else {
        RuleSet::parse(include_bytes!("../assets/normal-survival-slabs-26.3.json")).unwrap()
    };
    let mut state = Survival::new();
    assert_eq!(state.add(Item::Cobblestone, 3), 0);
    assert_eq!(state.add(Item::Stick, 2), 0);
    let mut editor = Crafting::with_rules(&state, Station::Workbench, Some(Arc::new(ordinary)));
    editor.click(Slot::Hot(0), Mouse::Left).unwrap();
    for x in 0..3 {
        editor.click(Slot::Ingredient(x), Mouse::Right).unwrap();
    }
    editor.click(Slot::Hot(1), Mouse::Left).unwrap();
    for x in [4, 7] {
        editor.click(Slot::Ingredient(x), Mouse::Right).unwrap();
    }
    assert_eq!(editor.preview().unwrap().item, Item::StonePickaxe);
    editor.click(Slot::Output, Mouse::Left).unwrap();
    assert!(editor.preview().is_none());
    editor.close(&mut state).unwrap();
    assert_eq!(state.count(Item::StonePickaxe), 1);
    assert_eq!(state.count(Item::Cobblestone), 0);
    assert_eq!(state.count(Item::Stick), 0);
}

#[test]
fn windows_survival_corridor_camera_hits_real_bench_floor_and_double_slab_without_changing_pitch() {
    let path = tempfile::tempdir().unwrap();
    let file = path.path().join("survival.json");
    std::fs::write(&file, br#"{"version":1,"world":{"version":2,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,3]],"materials":[[[0,1,3],"crafting_table"]]},"slots":[{"item":"atomic:cobblestone","count":5,"wear":0},{"item":"atomic:wooden_pickaxe","count":1,"wear":0},null,null,null,null,null,null,null],"drops":[]}"#).unwrap();
    let (mut world, mut state) = Survival::open(&file).unwrap();
    let mut player = crate::movement::Player::spawn(&world);
    let look = [0.0, (-0.55_f64).sin(), -0.55_f64.cos()];
    let aim = |world: &World, p: &crate::movement::Player| {
        slab_practice::select(world, p.eye().to_array().map(f64::from), look, 5.).unwrap()
    };
    assert_eq!(aim(&world, &player).cell, [0, 1, 3]);
    assert!(world.set([0, 1, 3], false));
    assert_eq!(aim(&world, &player).cell, [0, 0, 2]);
    assert_eq!(state.add(Item::CobblestoneSlab, 6), 0);
    let plain = aim(&world, &player);
    assert!(state.place_slab(&mut world, plain, 2, player.body()));
    assert_eq!(world.slab([0, 1, 2]), Some(SlabKind::Bottom));
    for _ in 0..14 {
        player.tick_with_half_step(&world, macroquad::prelude::Vec3::NEG_Z, false, 1. / 60.);
    }
    let half = aim(&world, &player);
    assert_eq!(half.cell, [0, 1, 2]);
    assert!(state.place_slab(&mut world, half, 2, player.body()));
    assert_eq!(world.slab([0, 1, 2]), Some(SlabKind::Double));
    assert_eq!(
        state.mine(&mut world, Some([0, 1, 2]), true, 1, 40),
        Mining::Broken
    );
    assert_eq!(state.pickup(player.position().to_array(), 10), 0);
    for _ in 0..26 {
        player.tick_with_half_step(&world, macroquad::prelude::Vec3::NEG_Z, false, 1. / 60.);
    }
    assert_eq!(state.pickup(player.position().to_array(), 10), 2);
}

#[test]
fn crafted_normal_stone_pickaxe_can_be_reopened_after_save() {
    use crate::normal_crafting::{Crafting, Mouse, Slot};
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("survival.json");
    let (world, mut state) = Survival::open(&path).unwrap();
    state.save(&world, &path).unwrap();
    assert_eq!(state.add(Item::Cobblestone, 3), 0);
    assert_eq!(state.add(Item::Stick, 2), 0);
    let mut recipe = Crafting::new(&state, Station::Workbench);
    recipe.click(Slot::Hot(0), Mouse::Left).unwrap();
    for x in 0..3 {
        recipe.click(Slot::Ingredient(x), Mouse::Right).unwrap();
    }
    recipe.click(Slot::Hot(1), Mouse::Left).unwrap();
    for x in [4, 7] {
        recipe.click(Slot::Ingredient(x), Mouse::Right).unwrap();
    }
    recipe.click(Slot::Output, Mouse::Left).unwrap();
    recipe.close(&mut state).unwrap();
    assert_eq!(state.count(Item::StonePickaxe), 1);
    state.save(&world, &path).unwrap();
    let (_, loaded) =
        Survival::open(&path).expect("a legitimately crafted stone pickaxe must reopen");
    assert_eq!(loaded.count(Item::StonePickaxe), 1);
}

#[test]
fn refuses_an_incompatible_inventory_before_overwriting_previous_valid_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("survival.json");
    Survival::new().save(&Survival::starter_world(),&path).unwrap();
    let (world, mut state) = Survival::open(&path).unwrap();
    state.save(&world, &path).unwrap();
    let prev = std::fs::read(&path).unwrap();
    assert_eq!(state.add(Item::Coal, 1), 0);
    assert!(state.save(&world, &path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), prev);
    let (_, reopened) = Survival::open(&path).unwrap();
    assert_eq!(reopened.count(Item::Coal), 0);
}

#[test]
fn existing_819_world_with_worn_stone_pickaxe_opens_without_rewriting() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("survival.json");
    for expected in [1, 7] {
        let w = Survival::starter_world();
        let mut s = Survival::new();
        if expected == 7 {
            assert_eq!(s.add(Item::CobblestoneSlab, 2), 0);
        }
        s.save(&w, &path).unwrap();
        let mut old: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(old["version"], expected);
        let pick = serde_json::json!({"item":"atomic:stone_pickaxe","count":1,"wear":37});
        if expected == 1 {
            old["slots"][0] = pick;
        } else {
            let bag: Vec<_> = (0..STORAGE_COUNT)
                .map(|i| {
                    if i == 12 {
                        pick.clone()
                    } else {
                        serde_json::Value::Null
                    }
                })
                .collect();
            old["storage"] = serde_json::to_value(bag).unwrap();
        }
        let raw = serde_json::to_vec(&old).unwrap();
        std::fs::write(&path, &raw).unwrap();
        let (world, existing) = Survival::open(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), raw);
        assert_eq!(
            w.cells().collect::<Vec<_>>(),
            world.cells().collect::<Vec<_>>()
        );
        let pick = existing
            .slots
            .iter()
            .chain(existing.storage.iter())
            .flatten()
            .find(|stack| stack.item == Item::StonePickaxe)
            .unwrap();
        assert_eq!(pick.wear, 37);
        existing.save(&world, &path).unwrap();
        let (_, again) = Survival::open(&path).unwrap();
        let after = again
            .slots
            .iter()
            .chain(again.storage.iter())
            .flatten()
            .find(|stack| stack.item == Item::StonePickaxe)
            .unwrap();
        assert_eq!(after.wear, 37);
        assert_eq!(
            again.count(Item::CobblestoneSlab),
            if expected == 7 { 2 } else { 0 }
        );
        std::fs::remove_file(&path).unwrap();
    }
}

#[test]
fn every_embedded_normal_recipe_output_and_obtainable_drop_survives_save() {
    let rows: serde_json::Value =
        serde_json::from_slice(include_bytes!("../assets/normal-survival-slabs-26.3.json"))
            .unwrap();
    let folder = tempfile::tempdir().unwrap();
    let w = Survival::starter_world();
    for (name, row) in rows["recipes"].as_object().unwrap() {
        let out = &row["result"];
        let item = catalog()
            .item_from_java(out["item"].as_str().unwrap())
            .unwrap();
        let count = u8::try_from(out["count"].as_u64().unwrap()).unwrap();
        let mut state = Survival::new();
        assert_eq!(state.add(item, count), 0);
        let p = folder
            .path()
            .join(format!("{}.json", name.replace(':', "_")));
        state.save(&w, &p).unwrap_or_else(|e| panic!("{name}: {e}"));
        let (_, after) = Survival::open(&p).unwrap();
        assert_eq!(after.count(item), u16::from(count));
    }
    for (i, (item, count)) in [
        (Item::Log, 1),
        (Item::Planks, 1),
        (Item::Cobblestone, 1),
        (Item::Workbench, 1),
        (Item::CobblestoneSlab, 1),
        (Item::CobblestoneSlab, 2),
    ]
    .into_iter()
    .enumerate()
    {
        let mut s = Survival::new();
        let p = folder.path().join(format!("drop-{i}.json"));
        s.drops.push(Drop {
            cell: [0, 1, 2],
            item,
            count,
            age: 8,
        });
        s.save(&w, &p).unwrap();
        let (_, after) = Survival::open(&p).unwrap();
        assert_eq!(after.drops.len(), 1);
        assert_eq!(
            (
                after.drops[0].item,
                after.drops[0].count,
                after.drops[0].age
            ),
            (item, count, 8)
        );
    }
}

#[test]
fn v8_accepts_registry_items_only_in_ordinary_survival_and_keeps_old_bytes_on_each_failure(){
    let dir=tempfile::tempdir().unwrap();
    let path=dir.path().join("survival.json");
    Survival::new().save(&Survival::starter_world(),&path).unwrap();
    let (w,mut s)=Survival::open(&path).unwrap();
    s.add(Item::Stick,1);
    s.save(&w,&path).unwrap();
    let v1=std::fs::read(&path).unwrap();
    let item=catalog().item_from_java("minecraft:iron_axe").unwrap();
    s.add(item,1);
    s.slots.iter_mut().flatten().find(|q|q.item==item).unwrap().wear=7;
    s.save(&w,&path).unwrap();
    let v8=std::fs::read(&path).unwrap();
    let old=dir.path().join("survival.pre-registry-v8.json");
    assert_eq!(std::fs::read(&old).unwrap(),v1);
    for _ in 0..2 {
        let (w,s)=Survival::open(&path).unwrap(); assert_eq!(s.count(item),1);
        assert!(s.slots.iter().flatten().any(|q|q.item==item && q.wear==7));
        s.save(&w,&path).unwrap(); assert_eq!(std::fs::read(&path).unwrap(),v8);
    }
    assert!(Survival::open_mode(&path,true,None).is_err());
    let original:serde_json::Value=serde_json::from_slice(&v8).unwrap();
    assert_eq!(original["version"],8);
    for (version,key,qty,wear) in [(7,"minecraft:iron_axe",1,7),(8,"minecraft:air",1,0),(8,"minecraft:nonexistent",1,0),
                                   (8,"minecraft:iron_axe",2,7),(8,"minecraft:iron_axe",1,250),(8,"minecraft:oak_log",1,0)]{
        let mut doc=original.clone();doc["version"]=version.into();doc["slots"][1]=serde_json::json!({"item":key,"count":qty,"wear":wear});
        let invalid=serde_json::to_vec(&doc).unwrap();std::fs::write(&path,&invalid).unwrap();
        assert!(Survival::open(&path).is_err(),"{doc}");
        assert!(s.save(&w,&path).is_err());assert_eq!(std::fs::read(&path).unwrap(),invalid);assert_eq!(std::fs::read(&old).unwrap(),v1);
    }
}

#[test]
fn explicit_copy_upgrade_and_restore_never_write_back_to_the_source_world() {
    // All files here are synthetic; never locate or copy a real player's data.
    let tmp=tempfile::tempdir().unwrap();
    let stable=tmp.path().join("stable"); let preview=tmp.path().join("preview");
    std::fs::create_dir(&stable).unwrap(); std::fs::create_dir(&preview).unwrap();
    let src=stable.join("survival.json"); let dst=preview.join("survival.json");
    Survival::new().save(&Survival::starter_world(),&src).unwrap();
    let (w,mut s)=Survival::open(&src).unwrap(); s.add(Item::Stick,2); s.save(&w,&src).unwrap();
    let pristine=std::fs::read(&src).unwrap();
    std::fs::copy(&src,&dst).unwrap();
    let (w,mut copy)=Survival::open(&dst).unwrap();
    let extra=catalog().item_from_java("minecraft:oak_button").unwrap();
    assert_eq!(copy.add(extra,1),0); copy.save(&w,&dst).unwrap();
    let archive=preview.join("survival.pre-registry-v8.json");
    assert_eq!(std::fs::read(&archive).unwrap(),pristine);
    assert_eq!(Survival::open(&dst).unwrap().1.count(extra),1);
    // Rehearse restore on a distinct third file, not even overwriting the migrated copy.
    let restored=preview.join("restore-test.json"); std::fs::copy(&archive,&restored).unwrap();
    let restored_state=Survival::open(&restored).unwrap().1;
    assert_eq!(restored_state.count(Item::Stick),2);assert_eq!(restored_state.count(extra),0);
    assert_eq!(std::fs::read(&src).unwrap(),pristine);
    assert_eq!(std::fs::read(&restored).unwrap(),pristine);
    assert_eq!(std::fs::read_dir(stable).unwrap().count(),1);
}

#[test]
fn ordinary_padded_264_recipes_replay_every_shifted_click_layout() {
    use crate::normal_crafting::{Crafting, Mouse, Slot};
    let rows: &[(&str, &[&str])] = &[
        ("mace", &["heavy_core", "breeze_rod"]),
        ("spyglass", &["amethyst_shard", "copper_ingot", "copper_ingot"]),
        ("creaking_heart", &["pale_oak_log", "resin_block", "pale_oak_log"]),
        ("waxed_chiseled_copper", &["waxed_cut_copper_slab", "waxed_cut_copper_slab"]),
        ("waxed_exposed_chiseled_copper", &["waxed_exposed_cut_copper_slab", "waxed_exposed_cut_copper_slab"]),
        ("waxed_weathered_chiseled_copper", &["waxed_weathered_cut_copper_slab", "waxed_weathered_cut_copper_slab"]),
        ("waxed_oxidized_chiseled_copper", &["waxed_oxidized_cut_copper_slab", "waxed_oxidized_cut_copper_slab"]),
    ];
    let id = |k: &str| catalog().item_from_java(&format!("minecraft:{k}")).unwrap();
    let mut cases = 0;
    for (out, keys) in rows {
        let output = id(out);
        for (station, side) in [(Station::Hands, 2), (Station::Workbench, 3)] {
            if keys.len() > side { continue; }
            for y in 0..=side-keys.len() {
                for x in 0..side {
                    let mut s = Survival::new();
                    for key in *keys { assert_eq!(s.add(id(key), 1), 0); }
                    let mut edit = Crafting::new(&s, station);
                    for (dy, key) in keys.iter().enumerate() {
                        let item = id(key);
                        let hot = s.slots.iter().position(|v| v.is_some_and(|v| v.item == item)).unwrap();
                        edit.click(Slot::Hot(hot), Mouse::Left).unwrap();
                        edit.click(Slot::Ingredient((y+dy)*3+x), Mouse::Right).unwrap();
                        if edit.cursor().is_some() { edit.click(Slot::Hot(hot), Mouse::Left).unwrap(); }
                    }
                    assert_eq!(edit.preview().map(|s| s.item), Some(output), "{out}, side={side}, x={x}, y={y}");
                    edit.click(Slot::Output, Mouse::Left).unwrap();
                    assert!(edit.click(Slot::Output, Mouse::Left).is_err());
                    edit.click(Slot::Hot(8), Mouse::Left).unwrap();
                    edit.close(&mut s).unwrap();
                    assert_eq!(s.count(output), 1);
                    for key in *keys { assert_eq!(s.count(id(key)), 0); }
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 46);
}
