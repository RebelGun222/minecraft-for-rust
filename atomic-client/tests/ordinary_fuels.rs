//! Execute one complete burn for every imported fuel at all three stations.
//! Prepared inputs ensure even a short burn tests a real recipe.
use atomic_client::thermal264::{Slot, Stack, Station, Thermal};
use std::collections::BTreeMap;

fn one(key: &str) -> Stack {
    Stack {
        item: key.into(),
        count: 1,
        wear: 0,
    }
}

#[test]
fn every_fuel_starts_expires_and_preserves_its_remainder() {
    let table: serde_json::Value =
        serde_json::from_slice(include_bytes!("../assets/fuels-26.4.json")).unwrap();
    let rows: BTreeMap<String, [u32; 4]> = serde_json::from_value(table["fuels"].clone()).unwrap();
    assert_eq!(rows.len(), 347);
    let mut cases = 0;
    for (station, input, output, column) in [
        (
            Station::Furnace,
            "minecraft:raw_iron",
            "minecraft:iron_ingot",
            0,
        ),
        (
            Station::BlastFurnace,
            "minecraft:raw_iron",
            "minecraft:iron_ingot",
            1,
        ),
        (
            Station::Smoker,
            "minecraft:potato",
            "minecraft:baked_potato",
            1,
        ),
    ] {
        for (key, facts) in &rows {
            let mut f = Thermal::new(station);
            assert_eq!(f.insert(Slot::Input, one(input)).unwrap(), 0);
            assert_eq!(
                f.insert(Slot::Fuel, one(key)).unwrap(),
                0,
                "{station:?} {key}"
            );
            let burn = facts[column];
            let duration = 200 / facts[column + 2];
            for tick in 1..=burn {
                let report = f.step().unwrap();
                assert!(report.dropped.is_none());
                assert_eq!(
                    report.produced,
                    u16::from(tick == duration),
                    "{station:?} {key} tick={tick}"
                );
                assert_eq!(f.burn(), burn + 1 - tick, "{station:?} {key}");
            }
            let expected_fuel = (key == "minecraft:lava_bucket").then(|| one("minecraft:bucket"));
            assert_eq!(f.stack(Slot::Fuel), expected_fuel.as_ref());
            assert_eq!(
                f.stack(Slot::Input),
                (burn < duration).then(|| one(input)).as_ref()
            );
            assert_eq!(
                f.stack(Slot::Output),
                (burn >= duration).then(|| one(output)).as_ref()
            );
            let mut restored = Thermal::restore(&serde_json::to_string(&f).unwrap()).unwrap();
            assert_eq!(restored, f);
            assert_eq!(restored.step().unwrap().produced, 0);
            assert_eq!(restored.burn(), 0);
            cases += 1;
        }
    }
    assert_eq!(cases, 1041);
}
