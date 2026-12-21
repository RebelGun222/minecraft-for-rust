//! Static projections on a sixteenth lattice. No placement, water, neighbor,
//! power, model, or lighting behavior. Collision may project into y+1.
use super::{Aabb, ShapeHit, micro::trace_grid, stairs::Facing};

const FACINGS: [Facing; 4] = [Facing::North, Facing::East, Facing::South, Facing::West];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Channel {
    Selection,
    Collision,
    Occlusion,
    /// The reference's camera/visual shape query, not render mesh geometry.
    Camera,
    Interaction,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WallSide {
    None,
    Low,
    Tall,
}

/// Arm array order is north, east, south, west. Panes and bars share one shape.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThinState {
    Fence([bool; 4]),
    Gate {
        facing: Facing,
        in_wall: bool,
        open: bool,
    },
    Pane([bool; 4]),
    Wall {
        arms: [WallSide; 4],
        up: bool,
    },
}

type Extents = [u8; 6];
type Parts = [Option<Extents>; 5];

fn span(x: [u8; 2], y: [u8; 2], z: [u8; 2]) -> Extents {
    [x[0], y[0], z[0], x[1], y[1], z[1]]
}

fn arm(f: Facing, body: [u8; 2], width: [u8; 2], height: [u8; 2]) -> Extents {
    match f {
        Facing::North => span(width, height, [0, body[0]]),
        Facing::East => span([body[1], 16], height, width),
        Facing::South => span(width, height, [body[1], 16]),
        Facing::West => span([0, body[0]], height, width),
    }
}

fn wings(body: [u8; 2], height: u8, width: [u8; 2], from: u8, tips: [u8; 4]) -> Parts {
    let mut out = [None; 5];
    if height != 0 {
        out[0] = Some(span(body, [0, height], body));
    }
    for (i, (f, to)) in FACINGS.into_iter().zip(tips).enumerate() {
        if to != 0 {
            out[i + 1] = Some(arm(f, body, width, [from, to]));
        }
    }
    out
}

impl ThinState {
    /// Disjoint local boxes; contacting boundaries are not visible mesh faces.
    /// Callers must inspect the chosen channel rather than assuming block solidity.
    pub fn boxes(self, channel: Channel) -> impl Iterator<Item = Aabb> {
        self.quantized(channel).into_iter().flatten().map(|b| {
            let b = b.map(|v| f64::from(v) / 16.);
            Aabb::new([b[0], b[1], b[2]], [b[3], b[4], b[5]]).expect("positive static shape bounds")
        })
    }

    /// Trace the solid union of the local selection volume of one placed object.
    /// Inner seams are not barriers; grazing the outer edge is not a hit.
    /// Other objects touching this one are not considered. Coordinates
    /// are limited to cells in [-1024, 1024) and origins with abs < 1024
    /// in each axis, and reach to [0, 32] world units. Invalid input is a miss.
    pub fn select(
        self,
        cell: [i32; 3],
        origin: [f64; 3],
        direction: [f64; 3],
        reach: f64,
    ) -> Option<ShapeHit> {
        if !cell.iter().all(|v| (-1024..1024).contains(v)) {
            return None;
        }
        let base = cell.map(|v| v * 16);
        let b = self.quantized(Channel::Selection);
        if b[0].is_none() {
            return None;
        }
        // At most (reach 32)*(16 voxels/block)*sqrt(3) crossed planes.
        trace_grid::<16, 1024>(origin, direction, reach, |q| {
            let at = std::array::from_fn::<_, 3, _>(|i| q[i] - base[i]);
            b.iter()
                .flatten()
                .any(|e| (0..3).all(|i| i32::from(e[i]) <= at[i] && at[i] < i32::from(e[i + 3])))
        })
        .map(|hit| hit.hit)
    }

    fn quantized(self, channel: Channel) -> Parts {
        if channel == Channel::Interaction {
            return [None; 5];
        }
        match self {
            Self::Fence(enabled) => {
                let body = [6, 10];
                if channel == Channel::Occlusion {
                    wings(body, 16, [7, 9], 6, enabled.map(|v| if v { 15 } else { 0 }))
                } else {
                    let top = if channel == Channel::Collision {
                        24
                    } else {
                        16
                    };
                    wings(body, top, body, 0, enabled.map(|v| if v { top } else { 0 }))
                }
            }
            Self::Pane(enabled) => {
                let width = [7, 9];
                if matches!(channel, Channel::Selection | Channel::Collision) {
                    wings(width, 16, width, 0, enabled.map(|v| if v { 16 } else { 0 }))
                } else {
                    [None; 5]
                }
            }
            Self::Wall { arms, up } => {
                let tall = matches!(channel, Channel::Collision | Channel::Camera);
                let tips = arms.map(|s| match s {
                    WallSide::None => 0,
                    WallSide::Low if !tall => 14,
                    WallSide::Tall if !tall => 16,
                    _ => 24,
                });
                let (body, height) = if up {
                    ([4, 12], if tall { 24 } else { 16 })
                } else {
                    // With no post, only the tallest active arm's centre may occupy this square.
                    ([5, 11], tips.into_iter().max().unwrap())
                };
                wings(body, height, [5, 11], 0, tips)
            }
            Self::Gate {
                facing,
                in_wall,
                open,
            } => {
                let (lower, top) = if in_wall { (2, 13) } else { (5, 16) };
                let rotate = |x, y, z| match facing {
                    Facing::North | Facing::South => span(x, y, z),
                    Facing::East | Facing::West => span(z, y, x),
                };
                let band = |top| rotate([0, 16], [0, top], [6, 10]);
                let mut out = [None; 5];
                match channel {
                    Channel::Occlusion => {
                        out[0] = Some(rotate([0, 2], [lower, top], [7, 9]));
                        out[1] = Some(rotate([14, 16], [lower, top], [7, 9]));
                    }
                    Channel::Selection => out[0] = Some(band(top)),
                    Channel::Collision | Channel::Camera if !open => out[0] = Some(band(24)),
                    _ => (),
                }
                out
            }
        }
    }
}

#[cfg(test)]
mod tests;
