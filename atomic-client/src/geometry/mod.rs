//! Static shape primitives. Consumers choose the selection/collision channel;
//! a nonempty model or occupied cell is not in itself a physical barrier.
use serde::{Deserialize, Serialize};
pub mod micro;
pub(crate) mod resolve;
pub mod stairs;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlabKind {
    Bottom,
    Top,
    Double,
}

impl SlabKind {
    pub const fn shape(self) -> Aabb {
        let (lo, hi) = match self {
            Self::Bottom => (0., 0.5),
            Self::Top => (0.5, 1.),
            Self::Double => (0., 1.),
        };
        Aabb {
            min: [0., lo, 0.],
            max: [1., hi, 1.],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    min: [f64; 3],
    max: [f64; 3],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Face {
    pub axis: usize,
    pub positive: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeHit {
    /// World-space units, independent of input direction length.
    pub distance: f64,
    pub point: [f64; 3],
    /// No entry face when the origin is strictly inside.
    pub face: Option<Face>,
}

impl Aabb {
    pub const FULL: Self = Self {
        min: [0.; 3],
        max: [1.; 3],
    };

    pub fn new(min: [f64; 3], max: [f64; 3]) -> Option<Self> {
        (0..3)
            .all(|i| min[i].is_finite() && max[i].is_finite() && min[i] < max[i])
            .then_some(Self { min, max })
    }

    pub const fn endpoints(self) -> [[f64; 3]; 2] {
        [self.min, self.max]
    }

    pub fn at(self, cell: [i32; 3]) -> Self {
        Self {
            min: std::array::from_fn(|i| self.min[i] + f64::from(cell[i])),
            max: std::array::from_fn(|i| self.max[i] + f64::from(cell[i])),
        }
    }

    fn overlaps_on(self, other: Self, axis: usize) -> bool {
        self.min[axis] < other.max[axis] && other.min[axis] < self.max[axis]
    }

    pub fn overlaps(self, other: Self) -> bool {
        (0..3).all(|i| self.overlaps_on(other, i))
    }

    /// Intersect a physical segment with the solid interior. Tangent-only
    /// touches do not select a block. An inward hit exactly at reach is valid.
    /// Two exactly coincident entry axes use X, then Y, then Z.
    pub fn clip(self, origin: [f64; 3], direction: [f64; 3], reach: f64) -> Option<ShapeHit> {
        if !reach.is_finite()
            || reach < 0.
            || !origin.into_iter().chain(direction).all(f64::is_finite)
        {
            return None;
        }
        let max = direction.iter().map(|d| d.abs()).fold(0., f64::max);
        if max == 0. {
            return None;
        }
        let scaled = direction.map(|d| d / max);
        let len = scaled.iter().map(|d| d * d).sum::<f64>().sqrt();
        let unit = scaled.map(|d| d / len);
        let mut enter = f64::NEG_INFINITY;
        let mut exit = f64::INFINITY;
        let mut face = None;
        for i in 0..3 {
            let from = origin[i];
            let d = unit[i];
            if d == 0. {
                if from <= self.min[i] || from >= self.max[i] {
                    return None;
                }
                continue;
            }
            let low = (self.min[i] - from) / d;
            let high = (self.max[i] - from) / d;
            let (near, far) = if d > 0. { (low, high) } else { (high, low) };
            if near > enter {
                enter = near;
                face = Some(Face {
                    axis: i,
                    positive: d < 0.,
                });
            }
            exit = exit.min(far);
            if enter >= exit {
                return None;
            }
        }
        if exit <= 0. || enter > reach {
            return None;
        }
        let distance = enter.max(0.);
        let face = if enter < 0. { None } else { face };
        let mut point = std::array::from_fn(|i| {
            (origin[i] + unit[i] * distance).clamp(self.min[i], self.max[i])
        });
        if let Some(f) = face {
            point[f.axis] = if f.positive {
                self.max[f.axis]
            } else {
                self.min[f.axis]
            };
        }
        Some(ShapeHit {
            distance,
            point,
            face,
        })
    }

    /// Limit a single movement component against this obstacle, from a
    /// non-overlapping start. Contact is allowed, penetration is not.
    /// Return None for invalid input or already intersecting shapes.
    pub fn limit_motion(self, body: Self, axis: usize, delta: f64) -> Option<f64> {
        if axis >= 3 || !delta.is_finite() {
            return None;
        }
        if (0..3).any(|i| i != axis && !self.overlaps_on(body, i)) {
            return Some(delta);
        }
        if self.overlaps_on(body, axis) {
            return None;
        }
        if delta > 0. && body.max[axis] <= self.min[axis] {
            Some(delta.min(self.min[axis] - body.max[axis]))
        } else if delta < 0. && body.min[axis] >= self.max[axis] {
            Some(delta.max(self.max[axis] - body.min[axis]))
        } else {
            Some(delta)
        }
    }
}

#[cfg(test)]
mod tests;

pub mod thin;
