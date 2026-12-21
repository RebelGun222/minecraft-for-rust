use super::*;

const KINDS: [Corner; 5] = [
    Corner::Straight,
    Corner::InnerLeft,
    Corner::InnerRight,
    Corner::OuterLeft,
    Corner::OuterRight,
];
const FACINGS: [Facing; 4] = [Facing::North, Facing::East, Facing::South, Facing::West];

#[test]
fn north_variants_use_the_correct_left_and_right_cells() {
    assert_eq!(mask(Facing::North, Half::Bottom, Corner::Straight), 0x3f);
    assert_eq!(mask(Facing::North, Half::Bottom, Corner::InnerLeft), 0xbf);
    assert_eq!(mask(Facing::North, Half::Bottom, Corner::InnerRight), 0x7f);
    assert_eq!(mask(Facing::North, Half::Bottom, Corner::OuterLeft), 0x1f);
    assert_eq!(mask(Facing::North, Half::Bottom, Corner::OuterRight), 0x2f);
}

#[test]
fn rotates_clockwise_and_reflects_height_without_reflecting_left_right() {
    for s in KINDS {
        let mut quadrant = mask(Facing::North, Half::Bottom, s) >> 4;
        for f in FACINGS {
            let below = mask(f, Half::Bottom, s);
            assert_eq!(below & 15, 15);
            assert_eq!(below >> 4, quadrant);
            assert_eq!(mask(f, Half::Top, s), below.rotate_left(4));
            quadrant = ((quadrant << 1) | (quadrant >> 3)) & 15;
        }
    }
}

#[test]
fn occupied_counts_identify_shape_without_using_input_order() {
    for f in FACINGS {
        for h in [Half::Bottom, Half::Top] {
            for (s, n) in KINDS.into_iter().zip([6, 7, 7, 5, 5]) {
                let m = mask(f, h, s);
                assert_eq!(m.count_ones(), n as u32);
            }
        }
    }
}

#[test]
fn boxes_cover_the_exact_solid_and_share_only_boundaries() {
    for f in FACINGS {
        for h in [Half::Bottom, Half::Top] {
            for c in KINDS {
                let b = boxes(f, h, c).collect::<Vec<_>>();
                assert!((2..=4).contains(&b.len()));
                for (i, u) in b.iter().enumerate() {
                    assert!(b[..i].iter().all(|v| !u.overlaps(*v)));
                }
                let m = mask(f, h, c);
                for y in 0..2 {
                    for (i, [x, z]) in RING.iter().copied().enumerate() {
                        let p = [f64::from(x), y as f64, f64::from(z)].map(|v| v * 0.5);
                        let q = Aabb::new(p, p.map(|v| v + 0.5)).unwrap();
                        let is_solid = m & (1 << (y * 4 + i)) != 0;
                        assert_eq!(b.iter().any(|v| q.overlaps(*v)), is_solid);
                    }
                }
            }
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    schema: String,
    version: String,
    blocks: usize,
    states: usize,
    occupancy_checks: usize,
    masks: Vec<Vector>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    facing: Facing,
    half: Half,
    corner: Corner,
    mask: u8,
}

#[test]
fn rust_masks_match_every_compressed_exact_26_3_vector_when_supplied() {
    let Some(path) = std::env::var_os("ATOMIC_TEST_STATIC_STAIRS") else {
        return;
    };
    let bytes = std::fs::read(path).unwrap();
    let r: Reference = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        (r.schema.as_str(), r.version.as_str()),
        ("atomic_static_stair_masks_v1", "26.3")
    );
    assert_eq!(
        (r.blocks, r.states, r.occupancy_checks, r.masks.len()),
        (97, 7760, 248320, 40)
    );
    let mut keys = std::collections::BTreeSet::new();
    for x in r.masks {
        assert!(keys.insert((x.facing, x.half, x.corner)));
        assert_eq!(mask(x.facing, x.half, x.corner), x.mask);
    }
}
