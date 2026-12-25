use atomic_client::{
    geometry::Aabb,
    registry264::registry,
    shapes264::{Channel as C, Evidence as E, shapes},
};
#[test]
fn every_state_has_five_channels_and_contextual_shapes_are_not_mislabeled_as_static() {
    let s = shapes();
    assert_eq!(s.counts(), [1311, 37840, 936, 956]);
    let mut outline = 0;
    let mut collision = 0;
    let mut first = None;
    for id in 0..37840 {
        for c in [
            C::Outline,
            C::Collision,
            C::Interaction,
            C::Occlusion,
            C::Camera,
        ] {
            let f = s.sample(id, c).unwrap();
            assert!(f.boxes.len() <= 15);
            for b in f.boxes {
                let [lo, hi] = b.endpoints();
                assert!((0..3).all(|a| lo[a] < hi[a] && lo[a] >= -0.25 && hi[a] <= 1.5));
            }
            if f.evidence == E::NeedsWorldContext {
                if c == C::Outline {
                    outline += 1;
                    first.get_or_insert(id);
                } else if c == C::Collision {
                    collision += 1;
                } else {
                    panic!()
                }
            }
        }
    }
    assert_eq!((outline, collision, first), (110, 52, Some(46)));
    assert_eq!(
        registry().state_key(46).unwrap().block_key,
        "minecraft:mangrove_propagule"
    );
    assert!(s.sample(37840, C::Collision).is_none());
}
#[test]
fn different_channels_produce_different_actual_rays_and_keep_empty_and_protruding_shapes() {
    let s = shapes();
    let reg = registry();
    let bottom = reg
        .state_id(
            "minecraft:oak_slab",
            &[("waterlogged", "false"), ("type", "bottom")],
        )
        .unwrap();
    let double = reg
        .state_id(
            "minecraft:oak_slab",
            &[("type", "double"), ("waterlogged", "false")],
        )
        .unwrap();
    let ray = |id, ch| {
        s.sample(id, ch)
            .unwrap()
            .boxes
            .iter()
            .filter_map(|b| {
                b.at([-16, 3, 16])
                    .clip([-15.5, 6., 16.5], [0., -1., 0.], 5.)
            })
            .map(|h| h.distance)
            .min_by(f64::total_cmp)
    };
    assert_eq!(ray(bottom, C::Collision), Some(2.5));
    assert_eq!(ray(double, C::Outline), Some(2.));
    let gate = |open| {
        reg.state_id(
            "minecraft:oak_fence_gate",
            &[
                ("powered", "false"),
                ("in_wall", "false"),
                ("facing", "north"),
                ("open", open),
            ],
        )
        .unwrap()
    };
    assert!(
        s.sample(gate("true"), C::Collision)
            .unwrap()
            .boxes
            .is_empty()
    );
    assert_eq!(ray(gate("false"), C::Collision), Some(1.5));
    assert_eq!(ray(gate("false"), C::Outline), Some(2.));
    assert_ne!(s.sample(gate("true"), C::Outline).unwrap().boxes.len(), 0);
    assert!(s.sample(0, C::Collision).unwrap().boxes.is_empty());
    let stone = reg.default_state("minecraft:stone").unwrap();
    assert_eq!(s.sample(stone, C::Collision).unwrap().boxes, &[Aabb::FULL]);
    assert!(s.sample(stone, C::Interaction).unwrap().boxes.is_empty());
    let sp = s.properties("minecraft:stone").unwrap();
    assert_eq!(
        (sp.hardness, sp.blast_resistance, sp.item, sp.requires_tool),
        (1.5, 6., Some("minecraft:stone"), true)
    );
    assert!(s.properties("minecraft:air").unwrap().item.is_none());
    assert!(s.properties("minecraft:typo").is_none());
}
