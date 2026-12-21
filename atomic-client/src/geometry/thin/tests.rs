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
