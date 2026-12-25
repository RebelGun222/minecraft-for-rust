//! All stochastic blocks go through the ordinary controller using actual
//! player ray, body collision support and placed anchors. Inventory stock
//! is explicit prepared fixture only (not a fresh-world acquisition claim).
use super::*;
use crate::{BlockAt, movement::Player, ore_rng264::OreRng};
use macroquad::prelude::Vec3;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
fn item(k: &str) -> Item {
    catalog().item_from_java(k).unwrap()
}
fn ray(w: &World, p: &Player, c: Cell) -> crate::Target {
    let dir = Vec3::from_array(c.map(|v| v as f32 + 0.5)) - p.eye();
    crate::hit(w, p.eye().to_array(), dir.to_array(), 5.).expect("real ray")
}
fn grounded(w: &World, p: &Player) -> bool {
    !p.flying
        && p.body().is_some_and(|b| {
            crate::geometry::resolve::resolve(w, &b, [0., -0.001, 0.], false, 0.)[1] > -0.00005
        })
}
const TARGET: Cell = [1, 1, 5];
const ANCHOR: Cell = [1, 0, 5];
fn place(w: &mut World, s: &mut Survival, p: &Player, key: &str) {
    assert!(grounded(w, p));
    let found = ray(w, p, ANCHOR);
    assert_eq!(found, (ANCHOR, Some(TARGET)));
    assert!(p.can_place(TARGET));
    assert!(
        s.slots[8].is_none(),
        "fixture must not overwrite earned stock"
    );
    s.slots[8] = Some(Stack {
        item: item(key),
        count: 1,
        wear: 0,
    });
    assert!(s.place_against(w, TARGET, found.0, 8));
    assert!(s.slots[8].is_none());
    assert_eq!(ray(w, p, TARGET).0, TARGET);
    assert!(matches!(w.block_at(TARGET),Some(BlockAt::Shared(c))if c.java_key()==key));
}
fn actual_ray_mine(w: &mut World, s: &mut Survival, p: &Player, slot: usize, ticks: u16) -> Mining {
    let hit = ray(w, p, TARGET);
    assert_eq!(hit.0, TARGET);
    assert!(grounded(w, p));
    s.mine_with_grounded(w, Some(hit.0), true, slot, ticks, true)
}
fn save_header(bytes: &[u8]) -> Value {
    let d: Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(d["version"], 16);
    assert_eq!(d["world"]["version"], 13);
    assert_eq!(
        d["world"]["survival_format"],
        crate::ore_geology264::STOCHASTIC_MARKER
    );
    assert!(d["stochastic_ore_rng"].is_object());
    d
}
#[test]
fn prepared_four_ore_controller_replays_true_counts_rng_capacity_reopen_and_wrong_tools() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v16.json");
    let (mut w, mut s) = Survival::new_ordinary_v16().unwrap();
    let p = Player::spawn(&w);
    assert!(grounded(&w, &p));
    assert!(s.slots.iter().all(Option::is_none));
    let initial_rng = s.stochastic_ore_rng.unwrap();
    // Prepared legitimate inventory, no hidden production give or cheat code.
    s.slots[0] = Some(Stack {
        item: Item::StonePickaxe,
        count: 1,
        wear: 0,
    });
    s.slots[1] = Some(Stack {
        item: Item::WoodenPickaxe,
        count: 1,
        wear: 0,
    });
    place(&mut w, &mut s, &p, "minecraft:copper_ore");
    let wrong =
        crate::ordinary_stochastic_ore264::plan("minecraft:copper_ore", s.slots[1]).unwrap();
    assert!(!wrong.can_harvest);
    assert_eq!(
        actual_ray_mine(&mut w, &mut s, &p, 1, wrong.ticks as u16),
        Mining::Broken
    );
    assert!(!w.solid(TARGET) && s.drops.is_empty());
    assert_eq!(s.slots[1].unwrap().wear, 1);
    assert_eq!(s.stochastic_ore_rng, Some(initial_rng));
    assert_eq!(
        s.mine_with_grounded(&mut w, None, false, 1, 0, true),
        Mining::Idle
    );
    // Independent donor reference's first six bounded tickets, combined
    // with independently verified 26.4 quantity outcomes of both families.
    let stages = [
        ("minecraft:copper_ore", "minecraft:raw_copper", 2u8),
        ("minecraft:lapis_ore", "minecraft:lapis_lazuli", 4),
        ("minecraft:deepslate_copper_ore", "minecraft:raw_copper", 2),
        ("minecraft:deepslate_lapis_ore", "minecraft:lapis_lazuli", 4),
        ("minecraft:copper_ore", "minecraft:raw_copper", 5),
        ("minecraft:lapis_ore", "minecraft:lapis_lazuli", 8),
    ];
    let donor = include_str!("../../tools/ore-rng264/reference.txt");
    let mut trace = donor.lines().skip(1);
    for (i, (key, out, n)) in stages.into_iter().enumerate() {
        let p = Player::spawn(&w);
        place(&mut w, &mut s, &p, key);
        let rng = s.stochastic_ore_rng.unwrap();
        let plan = crate::ordinary_stochastic_ore264::plan(key, s.slots[0]).unwrap();
        assert!(plan.can_harvest && plan.wear == 1 && plan.ticks > 1);
        assert!(matches!(
            actual_ray_mine(&mut w, &mut s, &p, 0, 1),
            Mining::Progress(1, _)
        ));
        assert_eq!(s.stochastic_ore_rng, Some(rng));
        assert!(s.drops.is_empty() && w.solid(TARGET));
        // Release and partial airborne work must not consume any random draw.
        assert_eq!(
            s.mine_with_grounded(&mut w, None, false, 0, 0, true),
            Mining::Idle
        );
        assert_eq!(
            s.mine_with_grounded(&mut w, Some(TARGET), true, 0, 1, false),
            Mining::Progress(1, plan.airborne_ticks as u16)
        );
        assert!(w.solid(TARGET) && s.drops.is_empty());
        assert_eq!(s.mine(&mut w, Some(TARGET), false, 0, 0), Mining::Idle);
        assert_eq!(s.stochastic_ore_rng, Some(rng));
        let wear = s.slots[0].unwrap().wear;
        let before = s.count(item(out));
        if i == 0 {
            let filler = Drop {
                cell: [0, 1, 5],
                item: Item::Cobblestone,
                count: 1,
                age: 0,
            };
            s.drops.resize(MAX_DROPS, filler);
            assert_eq!(
                actual_ray_mine(&mut w, &mut s, &p, 0, plan.ticks as u16),
                Mining::Progress(plan.ticks as u16, plan.ticks as u16)
            );
            assert_eq!(s.slots[0].unwrap().wear, wear);
            assert_eq!(s.stochastic_ore_rng, Some(rng));
            assert!(w.solid(TARGET));
            s.drops.clear();
            assert_eq!(actual_ray_mine(&mut w, &mut s, &p, 0, 0), Mining::Broken);
        } else {
            for _ in 1..plan.ticks {
                assert!(matches!(
                    actual_ray_mine(&mut w, &mut s, &p, 0, 1),
                    Mining::Progress(_, _)
                ));
                assert_eq!(s.stochastic_ore_rng, Some(rng));
            }
            assert_eq!(actual_ray_mine(&mut w, &mut s, &p, 0, 1), Mining::Broken);
        }
        assert_eq!(s.slots[0].unwrap().wear, wear + 1);
        assert!(!w.solid(TARGET));
        assert_ne!(s.stochastic_ore_rng, Some(rng));
        assert_eq!(s.drops.len(), 1);
        assert_eq!(
            (s.drops[0].cell, s.drops[0].item, s.drops[0].count),
            (TARGET, item(out), n)
        );
        s.save(&w, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let persisted = save_header(&bytes);
        let row = trace.next().unwrap().split_whitespace().collect::<Vec<_>>();
        assert_eq!(persisted["stochastic_ore_rng"]["lo"], row[2]);
        assert_eq!(persisted["stochastic_ore_rng"]["hi"], row[3]);
        assert_eq!(persisted["drops"][0]["count"], n);
        // Actual save+reopen while multi-item loose stack is still on ground.
        (w, s) = Survival::open(&path).unwrap();
        assert!(!w.solid(TARGET) && s.drops.len() == 1);
        assert_eq!(s.drops[0].count, n);
        s.save(&w, &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let p = Player::spawn(&w);
        assert_eq!(s.pickup(p.position().to_array(), 9), 0);
        assert_eq!(s.pickup(p.position().to_array(), 1), u16::from(n));
        assert_eq!(s.count(item(out)), before + u16::from(n));
        assert!(s.drops.is_empty());
    }
    assert_eq!(s.count(item("minecraft:raw_copper")), 9);
    assert_eq!(s.count(item("minecraft:lapis_lazuli")), 16);
    assert_eq!(s.experience_total, 0, "ore XP still unverified");
    s.save(&w, &path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    for _ in 0..2 {
        let (w, s) = Survival::open(&path).unwrap();
        assert_eq!(s.slots[0].unwrap().wear, 6);
        s.save(&w, &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn v12_to_v15_exact_old_bytes_and_v16_corrupt_downgrade_never_replace_existing() {
    let dir = tempfile::tempdir().unwrap();
    // Real v12 prepared native fixture; v13 created by actual placement.
    let old12=br#"{"version":12,"world":{"version":9,"survival_format":"atomic-survival-shared-v12","blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[2,0,4],[2,1,4]],"shared_cubes":[[[2,1,4],"atomic:stone_bricks"]]},"slots":[{"item":"minecraft:birch_planks","count":2,"wear":0},{"item":"minecraft:wooden_axe","count":1,"wear":5},null,null,null,null,null,null,null],"drops":[]}"#;
    let p12 = dir.path().join("old12.json");
    std::fs::write(&p12, old12).unwrap();
    let (w12, s12) = Survival::open(&p12).unwrap();
    s12.save(&w12, &p12).unwrap();
    assert_eq!(std::fs::read(&p12).unwrap(), old12);
    let p13 = dir.path().join("old13.json");
    std::fs::write(&p13, old12).unwrap();
    let (mut w13, mut s13) = Survival::open(&p13).unwrap();
    assert!(s13.place_against(&mut w13, [0, 1, 2], [0, 0, 2], 0));
    s13.save(&w13, &p13).unwrap();
    assert_eq!(
        std::fs::read(dir.path().join("old13.pre-shared-v13.json")).unwrap(),
        old12
    );
    let bytes13 = std::fs::read(&p13).unwrap();
    let p14 = dir.path().join("v14.json");
    let (w14, s14) = Survival::new_ordinary_v14().unwrap();
    s14.save(&w14, &p14).unwrap();
    let bytes14 = std::fs::read(&p14).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes14)),
        "a3cecd472b08728398877b250d874a68a02c28e64c130deba373ab56d0f90b8d"
    );
    let p15 = dir.path().join("v15.json");
    let (w15, s15) = Survival::new_ordinary_v15().unwrap();
    s15.save(&w15, &p15).unwrap();
    let bytes15 = std::fs::read(&p15).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes15)),
        "83fe7ac3c3f4a710e9c94dd1f563dd53c47f076c7dea87e332bdf62a696d9b40"
    );
    let p16 = dir.path().join("v16.json");
    let (w16, s16) = Survival::new_ordinary_v16().unwrap();
    s16.save(&w16, &p16).unwrap();
    let bytes16 = std::fs::read(&p16).unwrap();
    assert!(bytes16.len() < 4 * 1024 * 1024);
    let d16 = save_header(&bytes16);
    for (old, expected) in [
        (&p12, old12.as_slice()),
        (&p13, bytes13.as_slice()),
        (&p14, bytes14.as_slice()),
        (&p15, bytes15.as_slice()),
    ] {
        let (mut w, s) = Survival::open(old).unwrap();
        assert!(s.stochastic_ore_rng.is_none() && !w.stochastic_ore_geology);
        assert!(s.save(&w, &p16).is_err());
        assert!(s16.save(&w16, old).is_err());
        s.save(&w, old).unwrap();
        assert_eq!(std::fs::read(old).unwrap(), expected);
        // Old world cannot acquire new cube through even a direct ordinary
        // world placement helper; no hidden v15 backdoor.
        let cube = crate::ordinary_stochastic_ore264::cube("minecraft:copper_ore").unwrap();
        assert!(!w.place_shared_against([0, 1, 5], [0, 0, 5], cube));
    }
    assert_eq!(std::fs::read(&p16).unwrap(), bytes16);
    let mut badcases = vec![];
    let mut raw = d16.clone();
    raw.as_object_mut().unwrap().remove("stochastic_ore_rng");
    badcases.push(raw);
    let mut raw = d16.clone();
    raw["stochastic_ore_rng"] = json!({"lo":"0000000000000000","hi":"0000000000000000"});
    badcases.push(raw);
    let mut raw = d16.clone();
    raw["stochastic_ore_rng"]["lo"] = json!("nothex");
    badcases.push(raw);
    let mut raw = d16.clone();
    raw["version"] = json!(15);
    badcases.push(raw);
    let mut raw = d16.clone();
    raw["world"]["version"] = json!(12);
    badcases.push(raw);
    let mut raw = d16.clone();
    raw["world"]["survival_format"] = json!(crate::ore_geology264::MARKER);
    badcases.push(raw);
    let mut raw = d16.clone();
    raw["drops"] = json!([{"cell":[0,1,5],"item":"minecraft:raw_copper","count":6,"age":0}]);
    badcases.push(raw);
    let mut raw = d16.clone();
    raw["drops"] = json!([{"cell":[0,1,5],"item":"minecraft:iron_ingot","count":2,"age":0}]);
    badcases.push(raw);
    let mut raw: Value = serde_json::from_slice(&bytes15).unwrap();
    raw["stochastic_ore_rng"] = serde_json::to_value(OreRng::fresh(42)).unwrap();
    badcases.push(raw);
    let mut raw: Value = serde_json::from_slice(&bytes15).unwrap();
    raw["world"]["shared_cubes"]
        .as_array_mut()
        .unwrap()
        .push(json!([[0, 0, 5], "atomic:lapis_ore"]));
    badcases.push(raw);
    for (i, raw) in badcases.into_iter().enumerate() {
        let path = dir.path().join(format!("bad-{i}.json"));
        let b = serde_json::to_vec(&raw).unwrap();
        std::fs::write(&path, &b).unwrap();
        assert!(Survival::open(&path).is_err(), "bad case {i}");
        assert!(s16.save(&w16, &path).is_err(), "bad save case {i}");
        assert_eq!(std::fs::read(&path).unwrap(), b);
    }
}
