use super::*;
use crate::{
    recipe_index264::{Support, index},
    registry264::registry,
};
fn concrete<'a>(r: &'a RuleSet, set: &'a Choices) -> &'a str {
    let k = &set[0];
    if let Some(tag) = k.strip_prefix('#') {
        &r.item_tags[tag][0]
    } else {
        k
    }
}
#[test]
fn all_1704_supported_recipes_execute_with_concrete_inputs_in_their_station() {
    let r = RuleSet::recipes264();
    assert_eq!(r.counts(), (1704, 0));
    assert_eq!(index().counts(), [2107, 1206, 498, 17, 386]);
    let cap = |k: &str| registry().item(k).map(|i| u16::from(i.stack_size));
    let (mut grid_count, mut procedure) = (0, 0);
    for (id, rule) in &r.recipes {
        let (_, status) = index().status(id).unwrap();
        if rule.kind == RecipeKind::Processing {
            let station = match rule.station {
                Station::Smelting => ProcessingStation::Furnace,
                Station::Blasting => ProcessingStation::BlastFurnace,
                Station::Smoking => ProcessingStation::Smoker,
                Station::CampfireCooking => ProcessingStation::Campfire,
                Station::Stonecutting => ProcessingStation::Stonecutter,
                _ => panic!(),
            };
            assert_eq!(status, Support::StationPlan);
            let input = concrete(r, rule.ingredient.as_ref().unwrap());
            let plan = r.processing(id, station, input).unwrap().unwrap();
            assert_eq!(plan.output, &rule.result);
            assert_eq!(plan.recipe_ticks, rule.ticks);
            assert_eq!(plan.experience, rule.experience);
            let wrong = if station == ProcessingStation::Stonecutter {
                ProcessingStation::Furnace
            } else {
                ProcessingStation::Stonecutter
            };
            assert!(r.processing(id, wrong, input).unwrap().is_none());
            procedure += 1;
            continue;
        }
        assert_eq!(status, Support::Grid);
        let bench = rule.station == Station::Workbench;
        let side = if bench { 3 } else { 2 };
        let make = |choices: &Choices| {
            Some(GridStack {
                item: concrete(r, choices).into(),
                count: 1,
            })
        };
        let mut slots: [[Option<GridStack>; 3]; 3] =
            std::array::from_fn(|_| std::array::from_fn(|_| None));
        if let Some(shape) = &rule.shape {
            let (h, w) = (shape.len(), shape[0].len());
            for (y, row) in shape.iter().enumerate() {
                for (x, c) in row.iter().enumerate() {
                    slots[y + side - h][side - 1 - x] = c.as_ref().and_then(make); // mirrored and offset, not just top-left
                }
            }
            assert!(w <= side);
        } else {
            for (i, c) in rule.ingredients.as_ref().unwrap().iter().rev().enumerate() {
                slots[i / side][i % side] = make(c);
            }
        }
        let tx = r
            .grid_transaction(id, bench, &slots, cap)
            .unwrap()
            .unwrap_or_else(|| panic!("no match: {id}"));
        assert_eq!(tx.output.item, rule.result.item, "{id}");
        assert_eq!(tx.output.count, rule.result.count, "{id}");
        assert!(tx.overflow.is_empty(), "{id}");
        for (used, rem) in slots.iter().flatten().zip(tx.remaining.iter().flatten()) {
            let expected = used
                .as_ref()
                .and_then(|s| registry().item(&s.item).unwrap().crafting_remainder);
            assert_eq!(
                rem.as_ref().map(|x| (x.item.as_str(), x.count)),
                expected.map(|k| (k, 1)),
                "{id}"
            );
        }
        // Find the recipe exactly as the live grid would, without supplying its identifier.
        let discovered=r.catalog_transaction(bench,&slots,cap).unwrap_or_else(|e|panic!("{id}: {e}")).unwrap();
        assert_eq!(discovered.0,id,"automatic recipe discovery");
        assert_eq!(discovered.1,tx);
        grid_count += 1;
    }
    assert_eq!((grid_count, procedure), (1206, 498));
    for (id, status) in [
        (
            "minecraft:suspicious_stew_from_allium",
            Support::OutputComponents,
        ),
        ("minecraft:tipped_arrow", Support::Specialized),
    ] {
        assert_eq!(index().status(id).unwrap().1, status);
        assert!(!r.recipes.contains_key(id));
    }
    assert!(index().status("minecraft:unknown").is_none());
}
