use super::super::stairs::{self, Corner, Facing, Half};
use super::*;

const Z0: [i32; 3] = [0; 3];

fn one(cell: [i32; 3], mask: u8) -> impl Fn([i32; 3]) -> u8 {
    move |n| if n == cell { mask } else { 0 }
}

#[test]
fn quarter_faces_are_on_the_outside_even_when_neighbors_cover_only_half() {
    let full = facets(Z0, one(Z0, 0xff));
    assert_eq!(full.len(), 24);
    assert!(
        full.iter()
            .all(|q| q.part[q.face.axis] == u8::from(q.face.positive))
    );
    let bottom = facets(Z0, one(Z0, 0x0f));
    assert_eq!(bottom.len(), 16);
    assert!(bottom.iter().all(|q| q.part[1] == 0));
    let partial = facets(Z0, |c| match c {
        [0, 0, 0] => 0xff,
        [-1, 0, 0] => 0x0f,
        _ => 0,
    });
    assert_eq!(partial.len(), 22);
    assert!(
        partial
            .iter()
            .filter(|q| q.face
                == Face {
                    axis: 0,
                    positive: false
                })
            .all(|q| q.part[1] == 1)
    );
    let abutted = facets(Z0, |c| match c {
        [0, 0, 0] | [1, 0, 0] => 0xff,
        _ => 0,
    });
    assert_eq!(abutted.len(), 20);
}

#[test]
fn inner_stair_riser_is_exposed_but_no_face_hides_inside_the_mask() {
    let m = stairs::mask(Facing::North, Half::Bottom, Corner::Straight);
    let fs = facets(Z0, one(Z0, m));
    assert_eq!(fs.len(), 22);
    let riser = fs.iter().filter(|q| {
        q.part[1] == 1
            && q.part[2] == 0
            && q.face
                == Face {
                    axis: 2,
                    positive: true,
                }
    });
    assert_eq!(riser.count(), 2);
    for f in fs {
        let local = f.part;
        let edge = local[f.face.axis] != u8::from(f.face.positive);
        if edge {
            let mut inside = local;
            inside[f.face.axis] ^= 1;
            assert!(!filled(m, inside));
        }
    }
}

#[test]
fn aim_hits_the_stair_riser_not_the_empty_front_quarters() {
    let m = stairs::mask(Facing::North, Half::Bottom, Corner::Straight);
    let result = trace([0.25, 0.75, 2.0], [0., 0., -8.], 6., one(Z0, m)).unwrap();
    assert_eq!(
        (result.cell, result.hit.point, result.hit.distance),
        (Z0, [0.25, 0.75, 0.5], 1.5)
    );
    assert_eq!(
        result.hit.face,
        Some(Face {
            axis: 2,
            positive: true
        })
    );
    let short = trace([0.25, 0.75, 2.0], [0., 0., -8.], 1.49, one(Z0, m));
    assert!(short.is_none());
}

#[test]
fn aiming_along_a_shared_seam_hits_but_grazing_a_silhouette_does_not() {
    let m = stairs::mask(Facing::North, Half::Bottom, Corner::Straight);
    let open = |x| trace([x, 0.75, 2.0], [0., 0., -1.], 6., one(Z0, m));
    assert_eq!(open(0.5).unwrap().hit.point, [0.5, 0.75, 0.5]);
    assert!(open(0.).is_none());
    let interior = trace([0.5, 0.75, 0.25], [1., 0., 0.], 0., one(Z0, m)).unwrap();
    assert_eq!(interior.hit.distance, 0.);
    assert_eq!(interior.hit.face, None);
    let boundary_in = trace([0.25, 0.75, 0.5], [0., 0., -1.], 0., one(Z0, m)).unwrap();
    assert_eq!(
        boundary_in.hit.face,
        Some(Face {
            axis: 2,
            positive: true
        })
    );
    assert!(trace([0.25, 0.75, 0.5], [0., 0., 1.], 0., one(Z0, m)).is_none());
}

#[test]
fn trace_skips_empty_quarters_across_a_negative_cell_boundary() {
    let m = stairs::mask(Facing::North, Half::Bottom, Corner::OuterLeft);
    let result = trace([-1.25, 1.75, 2.], [0., 0., -1.], 6., |c| match c {
        [-2, 1, 1] => m,
        [-2, 1, -1] => 0xff,
        _ => 0,
    })
    .unwrap();
    assert_eq!(result.cell, [-2, 1, -1]);
    assert_eq!(
        (result.hit.point, result.hit.distance),
        ([-1.25, 1.75, 0.], 2.)
    );
}

#[test]
fn diagonal_corner_uses_stable_external_axis_and_bad_inputs_stop() {
    let corner = trace([-1., -1., 0.25], [3., 3., 0.], 4., one(Z0, 0xff)).unwrap();
    assert_eq!(
        corner.hit.face,
        Some(Face {
            axis: 0,
            positive: false
        })
    );
    assert!((corner.hit.distance - 2_f64.sqrt()).abs() < 1e-12);
    assert!(trace([0.; 3], [0.; 3], 3., one(Z0, 0xff)).is_none());
    assert!(trace([0.; 3], [0., 1., 0.], f64::INFINITY, one(Z0, 0xff)).is_none());
    assert!(trace([0., f64::NAN, 0.], [0., 1., 0.], 1., one(Z0, 0xff)).is_none());
}

fn occupied_slow(mask: u8, p: [u8; 3]) -> bool {
    const EXPECTED: [[u8; 3]; 8] = [
        [0, 0, 0],
        [1, 0, 0],
        [1, 0, 1],
        [0, 0, 1],
        [0, 1, 0],
        [1, 1, 0],
        [1, 1, 1],
        [0, 1, 1],
    ];
    EXPECTED
        .iter()
        .enumerate()
        .any(|(i, v)| *v == p && mask & (1 << i) != 0)
}

#[test]
fn cardinal_rays_exhaust_every_mask_signed_axis_and_station_in_negative_world() {
    let c = [-3, -2, -4];
    for m in 0..=u8::MAX {
        for a in 0..3 {
            for sign in [-1, 1] {
                for u in 0..2 {
                    for v in 0..2 {
                        let mut q = [0; 3];
                        let a1 = (a + 1) % 3;
                        let a2 = (a + 2) % 3;
                        q[a1] = u;
                        q[a2] = v;
                        let mut o = c.map(f64::from);
                        o[a1] += 0.25 + 0.5 * f64::from(u);
                        o[a2] += 0.25 + 0.5 * f64::from(v);
                        o[a] += if sign == 1 { -1. } else { 2. };
                        let mut d = [0.; 3];
                        d[a] = f64::from(sign) * 4.;
                        let cands = if sign == 1 { [0, 1] } else { [1, 0] };
                        let expected = cands.into_iter().find(|&n| {
                            let mut q = q;
                            q[a] = n;
                            occupied_slow(m, q)
                        });
                        let observed = trace(o, d, 3., one(c, m));
                        match (observed, expected) {
                            (None, None) => {}
                            (Some(h), Some(n)) => {
                                assert_eq!(h.cell, c);
                                assert_eq!(
                                    h.hit.face,
                                    Some(Face {
                                        axis: a,
                                        positive: sign < 0
                                    })
                                );
                                let target =
                                    f64::from(c[a]) + 0.5 * f64::from(n + u8::from(sign < 0));
                                assert_eq!(h.hit.point[a], target);
                                assert_eq!(h.hit.distance, (target - o[a]).abs());
                            }
                            (x, y) => panic!(
                                "mask {m} axis {a} sign {sign} vector {q:?} got {x:?} expected {y:?}"
                            ),
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn every_mask_matches_independent_shared_face_area_identity() {
    for mask in 0..=u8::MAX {
        let mut pairs = 0;
        for x in 0..2 {
            for y in 0..2 {
                for z in 0..2 {
                    let p = [x, y, z];
                    if !occupied_slow(mask, p) {
                        continue;
                    }
                    for i in 0..3 {
                        if p[i] == 0 {
                            let mut n = p;
                            n[i] = 1;
                            pairs += usize::from(occupied_slow(mask, n));
                        }
                    }
                }
            }
        }
        let exterior = facets(Z0, one(Z0, mask));
        assert_eq!(exterior.len(), 6 * mask.count_ones() as usize - 2 * pairs);
        let faces: std::collections::BTreeSet<_> = exterior
            .into_iter()
            .map(|f| (f.part, f.face.axis, f.face.positive))
            .collect();
        assert_eq!(faces.len(), 6 * mask.count_ones() as usize - 2 * pairs);
    }
}
