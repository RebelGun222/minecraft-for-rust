use super::*;
use crate::World;

#[test]
fn closed_gate_has_overhanging_body_and_open_gate_remains_selectable() {
    let c = [-5, 1, -3];
    let mut w = World::starter();
    let closed = Gate::closed(Facing::North);
    assert!(w.put_gate(c, closed));
    assert!(!w.put_gate(c, closed));
    assert_eq!(w.gate(c), Some(closed));
    assert_eq!(
        w.collision_boxes(c)
            .into_iter()
            .flatten()
            .next()
            .unwrap()
            .endpoints()[1][1],
        2.5
    );
    let at = [-4.5, 1.5, -1.];
    let ray = [0., 0., -1.];
    assert_eq!(crate::hit(&w, at, ray, 3.).unwrap().0, c);

    assert_eq!(w.use_gate(c, None), Some(true));
    assert!(w.collision_boxes(c).into_iter().all(|b| b.is_none()));
    assert_eq!(crate::hit(&w, at, ray, 3.).unwrap().0, c);
    let overlap = Aabb::new([-4.9, 2.1, -2.61], [-4.1, 2.6, -2.42]).unwrap();
    assert_eq!(w.use_gate(c, Some(overlap)), None);
    assert!(w.gate(c).unwrap().open);
    assert_eq!(w.use_gate(c, None), Some(false));
    assert!(!w.gate(c).unwrap().open);
    assert!(w.set(c, false));
    assert_eq!(w.gate(c), None);
    assert!(w.collision_boxes(c).into_iter().all(|b| b.is_none()));
}

#[test]
fn hitting_empty_space_around_gate_preserves_next_full_block() {
    let c = [0, 1, 2];
    let mut w = World::starter();
    assert!(w.put_gate(c, Gate::closed(Facing::East)));
    assert!(w.place([0, 1, 1], crate::Material::Stone));
    // East-facing has its thin dimension along x. x=0.1 misses.
    assert_eq!(
        crate::hit(&w, [0.1, 1.5, 5.], [0., 0., -1.], 6.).unwrap().0,
        [0, 1, 1]
    );
    let found = crate::hit(&w, [0.5, 1.5, 5.], [0., 0., -1.], 6.).unwrap();
    assert_eq!(found, (c, Some([0, 1, 3])));
}

#[test]
fn optional_gate_data_is_validated_and_roundtrips_with_legacy_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.json");
    let old = b"{\"version\":3,\"blocks\":[[0,0,0]]}";
    std::fs::write(&path, old).unwrap();
    let mut w = World::open(&path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), old);
    assert!(w.gate([0, 1, 0]).is_none());
    assert!(w.put_gate([0, 1, 0], Gate::closed(Facing::East)));
    assert_eq!(w.use_gate([0, 1, 0], None), Some(true));
    w.save(&path).unwrap();
    assert_eq!(
        std::fs::read(dir.path().join("world.pre-gates-v4.json")).unwrap(),
        old
    );
    assert!(World::open(&path).unwrap().gate([0, 1, 0]).unwrap().open);
    let original = std::fs::read(&path).unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(doc["version"], 4);
    let mut invalid = doc.clone();
    invalid["gates"][0][1]["facing"] = serde_json::json!("up");
    let broken = invalid.to_string();
    std::fs::write(&path, &broken).unwrap();
    assert!(World::open(&path).is_err());
    assert!(w.save(&path).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
    let mut invalid = doc;
    invalid["gates"] = serde_json::json!([]);
    assert!(World::from_document(serde_json::from_value(invalid).unwrap()).is_err());
}

#[test]
fn gate_orientation_only_uses_horizontal_finite_input() {
    assert_eq!(
        Gate::from_look([0., -0.8, -1.]).unwrap().facing,
        Facing::North
    );
    assert_eq!(
        Gate::from_look([-1., 0.999, 0.]).unwrap().facing,
        Facing::West
    );
    assert!(Gate::from_look([0., 1., 0.]).is_none());
    assert!(Gate::from_look([0.1, f32::NAN, -1.]).is_none());
    let c = Gate::closed(Facing::West);
    assert!(c.shape().boxes(Channel::Collision).next().is_some());
}

#[test]
fn candidate_spawn_ray_targets_workbench_then_its_placed_gate() {
    let mut w = World::starter();
    let bench = [0, 1, 2];
    let cell = [0, 1, 3];
    assert!(w.place(bench, crate::Material::CraftingTable));
    let eye = crate::movement::Player::spawn(&w).eye().to_array();
    let look = [0., (-0.55_f32).sin(), -(-0.55_f32).cos()];
    assert_eq!(crate::hit(&w, eye, look, 5.), Some((bench, Some(cell))));
    assert!(w.put_gate(cell, Gate::from_look(look).unwrap()));
    assert_eq!(crate::hit(&w, eye, look, 5.).unwrap().0, cell);
    assert_eq!(w.use_gate(cell, None), Some(true));
    assert_eq!(crate::hit(&w, eye, look, 5.).unwrap().0, cell);
}

#[test]
fn own_gate_visual_opens_space_without_moving_the_selection_box() {
    for facing in [Facing::North, Facing::South, Facing::East, Facing::West] {
        let c = Gate::closed(facing);
        let o = Gate { open: true, ..c };
        let north_south = matches!(facing, Facing::North | Facing::South);
        let through = if north_south {
            Aabb::new([0.24, 0., 0.], [0.76, 1., 1.]).unwrap()
        } else {
            Aabb::new([0., 0., 0.24], [1., 1., 0.76]).unwrap()
        };
        assert_eq!(c.model().count(), 6);
        assert!(c.model().any(|b| b.overlaps(through)));
        assert!(o.model().all(|b| !b.overlaps(through)));
        assert_eq!(
            c.shape().boxes(Channel::Selection).next(),
            o.shape().boxes(Channel::Selection).next()
        );
    }
}
