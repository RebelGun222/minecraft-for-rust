use super::*;
fn stack(item: Item, count: u8) -> Option<Stack> {
    Some(Stack {
        item,
        count,
        wear: 0,
    })
}
fn qty(c: &Crafting, item: Item) -> u16 {
    c.hot
        .iter()
        .chain(&c.bag)
        .flatten()
        .filter(|s| s.item == item)
        .map(|s| u16::from(s.count))
        .sum()
}
#[test]
fn shift_result_repeats_until_each_ingredient_stack_runs_out() {
    for (station, cell) in [(Station::Hands, 4), (Station::Workbench, 8)] {
        let mut s = Survival::new();
        s.slots[2] = stack(Item::Log, 33);
        let mut c = Crafting::new(&s, station);
        c.click(Slot::Hot(2), Mouse::Left).unwrap();
        c.click(Slot::Ingredient(cell), Mouse::Left).unwrap();
        c.quick_move(Slot::Output).unwrap();
        assert_eq!(
            qty(&c, Item::Planks),
            132,
            "33 logs -> exactly 132 planks, not a cursor stack"
        );
        assert_eq!(c.cursor(), None);
        assert!(c.preview().is_none());
        assert!(c.hot.iter().chain(&c.bag).flatten().all(|s| s.count <= 64));
        c.close(&mut s).unwrap();
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("survival.json");
        s.save(&Survival::starter_world(), &f).unwrap();
        let (_, s) = Survival::open(&f).unwrap();
        assert_eq!(qty(&Crafting::new(&s, station), Item::Planks), 132);
    }
}
#[test]
fn shift_result_does_not_spend_ingredients_for_an_incomplete_output_batch() {
    let mut c = Crafting::new(&Survival::new(), Station::Workbench);
    c.hot.fill(stack(Item::Stick, 64));
    c.bag.fill(stack(Item::Stick, 64));
    c.bag[5] = stack(Item::CobblestoneSlab, 55);
    c.bag[6] = stack(Item::Cobblestone, 61); // reserve room to return the unfinished row when closed
    for i in 0..3 {
        c.ingredients[2][i] = stack(Item::Cobblestone, 2);
    }
    c.quick_move(Slot::Output).unwrap();
    assert_eq!(c.bag[5], stack(Item::CobblestoneSlab, 61));
    for i in 0..3 {
        assert_eq!(c.ingredients[2][i], stack(Item::Cobblestone, 1));
    }
    let before = (c.hot, c.bag, c.ingredients, c.cursor());
    c.quick_move(Slot::Output).unwrap();
    assert_eq!((c.hot, c.bag, c.ingredients, c.cursor()), before);
}
#[test]
fn shift_transfer_merges_before_empty_and_leaves_excess_in_source() {
    let mut c = Crafting::new(&Survival::new(), Station::Hands);
    c.bag.fill(stack(Item::Log, 64));
    c.hot[0] = stack(Item::Stick, 10);
    c.bag[9] = stack(Item::Stick, 61);
    c.quick_move(Slot::Hot(0)).unwrap();
    assert_eq!(c.hot[0], stack(Item::Stick, 7));
    assert_eq!(c.bag[9], stack(Item::Stick, 64));
    c.bag[4] = None;
    c.bag[3] = stack(Item::Stick, 62);
    c.quick_move(Slot::Hot(0)).unwrap();
    assert_eq!(c.hot[0], None);
    assert_eq!(c.bag[3], stack(Item::Stick, 64));
    assert_eq!(c.bag[4], stack(Item::Stick, 5));
    c.quick_move(Slot::Bag(4)).unwrap();
    assert_eq!(c.hot[0], stack(Item::Stick, 5));
    assert_eq!(c.bag[4], None);
    assert_eq!(c.cursor(), None);
}
#[test]
fn shift_grid_preserves_tool_wear_and_hidden_cells_cannot_be_addressed() {
    let mut c = Crafting::new(&Survival::new(), Station::Hands);
    let pick = Some(Stack {
        item: Item::StonePickaxe,
        count: 1,
        wear: 17,
    });
    c.carried = stack(Item::Stick, 3);
    c.ingredients[1][1] = pick;
    c.quick_move(Slot::Ingredient(4)).unwrap();
    assert!(c.ingredients[1][1].is_none());
    assert_eq!(c.carried, stack(Item::Stick, 3));
    assert!(c.hot.iter().chain(&c.bag).any(|s| *s == pick));
    for i in [2, 5, 6, 7, 8, usize::MAX] {
        assert!(c.quick_move(Slot::Ingredient(i)).is_err());
    }
}
