use crate::{
    Cell,
    geometry::{
        Aabb,
        stairs::Facing,
        thin::{Channel, ThinState},
    },
};
use serde::{Deserialize, Serialize};

pub(crate) const MAX_GATES: usize = 256;

/// Own gate state. Power and in-wall connections are not supported in this slice.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Gate {
    pub facing: Facing,
    pub open: bool,
}
impl Gate {
    pub(crate) const fn closed(facing: Facing) -> Self {
        Self {
            facing,
            open: false,
        }
    }

    /// Keep a reproducible Atomic convention at diagonal boundaries and don't
    /// derive a direction from a vertical or invalid look vector.
    pub(crate) fn from_look([x, y, z]: [f32; 3]) -> Option<Self> {
        if ![x, y, z].into_iter().all(f32::is_finite) || (x == 0. && z == 0.) {
            return None;
        }
        let facing = if x.abs() >= z.abs() {
            if x > 0. { Facing::East } else { Facing::West }
        } else if z > 0. {
            Facing::South
        } else {
            Facing::North
        };
        Some(Self::closed(facing))
    }

    pub(crate) const fn shape(self) -> ThinState {
        ThinState::Gate {
            facing: self.facing,
            in_wall: false,
            open: self.open,
        }
    }

    /// Atomic placeholder woodwork: collision and aim use the separate
    /// verified projection, not these decorative bars.
    pub(crate) fn model(self) -> impl Iterator<Item = Aabb> {
        fn plank(x: [u8; 2], y: [u8; 2], z: [u8; 2]) -> ([u8; 3], [u8; 3]) {
            ([x[0], y[0], z[0]], [x[1], y[1], z[1]])
        }
        let closed = [7, 9];
        let away = match self.facing {
            Facing::North | Facing::West => [1, 8],
            Facing::South | Facing::East => [8, 15],
        };
        let mut wood = [
            plank([0, 2], [0, 16], closed),
            plank([14, 16], [0, 16], closed),
            plank([2, 8], [6, 8], closed),
            plank([8, 14], [6, 8], closed),
            plank([2, 8], [11, 13], closed),
            plank([8, 14], [11, 13], closed),
        ];
        if self.open {
            wood[2] = plank([1, 3], [6, 8], away);
            wood[3] = plank([13, 15], [6, 8], away);
            wood[4] = plank([1, 3], [11, 13], away);
            wood[5] = plank([13, 15], [11, 13], away);
        }
        wood.into_iter().map(move |(mut low, mut high)| {
            if matches!(self.facing, Facing::East | Facing::West) {
                low.swap(0, 2);
                high.swap(0, 2);
            }
            Aabb::new(
                low.map(|x| f64::from(x) / 16.),
                high.map(|x| f64::from(x) / 16.),
            )
            .unwrap()
        })
    }

    /// Atomic protection: don't enclose the current actor in the closed shape.
    pub(crate) fn toggled(self, c: Cell, actor: Option<Aabb>) -> Option<Self> {
        let next = Self {
            open: !self.open,
            ..self
        };
        actor
            .is_none_or(|body| {
                next.shape()
                    .boxes(Channel::Collision)
                    .all(|b| !body.overlaps(b.at(c)))
            })
            .then_some(next)
    }
}

#[cfg(test)]
mod tests;
