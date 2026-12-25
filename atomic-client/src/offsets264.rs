//! Coordinate-sensitive shapes, adapted from the separately licensed go-mclib/data
//! 3705082 block geometry. Retain the intermediate float32 rounding and integer
//! overflow of the game; swapping these for mathematically exact f64 changes hits.
use crate::{
    geometry::Aabb,
    shapes264::{self, Channel, Evidence},
};
use serde::Deserialize;
use std::{borrow::Cow, collections::BTreeMap, sync::OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionEvidence {
    ReferencePositioned,
    Static(Evidence),
}
pub struct Positioned<'a> {
    /// Block-local coordinates after applying the positional offset; do not add y twice.
    pub boxes: Cow<'a, [Aabb]>,
    pub evidence: PositionEvidence,
}
#[derive(Deserialize)]
struct Descriptor(u16, u8, f32, f32, u16, Option<u16>);
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    version: String,
    boxes: Vec<Vec<[f64; 6]>>,
    rows: Vec<Descriptor>,
}
struct Geometry {
    boxes: Vec<Vec<Aabb>>,
    affected: BTreeMap<u16, Descriptor>,
}
fn data() -> &'static Geometry {
    static TABLE: OnceLock<Geometry> = OnceLock::new();
    TABLE.get_or_init(|| {
        let r: Raw = serde_json::from_slice(include_bytes!("../assets/shape-offsets-26.4.json"))
            .expect("pinned offset facts");
        assert_eq!(r.version, "26.4");
        assert_eq!((r.rows.len(), r.boxes.len()), (110, 14));
        let boxes: Vec<Vec<_>> = r
            .boxes
            .into_iter()
            .map(|boxes| {
                boxes
                    .into_iter()
                    .map(|[a, b, c, x, y, z]| {
                        Aabb::new([a, b, c], [x, y, z]).expect("finite static base")
                    })
                    .collect()
            })
            .collect();
        let mut affected = BTreeMap::new();
        for row in r.rows {
            assert!(
                matches!(row.1, 1 | 2)
                    && row.2.is_finite()
                    && row.2 > 0.
                    && row.3.is_finite()
                    && row.3 > 0.
            );
            assert!(row.4 < boxes.len() as u16 && row.5.is_none_or(|i| (i as usize) < boxes.len()));
            assert!(affected.insert(row.0, row).is_none());
        }
        Geometry { boxes, affected }
    })
}
fn shift(d: &Descriptor, p: [i32; 3]) -> [f64; 3] {
    let seed = i64::from(p[0].wrapping_mul(3_129_871)) ^ i64::from(p[2]) * 116_129_781;
    let seed = seed
        .wrapping_mul(seed)
        .wrapping_mul(42_317_861)
        .wrapping_add(seed.wrapping_mul(11))
        >> 16;
    let n = |s| f64::from(((seed >> s & 15_i64) as f32) / 15.);
    let h = f64::from(d.2);
    let horiz = |s| ((n(s) - 0.5) * 0.5).clamp(-h, h);
    [
        horiz(0),
        if d.1 == 2 {
            (n(4) - 1.) * f64::from(d.3)
        } else {
            0.
        },
        horiz(8),
    ]
}
pub fn sample_at(state: u16, ch: Channel, p: [i32; 3]) -> Option<Positioned<'static>> {
    let raw = shapes264::shapes().sample(state, ch)?;
    if raw.evidence != Evidence::NeedsWorldContext {
        return Some(Positioned {
            boxes: Cow::Borrowed(raw.boxes),
            evidence: PositionEvidence::Static(raw.evidence),
        });
    }
    let g = data();
    let d = g.affected.get(&state)?;
    let id = match ch {
        Channel::Outline => d.4,
        Channel::Collision => d.5?,
        _ => return None,
    };
    let delta = shift(d, p);
    let boxes = g.boxes[id as usize]
        .iter()
        .map(|b| {
            let [lo, hi] = b.endpoints();
            Aabb::new(
                std::array::from_fn(|i| lo[i] + delta[i]),
                std::array::from_fn(|i| hi[i] + delta[i]),
            )
            .expect("finite offset box")
        })
        .collect();
    Some(Positioned {
        boxes: Cow::Owned(boxes),
        evidence: PositionEvidence::ReferencePositioned,
    })
}
