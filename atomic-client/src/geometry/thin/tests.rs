use super::super::Face;
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn gate_remains_selectable_when_open_but_owner_can_walk_through() {
    for facing in FACINGS {
        for in_wall in [false, true] {
            let open = ThinState::Gate {
                facing,
                open: true,
                in_wall,
            };
            let shut = ThinState::Gate {
                facing,
                open: false,
                in_wall,
            };
            let select = open.boxes(Channel::Selection).collect::<Vec<_>>();
            assert_eq!(select.len(), 1);
            assert_eq!(
                select[0].endpoints()[1][1],
                if in_wall { 13. / 16. } else { 1. }
            );
            assert_eq!(shut.boxes(Channel::Selection).next(), Some(select[0]));
            assert!(open.boxes(Channel::Collision).next().is_none());
            assert!(open.boxes(Channel::Camera).next().is_none());
            assert_eq!(open.boxes(Channel::Occlusion).count(), 2);
            let block = shut.boxes(Channel::Collision).next().unwrap();
            assert_eq!(block.endpoints()[1][1], 1.5);
            let tile = block.at([-7, -10, -2]);
            assert_eq!(tile.endpoints()[1][1], -8.5);
            let over = Aabb::new([-7., -9., -2.], [-6., -8.6, -1.]).unwrap();
            assert!(tile.overlaps(over));
        }
    }
}

#[test]
fn same_axis_placed_wall_states_do_not_merge_selection_and_collision_heights() {
    let v = ThinState::Wall {
        up: false,
        arms: [
            WallSide::Low,
            WallSide::None,
            WallSide::Tall,
            WallSide::None,
        ],
    };
    let s = v.boxes(Channel::Selection).collect::<Vec<_>>();
    assert_eq!(s.len(), 3);
    assert_eq!(
        s.iter().map(|b| b.endpoints()[1][1]).collect::<Vec<_>>(),
        [1., 14. / 16., 1.]
    );
    assert!(
        v.boxes(Channel::Collision)
            .all(|b| b.endpoints()[1][1] == 1.5)
    );
    assert_eq!(v.boxes(Channel::Occlusion).collect::<Vec<_>>(), s);
    assert!(v.boxes(Channel::Interaction).next().is_none());
    let empty = ThinState::Wall {
        up: false,
        arms: [WallSide::None; 4],
    };
    assert!(empty.boxes(Channel::Selection).next().is_none());
    assert!(empty.boxes(Channel::Collision).next().is_none());
}

#[test]
fn paths_into_missing_fence_arms_stay_open_and_edges_are_not_full_blocks() {
    let v = ThinState::Fence([true, false, false, true]);
    let occupied = v.boxes(Channel::Collision).collect::<Vec<_>>();
    let ray = |x, z| {
        occupied
            .iter()
            .filter_map(|b| b.clip([x, 2., z], [0., -1., 0.], 3.))
            .next()
    };
    assert_eq!(ray(0.5, 0.12).unwrap().point[1], 1.5);
    assert_eq!(ray(0.12, 0.5).unwrap().point[1], 1.5);
    assert!(ray(0.88, 0.5).is_none());
    assert!(ray(0.5, 0.88).is_none());
    assert!(ray(0.125, 0.125).is_none());
    let pane = ThinState::Pane([true; 4]);
    assert_eq!(pane.boxes(Channel::Selection).count(), 5);
    assert_eq!(pane.boxes(Channel::Occlusion).count(), 0);
    assert_eq!(pane.boxes(Channel::Camera).count(), 0);
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    schema: String,
    version: String,
    materials: BTreeMap<String, usize>,
    states: BTreeMap<String, usize>,
    distinct: BTreeMap<String, usize>,
    samples: Vec<Case>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    family: String,
    properties: BTreeMap<String, String>,
    channels: [Vec<[u8; 6]>; 5],
}

fn occupancy(bounds: impl IntoIterator<Item = [u8; 6]>, disjoint: bool) -> [u16; 384] {
    let mut scene = [0u16; 384];
    for [xa, ya, za, xb, yb, zb] in bounds {
        assert!(xa < xb && ya < yb && za < zb && xb <= 16 && yb <= 24 && zb <= 16);
        let x = ((((1u32 << (xb - xa)) - 1) as u16) << xa) as u16;
        for y in usize::from(ya)..usize::from(yb) {
            for z in usize::from(za)..usize::from(zb) {
                let row = &mut scene[y * 16 + z];
                if disjoint {
                    assert_eq!(*row & x, 0, "overlap exposes internal faces");
                }
                *row |= x;
            }
        }
    }
    scene
}

fn bool_prop(p: &BTreeMap<String, String>, name: &str) -> bool {
    match p[name].as_str() {
        "false" => false,
        "true" => true,
        _ => panic!("invalid bool"),
    }
}

fn public_bounds(b: Aabb) -> [u8; 6] {
    let [a, b] = b.endpoints().map(|p| {
        p.map(|x| {
            let q = x * 16.;
            assert!(q.is_finite() && q == q.floor() && (0. ..=24.).contains(&q));
            q as u8
        })
    });
    [a[0], a[1], a[2], b[0], b[1], b[2]]
}

#[test]
fn rust_channels_match_all_exact_26_3_thin_vectors_when_supplied() {
    let Some(path) = std::env::var_os("ATOMIC_TEST_STATIC_THIN") else {
        eprintln!("No ATOMIC_TEST_STATIC_THIN: external exact reference check not exercised");
        return;
    };
    let input = std::fs::read(path).unwrap();
    let r: Reference = serde_json::from_slice(&input).unwrap();
    let report = [
        ("fence", 14, 448, 16),
        ("gate", 13, 416, 16),
        ("wall", 32, 10368, 162),
        ("pane", 17, 544, 16),
        ("bars", 9, 288, 16),
    ];
    assert_eq!(
        (r.schema.as_str(), r.version.as_str(), r.samples.len()),
        ("atomic_thin_static_reference_v1", "26.3", 226)
    );
    assert_eq!(
        r.materials,
        report.map(|(k, m, _, _)| (k.to_owned(), m)).into()
    );
    assert_eq!(
        r.states,
        report.map(|(k, _, s, _)| (k.to_owned(), s)).into()
    );
    assert_eq!(
        r.distinct,
        report.map(|(k, _, _, d)| (k.to_owned(), d)).into()
    );
    let channels = [
        Channel::Selection,
        Channel::Collision,
        Channel::Occlusion,
        Channel::Camera,
        Channel::Interaction,
    ];
    let dirs = ["north", "east", "south", "west"];
    let mut signatures = BTreeSet::new();
    let mut counts = BTreeMap::new();
    for x in r.samples {
        let p = &x.properties;
        let v = match x.family.as_str() {
            "fence" | "pane" | "bars" => {
                let sides = dirs.map(|q| bool_prop(p, q));
                assert_eq!(p.len(), 4);
                if x.family == "fence" {
                    ThinState::Fence(sides)
                } else {
                    ThinState::Pane(sides)
                }
            }
            "gate" => {
                assert_eq!(p.len(), 3);
                let f = dirs.iter().position(|q| *q == p["facing"]).unwrap();
                ThinState::Gate {
                    facing: FACINGS[f],
                    in_wall: bool_prop(p, "in_wall"),
                    open: bool_prop(p, "open"),
                }
            }
            "wall" => {
                let arms = dirs.map(|q| match p[q].as_str() {
                    "none" => WallSide::None,
                    "low" => WallSide::Low,
                    "tall" => WallSide::Tall,
                    _ => panic!("invalid arm"),
                });
                assert_eq!(p.len(), 5);
                ThinState::Wall {
                    up: bool_prop(p, "up"),
                    arms,
                }
            }
            _ => panic!("unexpected family"),
        };
        for (c, target) in channels.into_iter().zip(x.channels) {
            assert_eq!(
                occupancy(v.boxes(c).map(public_bounds), true),
                occupancy(target, false),
                "{:?} {:?} {:?}",
                x.family,
                p,
                c
            );
        }
        assert!(signatures.insert((x.family.clone(), x.properties)));
        *counts.entry(x.family).or_insert(0) += 1;
    }
    assert_eq!(counts, r.distinct);
}

#[test]
fn thin_ray_crosses_real_internal_seam_and_rejects_outer_tangency() {
    let v = ThinState::Fence([true, false, false, false]);
    let cell = [-4, -3, -9];
    // Seam between the north arm and post, tested by pulling straight down.
    let x = f64::from(cell[0]) + 0.5;
    let y = f64::from(cell[1]) + 2.;
    let z = f64::from(cell[2]) + 6. / 16.;
    let origin = [x, y, z];
    let dir = [0., -13., 0.];
    assert!(
        v.boxes(Channel::Selection)
            .all(|p| p.at(cell).clip(origin, dir, 1.).is_none())
    );
    let hit = v
        .select(cell, origin, dir, 1.)
        .expect("seam is inside the solid union");
    assert_eq!(hit.distance, 1.);
    assert_eq!(hit.point, [x, -2., z]);
    assert_eq!(
        hit.face,
        Some(Face {
            axis: 1,
            positive: true
        })
    );
    assert!(v.select(cell, origin, dir, 1. - f64::EPSILON).is_none());
    assert!(
        v.select(cell, [f64::from(cell[0]) + 6. / 16., y, z], dir, 2.)
            .is_none()
    );
    // On the seam, but strictly inside from every spatial side.
    let hit = v.select(cell, [x, -2.5, z], [1., 0., 0.], 0.).unwrap();
    assert_eq!(hit.distance, 0.);
    assert_eq!(hit.face, None);
    // The disabled south arm and an outer silhouette are not selected.
    assert!(
        v.select(cell, [x, y, f64::from(cell[2]) + 0.875], dir, 2.)
            .is_none()
    );
}

#[test]
fn thin_ray_reports_exact_signed_cardinal_hit_across_an_open_gate() {
    let s = ThinState::Gate {
        facing: Facing::North,
        in_wall: false,
        open: true,
    };
    for tile in [[2, 0, 3], [-13, -3, -4]] {
        let [x, y, z] = tile.map(f64::from);
        let got = s
            .select(tile, [x + 0.5, y + 0.5, z + 2.], [0., 0., -3.], 1.375)
            .unwrap();
        assert_eq!(got.distance, 1.375);
        assert_eq!(got.point, [x + 0.5, y + 0.5, z + 10. / 16.]);
        assert_eq!(
            got.face,
            Some(Face {
                axis: 2,
                positive: true
            })
        );
        let reverse = s
            .select(tile, [x + 0.5, y + 0.5, z - 1.], [0., 0., 3.], 1.375)
            .unwrap();
        assert_eq!(reverse.distance, 1.375);
        assert_eq!(reverse.point, [x + 0.5, y + 0.5, z + 6. / 16.]);
        assert_eq!(
            reverse.face,
            Some(Face {
                axis: 2,
                positive: false
            })
        );
        assert!(
            s.select(tile, [x + 0.5, y + 1., z + 2.], [0., 0., -3.], 3.)
                .is_none()
        );
        assert!(
            s.select(tile, [x + 0.5, y + 0.5, z + 2.], [0.; 3], 3.)
                .is_none()
        );
        assert!(
            s.select(tile, [x + 0.5, y + 0.5, z + 2.], [0., 0., -3.], f64::NAN)
                .is_none()
        );
    }
}

#[test]
fn thin_diagonal_at_exact_reach_matches_the_single_box_oracle() {
    // Closed/open share a selection box. Use a single analytic box as an
    // independent check of grid metrics, including strict maximum reach.
    let mut witnesses = 0;
    for cell in [[-13, -15, 2], [5, 11, -11]] {
        let [x, y, z] = cell.map(f64::from);
        for facing in FACINGS {
            let g = ThinState::Gate {
                facing,
                in_wall: true,
                open: true,
            };
            let solid = g.boxes(Channel::Selection).next().unwrap().at(cell);
            for aim in [0.41, 0.5, 0.63] {
                let t = [x + aim, y + 0.32, z + 0.49];
                for h in [-1.25, 2.1, 3.8] {
                    for xo in [-3.6, 2.0] {
                        for zo in [-4.3, 1.9] {
                            let o = [x + xo, y + h, z + zo];
                            let d = std::array::from_fn(|i| t[i] - o[i]);
                            let Some(want) = solid.clip(o, d, 32.) else {
                                continue;
                            };
                            let got=g.select(cell,o,d,want.distance)
                                .unwrap_or_else(||panic!("no exact-reach hit, {cell:?}/{facing:?}, {o:?}, {d:?}, {want:?}"));
                            assert!((got.distance - want.distance).abs() <= 2e-14);
                            assert_eq!(got.face, want.face);
                            assert!(
                                got.point
                                    .into_iter()
                                    .zip(want.point)
                                    .all(|(a, b)| (a - b).abs() <= 2e-14)
                            );
                            let below = (want.distance - 1e-12).max(0.);
                            assert!(g.select(cell, o, d, below).is_none());
                            witnesses += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(witnesses >= 180);
}

#[test]
fn thin_reentrant_corner_has_an_exposed_face_even_when_destination_borders_are_internal() {
    // At x=z=6/16 both one-axis predecessors are occupied arms.
    // The true NW predecessor is empty. Detect the exposed pair touching it.
    let f = ThinState::Fence([true, false, false, true]);
    let found = f
        .select([0; 3], [5. / 16., 0.5, 5. / 16.], [1., 0., 1.], 1.)
        .unwrap();
    assert_eq!(found.point, [6. / 16., 0.5, 6. / 16.]);
    assert!(found.distance > 0.);
    assert_eq!(
        found.face,
        Some(Face {
            axis: 0,
            positive: false
        })
    );
}

#[test]
fn thin_mixed_signs_from_exact_box_corner_keep_both_entry_axes_at_t0() {
    let g = ThinState::Gate {
        facing: Facing::North,
        in_wall: true,
        open: false,
    };
    let point = [0., 0.5, 10. / 16.];
    let dir = [1., 0., -1.];
    let oracle = g
        .boxes(Channel::Selection)
        .next()
        .unwrap()
        .clip(point, dir, 0.)
        .unwrap();
    let actual = g.select([0; 3], point, dir, 0.).unwrap();
    assert_eq!(
        oracle.face,
        Some(Face {
            axis: 0,
            positive: false
        })
    );
    assert_eq!(actual, oracle);
}
