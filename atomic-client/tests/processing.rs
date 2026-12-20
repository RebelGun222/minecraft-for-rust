use atomic_client::rules::{ProcessingRemainder, ProcessingStation, RuleSet};

const SAMPLE: &str = r##"{
 "schema":1,"target":"26.3","provenance":"Atomic synthetic furnace cases",
 "items":["minecraft:demo_ore","minecraft:demo_bloom","minecraft:demo_bucket","minecraft:demo_char"],
 "item_tags":{"minecraft:processing/ore":["minecraft:demo_ore"]},"enchantment_tags":{},
 "loot":{},"recipes":{
  "minecraft:demo/smelting":{"kind":"processing","station":"smelting","ingredient":["#minecraft:processing/ore"],
   "result":{"item":"minecraft:demo_bloom","count":1},"ticks":103,"experience":0.65,"remainders":{}},
  "minecraft:demo/blasting":{"kind":"processing","station":"blasting","ingredient":["minecraft:demo_ore"],
   "result":{"item":"minecraft:demo_bloom","count":2},"ticks":21,"experience":0.15,
   "remainders":{"minecraft:demo_ore":{"item":"minecraft:demo_bucket","count":1}}},
  "minecraft:demo/smoking":{"kind":"processing","station":"smoking","ingredient":["minecraft:demo_ore"],
   "result":{"item":"minecraft:demo_char","count":1},"ticks":103,"experience":2.5},
  "minecraft:demo/stonecutting":{"kind":"processing","station":"stonecutting","ingredient":["minecraft:demo_ore"],
   "result":{"item":"minecraft:demo_bloom","count":3},"remainders":{}}
 }
}"##;

#[test]
fn selects_station_and_tag_and_keeps_cooking_time_independent_of_fuel() {
    let rules = RuleSet::parse(SAMPLE.as_bytes()).expect("valid synthetic data");
    let result = rules
        .processing(
            "minecraft:demo/smelting",
            ProcessingStation::Furnace,
            "minecraft:demo_ore",
        )
        .unwrap()
        .unwrap();
    assert_eq!(result.output.item, "minecraft:demo_bloom");
    assert_eq!(result.output.count, 1);
    assert_eq!(result.recipe_ticks, Some(103));
    assert_eq!(result.experience, Some(0.65));
    assert_eq!(result.remainder, ProcessingRemainder::None);
    for (station, input) in [
        (ProcessingStation::Smoker, "minecraft:demo_ore"),
        (ProcessingStation::Furnace, "minecraft:demo_bucket"),
    ] {
        assert!(
            rules
                .processing("minecraft:demo/smelting", station, input)
                .unwrap()
                .is_none()
        );
    }
    assert!(
        rules
            .processing(
                "minecraft:unknown",
                ProcessingStation::Furnace,
                "minecraft:demo_ore"
            )
            .is_err()
    );
    let grid = [[None; 3]; 3];
    assert!(
        rules
            .matches("minecraft:demo/smelting", true, &grid)
            .unwrap()
            .is_none()
    );
}

#[test]
fn unknown_remainder_differs_from_empty_and_explicit_replacement() {
    let rules = RuleSet::parse(SAMPLE.as_bytes()).unwrap();
    let result = rules
        .processing(
            "minecraft:demo/blasting",
            ProcessingStation::BlastFurnace,
            "minecraft:demo_ore",
        )
        .unwrap()
        .unwrap();
    assert_eq!(result.output.count, 2);
    assert_eq!(result.recipe_ticks, Some(21));
    let ProcessingRemainder::Item(rem) = result.remainder else {
        panic!("expected an item remainder")
    };
    assert_eq!((rem.item.as_str(), rem.count), ("minecraft:demo_bucket", 1));
    let result = rules
        .processing(
            "minecraft:demo/smoking",
            ProcessingStation::Smoker,
            "minecraft:demo_ore",
        )
        .unwrap()
        .unwrap();
    assert_eq!(result.remainder, ProcessingRemainder::Unknown);
}

#[test]
fn stonecutter_is_not_a_zero_time_furnace() {
    let rules = RuleSet::parse(SAMPLE.as_bytes()).unwrap();
    let cut = rules
        .processing(
            "minecraft:demo/stonecutting",
            ProcessingStation::Stonecutter,
            "minecraft:demo_ore",
        )
        .unwrap()
        .unwrap();
    assert_eq!(cut.recipe_ticks, None);
    assert_eq!(cut.experience, None);
    assert_eq!(cut.output.count, 3);
    assert!(
        rules
            .processing(
                "minecraft:demo/stonecutting",
                ProcessingStation::Furnace,
                "minecraft:demo_ore"
            )
            .unwrap()
            .is_none()
    );
    let invalid = SAMPLE.replace(
        "\"count\":3},\"remainders\":{}",
        "\"count\":3},\"ticks\":3,\"remainders\":{}",
    );
    assert!(RuleSet::parse(invalid.as_bytes()).is_err());
}
