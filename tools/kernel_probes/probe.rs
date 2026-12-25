//! This module is added only to a scratch copy of the pre-integration client.
use crate::{
    Material, World,
    catalog::{Item, Station},
    normal_crafting::{Crafting, Mouse, Slot},
    survival::{Mining, Stack, Survival},
};

#[path = "backend.rs"]
mod backend;

pub fn run() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("proof.json");
    let (mut world, mut state) = Survival::open(&path).unwrap();
    let wall = [0, 1, 3];
    assert_eq!(world.material(wall), Some(Material::Wood));
    let mut feet = [0.5, 1.0, 5.5];
    // Walk into a log (the head-height log is removed first to clear the path).
    let take = |state: &mut Survival, world: &mut World, cell, feet: [f64; 3]| {
        let before = state.count(Item::Log);
        let mut steps = 0;
        loop {
            steps += 1;
            assert!(steps < 200);
            match state.mine(world, Some(cell), true, 8, 1) {
                Mining::Broken => break,
                Mining::Progress(_, _) => (),
                other => panic!("Mining failed: {other:?}"),
            }
        }
        assert!(steps > 1);
        assert!(!world.solid(cell));
        assert_eq!(state.drops.len(), 1);
        assert_eq!(state.pickup(feet.map(|x| x as f32), 9), 0);
        assert_eq!(state.pickup(feet.map(|x| x as f32), 1), 1);
        assert_eq!(state.count(Item::Log), before + 1);
        assert!(state.drops.is_empty());
    };
    take(&mut state, &mut world, [0, 2, 4], feet);
    for _ in 0..15 {
        feet = backend::walk(&world, feet, [0.0, -0.08, -0.2]);
    }
    assert!(
        (feet[2] - 4.3).abs() < 1e-6 && (feet[1] - 1.).abs() < 1e-6,
        "{feet:?}"
    );
    let placed = [1, 1, 4];
    assert!(state.place_against(&mut world, placed, [1, 0, 4], 0));
    assert_eq!(state.count(Item::Log), 0);
    assert_eq!(world.material(placed), Some(Material::Wood));
    let blocked = backend::walk(&world, feet, [0.9, 0., 0.]);
    assert!((blocked[0] - 0.7).abs() < 1e-6, "{blocked:?}");
    take(&mut state, &mut world, placed, feet);
    let clear = backend::walk(&world, feet, [0.9, 0., 0.]);
    assert!((clear[0] - 1.4).abs() < 1e-6);
    take(&mut state, &mut world, wall, feet);
    let mut crafting = Crafting::new(&state, Station::Hands);
    crafting.click(Slot::Hot(0), Mouse::Left).unwrap();
    crafting.click(Slot::Ingredient(4), Mouse::Left).unwrap();
    assert_eq!(
        crafting.preview(),
        Some(Stack {
            item: Item::Planks,
            count: 4,
            wear: 0
        })
    );
    crafting.quick_move(Slot::Output).unwrap();
    crafting.close(&mut state).unwrap();
    assert_eq!(state.count(Item::Log), 0);
    assert_eq!(state.count(Item::Planks), 8);
    backend::roundtrip(state.count(Item::Planks) as u8);
    state.save(&world, &path).unwrap();
    drop((world, state));
    for _ in 0..2 {
        let (w, s) = Survival::open(&path).unwrap();
        assert_eq!(s.count(Item::Planks), 8);
        assert!(!w.solid(wall) && !w.solid(placed));
        assert!(w.solid([1, 0, 4]));
        assert!(s.drops.is_empty());
        s.save(&w, &path).unwrap();
    }
    println!(
        "movement wall placement collision removal mining drop pickup shift-craft 8 planks persistence 2x OK"
    );
}
