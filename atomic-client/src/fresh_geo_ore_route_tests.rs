//! Fresh world progression, not a prepared ore or granted tool fixture.
//! Locate the nearest actual shallow natural coal with admitted dry cover in
//! the frozen generated world. All actions use the existing physical ray /
//! Player collision / real cursor transaction harness.
use super::*;
use crate::{harvest264, thermal264::Slot as ThermalSlot};

const ROCK_11: [Cell; 11] = [
    [0, 0, 2],
    [-1, 0, 2],
    [1, 0, 2],
    [3, 0, 2],
    [3, 0, 3],
    [3, 0, 4],
    [4, 0, 2],
    [4, 0, 3],
    [5, 0, 2],
    [5, 0, 3],
    [5, 0, 4],
];

fn stored_slot(s: &Survival, item: Item) -> Slot {
    s.slots
        .iter()
        .position(|v| v.is_some_and(|x| x.item == item))
        .map(Slot::Hot)
        .or_else(|| {
            s.storage
                .iter()
                .position(|v| v.is_some_and(|x| x.item == item))
                .map(Slot::Bag)
        })
        .expect("earned inventory item")
}
fn earn_stone_pick_and_furnace(
    ctl: &mut OrdinaryControls,
    w: &mut World,
    s: &mut Survival,
) -> Cell {
    let bench = bootstrap(w, s, ctl);
    for c in ROCK_11 {
        assert_eq!(w.material(c), Some(Material::Stone));
        let ticks = catalog()
            .state(Material::Stone.catalog_id(), "default")
            .unwrap()
            .pick_ticks;
        ctl.mine(
            w,
            s,
            c,
            Some(Item::WoodenPickaxe),
            Some(Item::Cobblestone),
            ticks,
            1,
        );
    }
    assert_eq!(s.count(Item::Cobblestone), 11);
    ctl.workbench(w, bench);
    craft(
        s,
        Station::Workbench,
        &[(Item::Cobblestone, &[0, 1, 2]), (Item::Stick, &[4, 7])],
        Item::StonePickaxe,
        1,
    );
    craft(
        s,
        Station::Workbench,
        &[(Item::Cobblestone, &[0, 1, 2, 3, 5, 6, 7, 8])],
        Item::Furnace,
        1,
    );
    let furnace = ctl.place_on_top(w, s, [2, 0, 5], Item::Furnace);
    for z in 3..=5 {
        let c = [6, 1, z];
        assert_eq!(w.material(c), Some(Material::IronOre));
        let p = harvest264::dry_plan(
            "minecraft:iron_ore",
            Some("minecraft:stone_pickaxe"),
            s.slots[hot(s, Item::StonePickaxe)].unwrap().wear,
        )
        .unwrap();
        assert_eq!((p.ticks, p.wear, p.can_harvest), (23, 1, true));
        ctl.mine(
            w,
            s,
            c,
            Some(Item::StonePickaxe),
            Some(Item::RawIron),
            p.ticks as u16,
            1,
        );
    }
    assert_eq!(s.count(Item::RawIron), 3);
    assert_eq!(s.count(Item::Coal), 0);
    assert_eq!(s.slots[hot(s, Item::StonePickaxe)].unwrap().wear, 3);
    furnace
}

fn shallow_admitted_coal(w: &World, p: &Player) -> Cell {
    // Search a bounded real-playable shallow class, not an arbitrary ore
    // fixture coordinate. Sorting starts with shallow depth then player walk
    // distance, stable tie break. Reject unsupported cover and foreign ore.
    let f = p.position();
    let mut coal = w
        .cells()
        .filter(|&[x, y, z]| {
            (-2..=-1).contains(&y)
                && w.material([x, y, z]) == Some(Material::CoalOre)
                && (y + 1..=0).all(|j| match w.block_at([x, j, z]) {
                    None
                    | Some(BlockAt::Legacy(Material::Grass | Material::Dirt | Material::Stone)) => {
                        true
                    }
                    Some(BlockAt::Shared(c)) => matches!(
                        c.java_key(),
                        "minecraft:granite" | "minecraft:diorite" | "minecraft:andesite"
                    ),
                    _ => false,
                })
        })
        .collect::<Vec<_>>();
    coal.sort_by_key(|&[x, y, z]| {
        (
            -y,
            (x - f.x.floor() as i32).abs() + (z - f.z.floor() as i32).abs(),
            x,
            z,
        )
    });
    *coal
        .first()
        .expect("fresh real U6 pass has no shallow ordinary coal")
}

fn expose_cover(ctl: &mut OrdinaryControls, w: &mut World, s: &mut Survival, target: Cell) {
    match w.block_at(target) {
        None => (),
        Some(BlockAt::Legacy(k @ (Material::Grass | Material::Dirt))) => {
            let p = crate::ordinary_surface264::plan(k, None).unwrap();
            assert!(crate::ordinary_surface264::enabled(w, k, false));
            ctl.mine(
                w,
                s,
                target,
                None,
                Some(Item::Named("minecraft:dirt")),
                p.ticks as u16,
                0,
            );
        }
        // Earlier physical route, which also verifies correct pick wear.
        Some(BlockAt::Legacy(Material::Stone)) | Some(BlockAt::Shared(_)) => {
            ctl.cover(w, s, target)
        }
        _ => panic!("unsupported natural cover without edit"),
    }
}

#[test]
fn fresh_generated_coal_fuels_real_iron_smelting_with_two_reopens() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("survival.json");
    let (mut w, mut s) = Survival::open(&p).unwrap();
    let mut ctl = OrdinaryControls::new(&w);
    let furnace = earn_stone_pick_and_furnace(&mut ctl, &mut w, &mut s);
    let target = shallow_admitted_coal(&w, &ctl.player);
    // Source oracle's real shallow upper pocket; do not generate or insert
    // a convenient test block. A future generator change must update the
    // independently pinned source oracle before changing this assertion.
    assert_eq!(target, [-5, -2, 11]);
    assert_eq!(s.count(Item::Named("minecraft:dirt")), 0);
    for y in (target[1] + 1..=0).rev() {
        expose_cover(&mut ctl, &mut w, &mut s, [target[0], y, target[2]]);
    }
    assert_eq!(s.count(Item::Named("minecraft:dirt")), 1);
    let before = s.slots[hot(&s, Item::StonePickaxe)].unwrap().wear;
    let coal = harvest264::dry_plan(
        "minecraft:coal_ore",
        Some("minecraft:stone_pickaxe"),
        before,
    )
    .unwrap();
    assert_eq!((coal.ticks, coal.can_harvest, coal.wear), (23, true, 1));
    ctl.mine(
        &mut w,
        &mut s,
        target,
        Some(Item::StonePickaxe),
        Some(Item::Coal),
        coal.ticks as u16,
        1,
    );
    assert_eq!(s.count(Item::Coal), 1);
    let wear = s.slots[hot(&s, Item::StonePickaxe)].unwrap().wear;
    assert_eq!(wear, before + 1);
    assert_eq!(
        s.experience_total, 0,
        "ore XP still outside this admitted gameplay route"
    );
    ctl.direct(&w, furnace, false);
    assert_eq!(w.material(furnace), Some(Material::Furnace));
    use crate::survival_app::normal_furnace_view::{Editor, Slot as FurnaceSlot};
    let mut ed = Editor::new(furnace);
    fn transfer_all(ed: &mut Editor, s: &mut Survival, item: Item, dest: FurnaceSlot) {
        let src = match stored_slot(s, item) {
            Slot::Hot(i) => FurnaceSlot::Hot(i),
            Slot::Bag(i) => FurnaceSlot::Bag(i),
            _ => unreachable!(),
        };
        ed.click(s, src, Mouse::Left).unwrap();
        ed.click(s, dest, Mouse::Left).unwrap();
        assert!(ed.cursor().is_none());
    }
    transfer_all(&mut ed, &mut s, Item::RawIron, FurnaceSlot::Input);
    transfer_all(&mut ed, &mut s, Item::Coal, FurnaceSlot::Fuel);
    ed.close(&mut s).unwrap();
    assert_eq!(s.count(Item::Coal), 0);
    assert_eq!(s.count(Item::RawIron), 0);
    assert_eq!(s.tick_thermal(199), 0);
    assert_eq!(s.tick_thermal(401), 3);
    assert_eq!(
        s.thermal[&furnace]
            .stack(ThermalSlot::Output)
            .unwrap()
            .count,
        3
    );
    // Coal initializes its 1600 burn timer on tick 1 after the initial
    // decrement; after 600 world ticks there have been 599 decrements.
    assert_eq!(s.thermal[&furnace].burn(), 1001);
    let mut ed = Editor::new(furnace);
    ed.click(&mut s, FurnaceSlot::Output, Mouse::Left).unwrap();
    ed.close(&mut s).unwrap();
    assert_eq!(s.count(Item::IronIngot), 3);
    assert!(s.thermal[&furnace].stack(ThermalSlot::Output).is_none());
    assert!(
        s.experience_total == 2 || s.experience_total == 3,
        "furnace accrued fractional 3x0.7 XP"
    );
    let xp = s.experience_total;
    s.save(&w, &p).unwrap();
    let expected = std::fs::read(&p).unwrap();
    for _ in 0..2 {
        let (w, s) = Survival::open(&p).unwrap();
        assert!(!w.solid(target));
        assert_eq!(s.count(Item::IronIngot), 3);
        assert_eq!(s.count(Item::Coal), 0);
        assert_eq!(s.experience_total, xp);
        assert_eq!(s.slots[hot(&s, Item::StonePickaxe)].unwrap().wear, wear);
        assert_eq!(s.thermal[&furnace].burn(), 1001);
        s.save(&w, &p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), expected);
    }
    eprintln!(
        "Actual fresh coal route: source {target:?}, {} collision sweep frames, stone pick wear {wear}/131, one natural coal→3 iron ingots, two byte-identical save reloads",
        ctl.movement_frames
    );
}

#[path = "fresh_mid_ore_route_tests.rs"]
mod fresh_mid_ore_route_tests;
