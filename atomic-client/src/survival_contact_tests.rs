use super::*;
use crate::{movement::Player, survival_app::dry_grounded};
use macroquad::prelude::Vec3;

const STONE: Cell = [0, 1, 3];

fn stone() -> (World, Survival) {
    let mut w = World::starter();
    assert!(w.place(STONE, Material::Stone));
    let mut s = Survival::new();
    assert_eq!(s.add(Item::WoodenPickaxe, 1), 0);
    (w, s)
}

#[test]
fn jump_keeps_previous_work_and_charges_wear_only_once() {
    let (mut w, mut s) = stone();
    let mut p = Player::spawn(&w);
    let mine = |s: &mut Survival, p: &Player, w: &mut World, ticks| {
        let aim = Vec3::from_array(STONE.map(|v| v as f32 + 0.5)) - p.eye();
        let hit = crate::survival_app::ordinary_target(
            w,
            p.eye().to_array().map(f64::from),
            aim.to_array().map(f64::from),
        )
        .unwrap();
        assert_eq!(hit.cell, STONE);
        let supported = dry_grounded(p, w);
        s.mine_with_grounded(w, Some(hit.cell), true, 0, ticks, supported)
    };
    assert!(dry_grounded(&p, &w));
    assert_eq!(mine(&mut s, &p, &mut w, 22), Mining::Progress(22, 23));
    for tick in 1..=3 {
        p.tick_ordinary(&w, Vec3::ZERO, tick == 1, 0.05);
        assert!(!dry_grounded(&p, &w));
        assert_eq!(s.slots[0].unwrap().wear, 0);
        assert!(s.drops.is_empty() && w.solid(STONE));
        let result = mine(&mut s, &p, &mut w, 1);
        if tick < 3 {
            assert_eq!(result, Mining::Progress(110 + tick, 113));
        } else {
            assert_eq!(result, Mining::Broken);
        }
    }
    assert!(!w.solid(STONE));
    assert_eq!(s.slots[0].unwrap().wear, 1);
    assert_eq!(s.drops.len(), 1);
    assert_eq!(s.drops[0].item, Item::Cobblestone);
}

#[test]
fn mixed_work_is_independent_of_batch_size_and_resets_on_input_changes() {
    for chunk in [1, 2, 7, 16, 112] {
        let (mut w, mut s) = stone();
        for _ in 0..112 / chunk {
            assert!(matches!(
                s.mine_with_grounded(&mut w, Some(STONE), true, 0, chunk, false),
                Mining::Progress(_, 113)
            ));
        }
        assert!(w.solid(STONE) && s.drops.is_empty());
        assert_eq!(
            s.mine_with_grounded(&mut w, Some(STONE), true, 0, 1, false),
            Mining::Broken
        );
    }
    let (mut w, mut s) = stone();
    let t = Some(STONE);
    assert_eq!(
        s.mine_with_grounded(&mut w, t, true, 0, 112, false),
        Mining::Progress(112, 113)
    );
    assert_eq!(s.mine(&mut w, t, true, 8, 1), Mining::Progress(1, 150));
    assert_eq!(
        s.mine_with_grounded(&mut w, t, true, 0, 108, false),
        Mining::Progress(108, 113)
    );
    assert_eq!(s.mine(&mut w, t, false, 0, 0), Mining::Idle);
    assert_eq!(s.mine(&mut w, t, true, 0, 1), Mining::Progress(1, 23));
    assert_eq!(s.mine(&mut w, None, true, 0, 0), Mining::Idle);
    assert_eq!(
        s.mine_with_grounded(&mut w, t, true, 0, 108, false),
        Mining::Progress(108, 113)
    );
    assert!(w.solid(STONE) && s.drops.is_empty());
    assert_eq!(s.mine(&mut w, t, true, 0, 1), Mining::Broken);
    assert_eq!(s.slots[0].unwrap().wear, 1);
}

#[test]
fn real_jump_distinguishes_substep_peak_from_tick_sample() {
    let w = World::starter();
    for (n, peak) in [(20, 1.295), (120, 1.3)] {
        let mut p = Player::spawn(&w);
        let start = p.position().y;
        let mut highest = 0.0_f32;
        for i in 0..n {
            p.tick_ordinary(&w, Vec3::ZERO, i == 0, 1.0 / n as f32);
            highest = highest.max(p.position().y - start);
        }
        assert!((highest - peak).abs() < 0.0001, "{n}: {highest}");
        assert!(dry_grounded(&p, &w));
    }
}

#[test]
fn ordinary_ten_fps_preserves_elapsed_walk_jump_and_wall_contact() {
    let mut w = World::starter();
    for y in 1..=3 {
        assert!(w.place([0, y, 2], Material::Stone));
    }
    let mut slow = Player::spawn(&w);
    let mut regular = Player::spawn(&w);
    for i in 0..10 {
        slow.tick_ordinary(&w, -Vec3::Z, i == 0, 0.1);
        regular.tick_ordinary(&w, -Vec3::Z, i == 0, 0.05);
        regular.tick_ordinary(&w, -Vec3::Z, false, 0.05);
        assert!(
            slow.position().distance(regular.position()) < 0.00001,
            "frame {i}"
        );
    }
    assert!((slow.position().z - 3.3).abs() < 0.0001);
    assert!(dry_grounded(&slow, &w));
}

#[test]
fn pickup_merges_before_taking_an_empty_hotbar_slot() {
    let (_, mut s) = stone();
    let feet = [0.5, 1.5, 3.5];
    let stack = |count| {
        Some(Stack {
            item: Item::CobblestoneSlab,
            count,
            wear: 0,
        })
    };
    s.storage[3] = stack(63);
    s.drops.push(Drop {
        cell: STONE,
        item: Item::CobblestoneSlab,
        count: 2,
        age: 0,
    });
    assert_eq!(s.pickup(feet, 9), 0);
    assert_eq!(s.storage[3], stack(63));
    assert_eq!(s.pickup(feet, 1), 2);
    assert_eq!(s.storage[3], stack(64));
    assert_eq!(s.slots[1], stack(1));
    assert!(s.drops.is_empty());
}

#[test]
fn full_inventory_preserves_partial_drop_across_reopen() {
    let (w, mut s) = Survival::new_ordinary().unwrap();
    let path = tempfile::tempdir().unwrap();
    let save = path.path().join("partial.json");
    let feet = [0.5, 1.5, 3.5];
    let full = Some(Stack {
        item: Item::CobblestoneSlab,
        count: 64,
        wear: 0,
    });
    s.slots.fill(full);
    s.storage.fill(full);
    s.storage[26].as_mut().unwrap().count = 63;
    s.drops.push(Drop {
        cell: STONE,
        item: Item::CobblestoneSlab,
        count: 2,
        age: 0,
    });
    assert_eq!(s.pickup(feet, 10), 1);
    assert_eq!(s.pickup(feet, u16::MAX), 0);
    assert_eq!(s.drops[0].count, 1);
    s.save(&w, &save).unwrap();
    let before = std::fs::read(&save).unwrap();
    let (w, mut s) = Survival::open(&save).unwrap();
    s.save(&w, &save).unwrap();
    assert_eq!(before, std::fs::read(&save).unwrap());
    s.slots[0].as_mut().unwrap().count = 63;
    assert_eq!(s.pickup(feet, 0), 1);
    assert_eq!(s.slots[0], full);
    assert!(s.drops.is_empty());
}

#[test]
fn pickup_timer_only_counts_time_after_drops_appear() {
    let (mut w, mut s) = stone();
    let feet = [0.5, 1.5, 3.5];
    s.drops.push(Drop {
        cell: STONE,
        item: Item::Log,
        count: 1,
        age: 8,
    });
    assert_eq!(
        s.mine(&mut w, Some(STONE), true, 0, 21),
        Mining::Progress(21, 23)
    );
    let existing = s.drops.len();
    assert_eq!(s.mine(&mut w, Some(STONE), true, 0, 2), Mining::Broken);
    assert_eq!(s.pickup_existing(feet, 2, existing), 1);
    assert_eq!(s.count(Item::Log), 1);
    assert_eq!(s.count(Item::Cobblestone), 0);
    assert_eq!(s.drops.len(), 1);
    assert_eq!(s.drops[0].age, 0);
    assert_eq!(s.pickup(feet, 9), 0);
    assert_eq!(s.pickup(feet, 1), 1);
    assert_eq!(s.count(Item::Cobblestone), 1);
}
