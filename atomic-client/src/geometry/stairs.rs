//! Half-grid static stairs. This is a local shape, not a neighbor/placement,
//! water, light, movement, or outline rule.
use super::{Aabb, SlabKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Facing {
    North,
    East,
    South,
    West,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Half {
    Bottom,
    Top,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Corner {
    Straight,
    InnerLeft,
    InnerRight,
    OuterLeft,
    OuterRight,
}

/// Horizontal half-cells clockwise: NW, NE, SE, SW.
const RING: [[u8; 2]; 4] = [[0, 0], [1, 0], [1, 1], [0, 1]];

/// Low nibble is the bottom floor and high nibble is the top floor.
pub const fn mask(f: Facing, h: Half, c: Corner) -> u8 {
    let north = match c {
        Corner::Straight => 0b0011_u8,
        Corner::InnerLeft => 0b1011,
        Corner::InnerRight => 0b0111,
        Corner::OuterLeft => 0b0001,
        Corner::OuterRight => 0b0010,
    };
    let rotations = match f {
        Facing::North => 0,
        Facing::East => 1,
        Facing::South => 2,
        Facing::West => 3,
    };
    let quarter_mask = ((north << rotations) | (north >> (4 - rotations))) & 0x0f;
    let slab = 0x0f | (quarter_mask << 4);
    match h {
        Half::Bottom => slab,
        Half::Top => slab.rotate_left(4),
    }
}

/// A disjoint decomposition of the solid (only boundaries may touch).
/// Consumers must treat the boxes as a union, not visible internal faces.
pub fn boxes(f: Facing, h: Half, c: Corner) -> impl Iterator<Item = Aabb> {
    let solid = mask(f, h, c);
    let (base, quadrants, lo, hi) = match h {
        Half::Bottom => (SlabKind::Bottom.shape(), solid >> 4, 0.5, 1.),
        Half::Top => (SlabKind::Top.shape(), solid & 0x0f, 0., 0.5),
    };
    std::iter::once(base).chain(RING.into_iter().enumerate().filter_map(move |(i, [x, z])| {
        if quadrants & (1 << i) == 0 {
            return None;
        }
        let (x, z) = (f64::from(x) * 0.5, f64::from(z) * 0.5);
        Aabb::new([x, lo, z], [x + 0.5, hi, z + 0.5])
    }))
}

#[cfg(test)]
mod tests;
