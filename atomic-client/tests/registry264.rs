use atomic_client::{
    catalog_inventory::{ItemRegistry, StableInventory, StableStack},
    registry264::registry,
};

#[test]
fn all_37840_versioned_states_round_trip_by_key_without_air_fallback() {
    let r = registry();
    assert_eq!(r.counts(), [1686, 1311, 37840, 163, 241, 318]);
    for id in 0..37840 {
        let mut s = r.state_key(id).unwrap();
        s.properties.reverse();
        assert_eq!(r.state_id(s.block_key, &s.properties), Some(id));
    }
    assert!(r.state_key(37840).is_none());
    assert_eq!(r.state_key(0).unwrap().block_key, "minecraft:air");
    assert!(r.default_state("minecraft:not_a_block").is_none());
    assert!(r.item("minecraft:not_an_item").is_none());
    assert_eq!(
        r.state_id(
            "minecraft:oak_slab",
            &[("type", "top"), ("waterlogged", "true")]
        ),
        Some(16002)
    );
    assert!(
        r.state_id("minecraft:oak_slab", &[("type", "top"), ("type", "top")])
            .is_none()
    );
    assert!(
        r.state_id(
            "minecraft:oak_slab",
            &[("type", "invented"), ("waterlogged", "true")]
        )
        .is_none()
    );
    assert!(
        r.state_id("minecraft:oak_slab", &[("type", "top")])
            .is_none()
    );
}
#[test]
fn tag_closure_and_entity_dimensions_are_facts_not_spawned_entities() {
    let r = registry();
    assert_eq!(
        r.in_item_tag("minecraft:logs", "minecraft:oak_log"),
        Some(true)
    );
    assert_eq!(
        r.in_block_tag("minecraft:logs", "minecraft:oak_log"),
        Some(true)
    );
    assert_eq!(
        r.in_item_tag("minecraft:logs", "minecraft:stone"),
        Some(false)
    );
    assert_eq!(r.in_item_tag("minecraft:unknown", "minecraft:stone"), None);
    assert_eq!(r.entity("minecraft:marker").unwrap().width, 0.);
    assert_eq!(r.entity("minecraft:player").unwrap().width, 0.6);
    assert!(r.entity("minecraft:not_a_mob").is_none());
}
#[test]
fn every_item_but_air_can_use_stable_slots_with_version_checked_limits() {
    let facts = registry();
    let slots = ItemRegistry::java264();
    let mut n = 0;
    for key in facts.item_keys() {
        let row = facts.item(key).unwrap();
        let max = u16::from(row.stack_size);
        if key == "minecraft:air" {
            assert!(StableStack::checked(slots, key, 1, 0).is_err());
            continue;
        }
        let wear = row.max_damage.saturating_sub(1);
        let stack = StableStack::checked(slots, key, max, wear).unwrap();
        assert_eq!(stack.item_key(), key);
        assert!(StableStack::checked(slots, key, max + 1, wear).is_err());
        if row.max_damage > 0 {
            assert!(StableStack::checked(slots, key, 1, row.max_damage).is_err());
        }
        n += 1;
    }
    assert_eq!(n, 1685);
    let mut inv = StableInventory::default();
    inv.set(
        35,
        Some(StableStack::checked(slots, "minecraft:diamond_pickaxe", 1, 42).unwrap()),
        slots,
    )
    .unwrap();
    let bytes = inv.encode(slots).unwrap();
    assert_eq!(StableInventory::decode(&bytes, slots).unwrap(), inv);
    let wrong = String::from_utf8(bytes).unwrap().replace("26.4", "26.3");
    assert!(StableInventory::decode(wrong.as_bytes(), slots).is_err());
}
#[test]
fn exactly_the_verified_five_crafting_remainders_not_use_remainders() {
    let r = registry();
    let expected = [
        ("minecraft:dragon_breath", "minecraft:glass_bottle"),
        ("minecraft:honey_bottle", "minecraft:glass_bottle"),
        ("minecraft:water_bucket", "minecraft:bucket"),
        ("minecraft:milk_bucket", "minecraft:bucket"),
        ("minecraft:lava_bucket", "minecraft:bucket"),
    ];
    assert_eq!(
        r.item_keys()
            .filter(|k| r.item(k).unwrap().crafting_remainder.is_some())
            .count(),
        5
    );
    for (k, v) in expected {
        assert_eq!(r.item(k).unwrap().crafting_remainder, Some(v));
    }
    assert_eq!(r.item("minecraft:potion").unwrap().crafting_remainder, None);
}

#[test]
fn single_property_lookup_matches_full_decoding_for_every_state() {
    let r = atomic_client::registry264::registry();
    for id in 0..37840 {
        let state = r.state_key(id).unwrap();
        for (k, v) in state.properties {
            assert_eq!(r.state_property(id, k), Some(v), "{id} {k}");
        }
        assert!(r.state_property(id, "atomic:not_a_property").is_none());
    }
    assert!(r.state_property(37840, "type").is_none());
}
