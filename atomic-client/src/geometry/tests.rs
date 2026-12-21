use super::*;

const ORIGIN: [i32; 3] = [-4, 2, -8];
const EPS: f64 = 1e-10;

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < EPS, "expected {b}, got {a}");
}

#[test]
fn three_slab_types_define_three_distinct_shapes() {
    assert_eq!(
        SlabKind::Bottom.shape().endpoints(),
        [[0., 0., 0.], [1., 0.5, 1.]]
    );
    assert_eq!(
        SlabKind::Top.shape().endpoints(),
        [[0., 0.5, 0.], [1., 1., 1.]]
    );
    assert_eq!(SlabKind::Double.shape(), Aabb::FULL);
}

#[test]
fn clip_hits_the_real_face_not_the_surrounding_cell() {
    let bottom = SlabKind::Bottom.shape().at(ORIGIN);
    let above = bottom.clip([-3.5, 4., -7.5], [0., -3., 0.], 2.).unwrap();
    close(above.distance, 1.5);
    assert_eq!(
        above.face,
        Some(Face {
            axis: 1,
            positive: true
        })
    );
    assert_eq!(above.point, [-3.5, 2.5, -7.5]);

    let top = SlabKind::Top.shape().at(ORIGIN);
    let beneath = top.clip([-3.5, 1., -7.5], [0., 6., 0.], 2.).unwrap();
    close(beneath.distance, 1.5);
    assert_eq!(
        beneath.face,
        Some(Face {
            axis: 1,
            positive: false
        })
    );
    assert!(top.clip([-3.5, 1., -7.5], [0., 6., 0.], 1.49).is_none());
}

#[test]
fn empty_half_and_parallel_boundary_are_not_targets() {
    let slab = SlabKind::Bottom.shape();
    for y in [0.5, 0.75] {
        assert!(slab.clip([-1., y, 0.5], [1., 0., 0.], 10.).is_none());
    }
    let h = slab.clip([-1., 0.49, 0.5], [1., 0., 0.], 10.).unwrap();
    close(h.distance, 1.);
    assert_eq!(
        h.face,
        Some(Face {
            axis: 0,
            positive: false
        })
    );
    assert!(slab.clip([0.5, 0.5, 0.5], [0., 1., 0.], 1.).is_none());
    assert_eq!(
        slab.clip([0.5, 0.5, 0.5], [0., -1., 0.], 0.).unwrap().face,
        Some(Face {
            axis: 1,
            positive: true
        })
    );
    let inside = slab.clip([0.5, 0.2, 0.5], [0., -1., 0.], 0.).unwrap();
    assert_eq!(inside.face, None);
    assert_eq!(inside.distance, 0.);
}

#[test]
fn corner_face_is_deterministic_and_direction_is_normalized() {
    let h = Aabb::FULL
        .clip([-1., -1., 0.5], [10., 10., 0.], 4.)
        .unwrap();
    close(h.distance, 2_f64.sqrt());
    assert_eq!(
        h.face,
        Some(Face {
            axis: 0,
            positive: false
        })
    );
    assert_eq!(h.point, [0., 0., 0.5]);
    assert!(Aabb::FULL.clip([-1., 0., 0.5], [1., 1., 0.], 10.).is_none());
}

#[test]
fn swept_body_stops_at_half_collides_only_if_other_axes_overlap() {
    let obstacle = SlabKind::Bottom.shape().at(ORIGIN);
    let from_above = Aabb::new([-3.7, 3.25, -7.7], [-3.1, 5.05, -7.1]).unwrap();
    close(obstacle.limit_motion(from_above, 1, -6.).unwrap(), -0.75);
    let beside = Aabb::new([-5., 2.4, -7.7], [-4.4, 4.2, -7.1]).unwrap();
    close(obstacle.limit_motion(beside, 0, 3.).unwrap(), 0.4);
    let clear = Aabb::new([-5., 2.5, -7.7], [-4.4, 4.3, -7.1]).unwrap();
    assert_eq!(obstacle.limit_motion(clear, 0, 3.), Some(3.));
    assert!(!obstacle.overlaps(clear));
    let right = Aabb::new([-2.8, 2.4, -7.7], [-2.2, 4.2, -7.1]).unwrap();
    close(obstacle.limit_motion(right, 0, -6.).unwrap(), -0.2);
}

#[test]
fn rejects_empty_or_nonfinite_geometry_and_motion() {
    assert!(Aabb::new([0.; 3], [0., 1., 1.]).is_none());
    assert!(Aabb::new([f64::NAN, 0., 0.], [1.; 3]).is_none());
    assert!(Aabb::FULL.clip([0.; 3], [0.; 3], 10.).is_none());
    assert!(Aabb::FULL.clip([0.; 3], [1., 0., 0.], -1.).is_none());
    assert!(
        Aabb::FULL
            .clip([0.; 3], [1., 0., 0.], f64::INFINITY)
            .is_none()
    );
    assert!(Aabb::FULL.limit_motion(Aabb::FULL, 3, 0.).is_none());
    assert!(Aabb::FULL.limit_motion(Aabb::FULL, 0, f64::NAN).is_none());
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    schema: String,
    version: String,
    blocks: usize,
    states: Vec<ReferenceRow>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ReferenceRow {
    kind: SlabKind,
    waterlogged: bool,
    block: String,
    selection: [[f64; 3]; 2],
    collision: [[f64; 3]; 2],
    occlusion: [[f64; 3]; 2],
    visual: [[f64; 3]; 2],
}
#[test]
fn match_all_pinned_static_slab_vectors_when_supplied() {
    let Some(path) = std::env::var_os("ATOMIC_TEST_SLAB_GEOMETRY") else {
        return;
    };
    let r: Reference = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(r.schema, "atomic_slab_static_reference_v1");
    assert_eq!(r.version, "26.3");
    assert_eq!(r.blocks, 101);
    assert_eq!(r.states.len(), 606);
    let mut keys = std::collections::BTreeSet::new();
    for s in r.states {
        assert!(s.block.starts_with("minecraft:") && s.block.ends_with("_slab"));
        assert!(keys.insert((s.block, s.kind, s.waterlogged)));
        for box_shape in [s.collision, s.selection, s.occlusion, s.visual] {
            assert_eq!(s.kind.shape().endpoints(), box_shape);
        }
    }
}
