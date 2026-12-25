//! Prepared reachable fixture for the actual headless normal furnace editor.
//! No ore, coal or raw iron is granted as a drop; both are harvested through
//! the ordinary controller. This is separate from fresh deep-route generation.
use super::{
    dry_grounded,
    normal_furnace_view::{Editor, Slot},
};
use crate::{
    Cell, Material,
    catalog::Item,
    movement::Player,
    normal_crafting::Mouse,
    slab_practice,
    survival::{Mining, Survival},
    thermal264::{self, Slot as TSlot},
};
use macroquad::prelude::Vec3;

fn target(w: &crate::World, p: &Player, c: Cell) {
    let eye = p.eye();
    let dir = Vec3::from_array(c.map(|v| v as f32 + 0.5)) - eye;
    assert_eq!(
        slab_practice::select(
            w,
            eye.to_array().map(f64::from),
            dir.to_array().map(f64::from),
            5.
        )
        .unwrap()
        .cell,
        c
    );
    assert!(dry_grounded(p, w));
}
fn slot(s: &Survival, item: Item) -> usize {
    s.slots
        .iter()
        .position(|v| v.is_some_and(|x| x.item == item))
        .unwrap()
}

#[test]
fn actual_ordinary_ore_drops_fuel_normal_editor_and_persist() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("survival.json");
    let (mut w, mut s) = Survival::new_ordinary_v15().unwrap();
    // Prepared physical reachable witness only, no altered production seed.
    let ore = [1, 1, 5];
    let iron = [-1, 1, 5];
    let furnace = [0, 1, 7];
    for (cell, material) in [(ore, Material::CoalOre), (iron, Material::IronOre)] {
        w.set(cell, false);
        assert!(w.place(cell, material));
    }
    let p = Player::spawn(&w);
    assert_eq!(s.add(Item::WoodenPickaxe, 1), 0);
    assert_eq!(s.add(Item::StonePickaxe, 1), 0);
    assert_eq!(s.add(Item::Furnace, 1), 0);
    let wood = slot(&s, Item::WoodenPickaxe);
    let stone = slot(&s, Item::StonePickaxe);
    target(&w, &p, ore);
    assert_eq!(
        s.mine_with_grounded(&mut w, Some(ore), true, wood, 44, true),
        Mining::Progress(44, 45)
    );
    assert_eq!(
        s.mine_with_grounded(&mut w, Some(ore), true, wood, 1, true),
        Mining::Broken
    );
    assert_eq!(s.count(Item::Coal), 0);
    assert_eq!(s.pickup(p.position().to_array(), 10), 1);
    assert_eq!(s.count(Item::Coal), 1);
    target(&w, &p, iron);
    assert_eq!(
        s.mine_with_grounded(&mut w, Some(iron), true, stone, 22, true),
        Mining::Progress(22, 23)
    );
    assert_eq!(
        s.mine_with_grounded(&mut w, Some(iron), true, stone, 1, true),
        Mining::Broken
    );
    assert_eq!(s.count(Item::RawIron), 0);
    assert_eq!(s.pickup(p.position().to_array(), 10), 1);
    assert_eq!(s.count(Item::RawIron), 1);
    assert_eq!(s.slots[wood].unwrap().wear, 1);
    assert_eq!(s.slots[stone].unwrap().wear, 1);
    let fixture = slot(&s, Item::Furnace);
    assert!(s.place_against(&mut w, furnace, [0, 0, 7], fixture));
    target(&w, &p, furnace);
    let coal = slot(&s, Item::Coal);
    let raw = slot(&s, Item::RawIron);
    let mut editor = Editor::new(furnace);
    editor.click(&mut s, Slot::Hot(coal), Mouse::Left).unwrap();
    editor.click(&mut s, Slot::Fuel, Mouse::Left).unwrap();
    editor.click(&mut s, Slot::Hot(raw), Mouse::Left).unwrap();
    editor.click(&mut s, Slot::Input, Mouse::Left).unwrap();
    assert!(editor.cursor().is_none());
    assert_eq!(s.count(Item::Coal), 0);
    assert_eq!(s.count(Item::RawIron), 0);
    assert_eq!(
        thermal264::fuel(thermal264::Station::Furnace, "minecraft:coal"),
        Some((1600, 1))
    );
    assert_eq!(s.tick_thermal(199), 0);
    assert!(s.thermal[&furnace].stack(TSlot::Output).is_none());
    assert_eq!(s.tick_thermal(1), 1);
    let f = &s.thermal[&furnace];
    assert_eq!(f.burn_total(), 1600);
    assert_eq!(f.burn(), 1401);
    assert!(f.stack(TSlot::Fuel).is_none());
    assert!(f.stack(TSlot::Input).is_none());
    let out = f.stack(TSlot::Output).unwrap();
    assert_eq!((&*out.item, out.count), ("minecraft:iron_ingot", 1));
    s.save(&w, &path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    for _ in 0..2 {
        let (w, s) = Survival::open(&path).unwrap();
        assert!(!w.solid(ore) && !w.solid(iron));
        assert_eq!(s.count(Item::Coal), 0);
        assert_eq!(s.count(Item::RawIron), 0);
        assert_eq!(s.thermal[&furnace].burn(), 1401);
        assert_eq!(s.thermal[&furnace].stack(TSlot::Output).unwrap().count, 1);
        s.save(&w, &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}
