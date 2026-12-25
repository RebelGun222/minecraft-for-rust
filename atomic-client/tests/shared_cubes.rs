use atomic_client::shared_cubes::{Channel, CubeRegistry, Face};

#[test]
fn concrete_and_terracotta_share_one_model_but_keep_their_own_keys_and_facts() {
    let source = CubeRegistry::embedded();
    assert_eq!(source.len(), 99);
    assert_eq!(
        source
            .entries()
            .filter(|row| row.creative_version() == 6)
            .count(),
        33
    );
    assert_eq!(source.model_count(), 1);
    let concrete = source.by_atomic("atomic:black_concrete").unwrap();
    let terra = source.by_java("minecraft:terracotta").unwrap();
    assert_eq!(concrete.model_key(), terra.model_key());
    assert_eq!(
        concrete.texture(Face::PositiveX),
        "block/black_concrete.png"
    );
    assert_eq!(terra.texture(Face::NegativeY), "block/terracotta.png");
    assert_eq!(concrete.drop_item(), "atomic:black_concrete");
    assert_eq!(terra.drop_item(), "atomic:terracotta");
    assert_eq!(concrete.stack_capacity(), 64);
    assert_eq!(concrete.hardness(), 1.8);
    assert_eq!(terra.hardness(), 1.25);
    assert_eq!(terra.blast_resistance(), 4.2);
    assert_ne!(terra.hardness(), terra.blast_resistance());
    assert!(concrete.break_ticks().is_none());
    assert!(source.by_java("minecraft:concrete_powder").is_none());
}

#[test]
fn shared_render_does_not_replace_collision_selection_or_empty_interaction() {
    let source = CubeRegistry::embedded();
    let row = source.by_java("minecraft:black_terracotta").unwrap();
    for channel in [
        Channel::Visual,
        Channel::Collision,
        Channel::Selection,
        Channel::Occlusion,
    ] {
        assert_eq!(
            row.bounds(channel).unwrap().endpoints(),
            [[0., 0., 0.], [1., 1., 1.]]
        );
    }
    assert!(row.bounds(Channel::Interaction).is_none());
    assert_eq!(row.light_block(), 15);
    assert_eq!(row.emitted_light(), 0);
}

#[test]
fn rejects_stale_metadata_malformed_textures_and_dangling_item_mapping() {
    let bytes = include_bytes!("../assets/shared-cubes-26.3.json");
    let mut doc: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    doc["target"] = "26.4".into();
    assert!(CubeRegistry::parse(&serde_json::to_vec(&doc).unwrap()).is_err());
    doc["target"] = "26.3".into();
    doc["blocks"][0]["texture"] = "../bad.png".into();
    assert!(CubeRegistry::parse(&serde_json::to_vec(&doc).unwrap()).is_err());
    let mut doc: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    doc["blocks"][0]["item_key"] = "atomic:some_other_thing".into();
    assert!(CubeRegistry::parse(&serde_json::to_vec(&doc).unwrap()).is_err());
    let mut doc: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    doc["blocks"][1] = doc["blocks"][0].clone();
    assert!(CubeRegistry::parse(&serde_json::to_vec(&doc).unwrap()).is_err());
}

#[test]
fn expansion_uses_exact_tag_item_state_and_supported_full_cube_shapes() {
    use atomic_client::{
        registry264::registry,
        shapes264::{Channel as Physical, Evidence, shapes},
    };
    let source = CubeRegistry::embedded();
    let mut families = std::collections::BTreeMap::new();
    for row in source.entries().filter(|row| row.is_expansion()) {
        let reg = registry();
        let java = row.java_key();
        let tag = format!("minecraft:{}", row.family_name());
        *families.entry(row.family_name()).or_insert(0) += 1;
        assert_eq!(reg.in_item_tag(&tag, java), Some(true));
        assert_eq!(reg.in_block_tag(&tag, java), Some(true));
        assert_eq!(reg.item(java).unwrap().stack_size, 64);
        let state = reg.state_id(java, &[]).unwrap();
        assert_eq!(reg.default_state(java), Some(state));
        assert_eq!(shapes().properties(java).unwrap().item, Some(java));
        for (physical, channel) in [
            (Physical::Outline, Channel::Selection),
            (Physical::Collision, Channel::Collision),
            (Physical::Occlusion, Channel::Occlusion),
        ] {
            let observed = shapes().sample(state, physical).unwrap();
            assert_ne!(observed.evidence, Evidence::NeedsWorldContext);
            assert_eq!(observed.boxes.len(), 1);
            assert_eq!(observed.boxes[0].endpoints(), [[0., 0., 0.], [1., 1., 1.]]);
            assert_eq!(row.bounds(channel), Some(observed.boxes[0]));
        }
        assert!(row.bounds(Channel::Interaction).is_none());
        assert_eq!(row.model_key(), "atomic:model/full_cube");
        assert_eq!(
            row.texture(Face::PositiveY),
            format!("block/{}.png", java.strip_prefix("minecraft:").unwrap())
        );
        assert!(row.break_ticks().is_none());
        assert!(source.by_atomic(row.atomic_key()).is_some());
    }
    assert_eq!(
        families.into_iter().collect::<Vec<_>>(),
        vec![("planks", 12), ("stone_bricks", 4), ("wool", 16)]
    );
    // Do NOT duplicate legacy Material::Planks, stateful blocks or unsupported falling sand.
    for denied in [
        "minecraft:oak_planks",
        "minecraft:deepslate",
        "minecraft:sand",
        "minecraft:white_concrete_powder",
        "minecraft:white_glazed_terracotta",
    ] {
        assert!(source.by_java(denied).is_none(), "{denied}");
    }
}

#[test]
fn masonry_identity_shape_and_conditional_loot_are_independent() {
    use atomic_client::{
        harvest264::dry_plan,
        loot264::{HarvestEligibility, Outcome, ordinary_player_drop},
        registry264::registry,
        shapes264::{Channel as Physical, Evidence, shapes},
    };
    let reg = registry();
    let source = CubeRegistry::embedded();
    let mut keys = std::collections::BTreeSet::new();
    for row in source.entries().filter(|r| r.creative_version() == 8) {
        let java = row.java_key();
        assert!(keys.insert(java));
        let state = reg.state_id(java, &[]).unwrap();
        assert_eq!(reg.default_state(java), Some(state));
        let item = reg.item(java).unwrap();
        assert_eq!(item.stack_size, 64);
        assert_eq!(shapes().properties(java).unwrap().item, Some(java));
        for (physical, channel) in [
            (Physical::Outline, Channel::Selection),
            (Physical::Collision, Channel::Collision),
            (Physical::Occlusion, Channel::Occlusion),
        ] {
            let sample = shapes().sample(state, physical).unwrap();
            assert_ne!(sample.evidence, Evidence::NeedsWorldContext);
            assert_eq!(sample.boxes.len(), 1);
            assert_eq!(sample.boxes[0].endpoints(), [[0., 0., 0.], [1., 1., 1.]]);
            assert_eq!(row.bounds(channel), Some(sample.boxes[0]));
        }
        assert!(row.bounds(Channel::Interaction).is_none());
        assert_eq!(row.model_key(), "atomic:model/full_cube");
        assert!(!dry_plan(java, None, 0).unwrap().can_harvest);
        assert!(
            dry_plan(java, Some("minecraft:wooden_pickaxe"), 0)
                .unwrap()
                .can_harvest
        );
        assert_eq!(
            ordinary_player_drop(state, HarvestEligibility::ConfirmedEligible),
            Outcome::Drop {
                item: java.to_string(),
                count: 1
            }
        );
        assert_eq!(
            ordinary_player_drop(state, HarvestEligibility::ConfirmedIneligible),
            Outcome::NoDrop
        );
        assert!(matches!(
            ordinary_player_drop(state, HarvestEligibility::Unknown),
            Outcome::Unsupported(_)
        ));
    }
    assert_eq!(keys.len(), 34);
    for unsupported in [
        "minecraft:deepslate",
        "minecraft:basalt",
        "minecraft:sand",
        "minecraft:magma_block",
        "minecraft:oak_planks",
    ] {
        assert!(source.by_java(unsupported).is_none());
    }
}
