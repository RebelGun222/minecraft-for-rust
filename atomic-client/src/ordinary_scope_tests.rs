//! Prepared dry fixtures for the currently exposed Survival routes.
//! Run with --lib ordinary_scope_tests -- --show-output. These are local
//! measurements; no independent Java capture or fresh-world acquisition.
use super::*;
use crate::{harvest264, movement::Player, registry264::registry, survival_app};
use macroquad::prelude::Vec3;
use std::collections::BTreeSet;

const CELL: Cell = [1, 1, 5];
const FLOOR: Cell = [1, 0, 5];

fn stack(item: Item) -> Stack {
    Stack {
        item,
        count: 1,
        wear: 0,
    }
}

fn roster() -> BTreeSet<&'static str> {
    let mut keys = BTreeSet::from([SLAB_JAVA]);
    for material in Material::CATALOG {
        if material == Material::OakFenceGate || material.is_mineral_cube() {
            continue; // practice only
        }
        let block = catalog()
            .blocks
            .iter()
            .find(|b| b.id == material.catalog_id())
            .unwrap();
        keys.insert(block.java_key.as_str());
    }
    for key in registry().item_keys() {
        if crate::ordinary_shared264::cube(key).is_some()
            || crate::ordinary_ores264::admitted(key)
            || crate::ordinary_stochastic_ore264::admitted(key)
        {
            keys.insert(key);
        }
    }
    keys
}

#[test]
fn instant_cases_and_active_dry_targets_are_disjoint() {
    let facts: serde_json::Value =
        serde_json::from_slice(include_bytes!("../assets/harvest-26.4.json")).unwrap();
    let active = roster();
    let mut instant = 0;
    let mut blocks = BTreeSet::new();
    let mut tools = BTreeSet::new();
    let mut sustained = 0;
    for block in facts["blocks"].as_object().unwrap().keys() {
        for held in std::iter::once(None).chain(
            facts["tools"]
                .as_object()
                .unwrap()
                .keys()
                .map(|k| Some(k.as_str())),
        ) {
            match harvest264::dry_plan(block, held, 0) {
                Ok(_) => sustained += 1,
                Err(reason) => {
                    assert_eq!(reason, "unsupported zero or instant mining progress");
                    assert!(
                        !active.contains(block.as_str()),
                        "instant case entered Survival: {block} {held:?}"
                    );
                    instant += 1;
                    blocks.insert(block);
                    tools.insert(held.unwrap());
                }
            }
        }
    }
    assert_eq!(
        (sustained, instant, blocks.len(), tools.len()),
        (31977, 155, 41, 19)
    );
    println!(
        "scope instant={instant} blocks={} tools={} ordinary_overlap=0",
        blocks.len(),
        tools.len()
    );
}

fn prepare(w: &mut World, s: &mut Survival, key: &str) {
    assert!(!w.solid(CELL));
    match key {
        "minecraft:grass_block" => assert!(w.place(CELL, Material::Grass)),
        SLAB_JAVA => assert!(w.put_cobblestone_slab(CELL, SlabKind::Bottom)),
        _ => {
            s.slots[1] = Some(stack(catalog().item_from_java(key).unwrap()));
            assert!(s.place_against(w, CELL, FLOOR, 1), "{key}");
            assert!(s.slots[1].is_none());
        }
    }
    let actual = match w.block_at(CELL).unwrap() {
        crate::BlockAt::Native(..)=>panic!("legacy scenario unexpectedly used new terrain"),
        crate::BlockAt::Shared(c) => c.java_key(),
        crate::BlockAt::Legacy(_) if w.slab(CELL).is_some() => SLAB_JAVA,
        crate::BlockAt::Legacy(m) => {
            &catalog()
                .state(m.catalog_id(), w.state_id(CELL))
                .unwrap()
                .java_key
        }
    };
    assert_eq!(actual, key);
}

#[test]
fn measured_ordinary_controller_coverage() {
    let keys = roster();
    let tools: Vec<_> = std::iter::once(None)
        .chain(
            registry()
                .item_keys()
                .filter(|k| harvest264::tool(k).is_some())
                .map(Some),
        )
        .collect();
    assert_eq!((keys.len(), tools.len()), (91, 29));
    let (mut w, mut s) = Survival::new_ordinary().unwrap();
    let mut wrong_family = 0;
    let mut complete = 0;
    for &key in &keys {
        for &held in &tools {
            prepare(&mut w, &mut s, key);
            let initial = held.map(|k| stack(catalog().item_from_java(k).unwrap()));
            s.slots[0] = initial;
            let plan = harvest264::dry_plan(key, held, 0).unwrap();
            let t = u16::try_from(plan.ticks).unwrap();
            let rng = s.stochastic_ore_rng;
            let state = s.mine(&mut w, Some(CELL), true, 0, t - 1);
            assert!(w.solid(CELL) && s.drops.is_empty());
            assert_eq!(s.slots[0], initial);
            assert_eq!(s.stochastic_ore_rng, rng);
            assert_eq!(state, Mining::Progress(t - 1, t), "{key} {held:?}");
            assert_eq!(
                s.mine(&mut w, Some(CELL), true, 0, 1),
                Mining::Broken,
                "{key} {held:?}"
            );
            assert!(!w.solid(CELL));
            assert_eq!(
                s.slots[0],
                initial.map(|x| Stack {
                    wear: plan.wear,
                    ..x
                })
            );
            assert_eq!(
                s.drops.len(),
                usize::from(plan.can_harvest),
                "{key} {held:?}"
            );
            if (crate::ordinary_ores264::admitted(key)
                || crate::ordinary_stochastic_ore264::admitted(key)
                || matches!(
                    key,
                    "minecraft:furnace" | "minecraft:blast_furnace" | "minecraft:smoker"
                ))
                && held.is_some_and(|k| harvest264::tool(k).unwrap().family != "pickaxe")
            {
                assert_eq!(plan.speed, 1.0);
                assert!(!plan.can_harvest && s.drops.is_empty());
                assert_eq!(s.slots[0].unwrap().wear, 1);
                assert_eq!(s.stochastic_ore_rng, rng);
                wrong_family += 1;
            }
            if let Some(drop) = s.drops.pop() {
                assert_eq!(drop.cell, CELL);
                assert!(drop.count > 0);
            }
            complete += 1;
        }
    }
    assert_eq!(complete, keys.len() * tools.len());
    assert_eq!(wrong_family, 17 * 21);
    println!(
        "scope ordinary blocks={} tools={} complete={complete} wrong_family={wrong_family}",
        keys.len(),
        tools.len()
    );
}

#[test]
fn rejected_and_last_use_tools_do_not_duplicate_items_or_advance_rng() {
    let (mut w, mut s) = Survival::new_ordinary().unwrap();
    for key in [
        "minecraft:iron_ore",
        "minecraft:deepslate_gold_ore",
        "minecraft:copper_ore",
        "minecraft:furnace",
    ] {
        prepare(&mut w, &mut s, key);
        let rng = s.stochastic_ore_rng;
        let axe = stack(catalog().item_from_java("minecraft:wooden_axe").unwrap());
        let limit = catalog().item(axe.item).durability;
        for bad in [
            Stack { wear: limit, ..axe },
            Stack { count: 0, ..axe },
            Stack { count: 2, ..axe },
            stack(catalog().item_from_java("minecraft:shears").unwrap()),
            stack(catalog().item_from_java("minecraft:wooden_sword").unwrap()),
        ] {
            s.slots[0] = Some(bad);
            assert!(matches!(
                s.mine(&mut w, Some(CELL), true, 0, u16::MAX),
                Mining::Failed(_)
            ));
            assert!(w.solid(CELL) && s.drops.is_empty());
            assert_eq!(s.slots[0], Some(bad));
            assert_eq!(s.stochastic_ore_rng, rng);
        }
        s.slots[0] = Some(Stack {
            wear: limit - 1,
            ..axe
        });
        assert_eq!(
            s.mine(&mut w, Some(CELL), true, 0, u16::MAX),
            Mining::Broken
        );
        assert!(s.slots[0].is_none() && !w.solid(CELL) && s.drops.is_empty());
        assert_eq!(s.stochastic_ore_rng, rng);
    }
}

#[test]
fn movement_and_reach_measurements() {
    let w = World::starter();
    for fps in [10, 20, 30, 60, 90, 120, 144, 240] {
        let mut player = Player::spawn(&w);
        let start = player.position();
        let mut peak = 0.0_f32;
        let mut landing = None;
        let dt = 1. / fps as f32;
        for frame in 1..=fps {
            player.tick_ordinary(&w, Vec3::ZERO, frame == 1, dt);
            peak = peak.max(player.position().y - start.y);
            if survival_app::dry_grounded(&player, &w) && landing.is_none() {
                landing = Some(frame);
            }
        }
        assert!(landing.is_some() && (player.position().y - start.y).abs() < 0.0001);
        assert!(peak > 1.0 && peak < 1.5);
        let mut walks = vec![];
        for dir in [Vec3::X, Vec3::X - Vec3::Z] {
            let mut walker = Player::spawn(&w);
            for _ in 0..fps {
                walker.tick_ordinary(&w, dir, false, dt);
            }
            walks.push(walker.position().distance(start));
        }
        assert!((walks[0] - walks[1]).abs() < 0.001);
        println!(
            "scope fps={fps} peak={peak:.6} first_ground_frame={} walks={walks:?}",
            landing.unwrap()
        );
    }
    for distance in [4.40, 4.50, 4.51, 4.75, 5.0, 5.01] {
        let mut w = World::starter();
        let mut s = Survival::new();
        let cell = [0, 2, 0];
        assert!(w.place(cell, Material::Stone));
        let hit = survival_app::ordinary_target(&w, [0.5, 2.62, 1.0 + distance], [0., 0., -1.])
            .map(|x| x.cell);
        let removed = s.mine(&mut w, hit, true, 0, u16::MAX) == Mining::Broken;
        assert_eq!(hit.is_some(), distance <= 4.5);
        assert_eq!(removed, distance <= 4.5);
        assert_eq!(w.solid(cell), !removed);
        println!("scope distance={distance} removed={removed}");
    }
}

#[test]
fn pickup_geometry_and_lifetime_measurements() {
    let p = registry().entity("minecraft:player").unwrap();
    let item = registry().entity("minecraft:item").unwrap();
    let horizontal = 1. + (p.width + item.width) / 2.;
    let vertical = 0.5 + p.height + item.height / 2.;
    // Center a stationary item at the position rendered by Survival.
    // These points avoid the boundaries and isolate the two axes.
    for what in [Item::Cobblestone, Item::CobblestoneSlab] {
        let mut results = Vec::new();
        for (dx, dy) in [
            (0., 0.5),
            (1.2, 0.5),
            (1.4, 0.5),
            (1.5, 0.5),
            (3., 0.5),
            (0., 2.0),
            (0., 3.0),
        ] {
            let mut s = Survival::new();
            s.drops.push(Drop {
                cell: CELL,
                item: what,
                count: 1,
                age: 0,
            });
            let feet = [1.5 - dx, 1.5 - dy, 5.5];
            let within = dx <= horizontal && dy < vertical;
            assert_eq!(s.pickup(feet, 9), 0);
            let taken = s.pickup(feet, 1);
            assert_eq!(taken, s.count(what));
            assert_eq!(s.drops.len() + usize::from(taken), 1);
            if taken != u16::from(within) {
                results.push((dx, dy, taken));
            }
        }
        println!("scope pickup={what:?} differences(dx,dy,taken)={results:?}");
    }
    let mut s = Survival::new();
    s.drops.push(Drop {
        cell: CELL,
        item: Item::Cobblestone,
        count: 1,
        age: 0,
    });
    assert_eq!(s.pickup([12., 1., 5.5], 5999), 0);
    assert_eq!(s.drops.len(), 1);
    assert_eq!(s.pickup([12., 1., 5.5], 1), 0);
    println!(
        "scope after6000={} picked_later={}",
        s.drops.len(),
        s.pickup([1.5, 1., 5.5], 0)
    );
}
