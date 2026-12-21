use atomic_client::shared_cubes::{Channel, CubeRegistry, Face};

#[test]
fn concrete_and_terracotta_share_one_model_but_keep_their_own_keys_and_facts() {
    let source = CubeRegistry::embedded();
    assert_eq!(source.len(), 33);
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
