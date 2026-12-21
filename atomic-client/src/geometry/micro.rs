//! Half-block lattice utilities for a union of occupied quarters.
//! Model usage, world transitions and actual Java input ties are separate.
use super::{Face, ShapeHit};

/// Same bits as the static stair geometry: NW, NE, SE, SW, lower then upper.
pub fn filled(mask: u8, part: [u8; 3]) -> bool {
    let [x, y, z] = part;
    if x > 1 || y > 1 || z > 1 {
        return false;
    }
    let ring = if z == 0 { x } else { 3 - x };
    mask & (1 << (4 * y + ring)) != 0
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Facet {
    /// Occupied subcell on the interior side, in local half-cell coordinates.
    pub part: [u8; 3],
    pub face: Face,
}

/// Enumerate exposed half-cell faces, including faces of steps that stop
/// halfway across the parent cell, without ever enumerating a shared face.
pub fn facets(cell: [i32; 3], mut world: impl FnMut([i32; 3]) -> u8) -> Vec<Facet> {
    let mask = world(cell);
    if mask == 0 {
        return Vec::new();
    }
    let mut surface = Vec::with_capacity(24);
    for x in 0..2 {
        for y in 0..2 {
            for z in 0..2 {
                let part = [x, y, z];
                if !filled(mask, part) {
                    continue;
                }
                for axis in 0..3 {
                    for positive in [false, true] {
                        let same = part[axis] != u8::from(positive);
                        let mut neighbor = part;
                        neighbor[axis] ^= 1;
                        let adjacent = if same {
                            mask
                        } else {
                            let mut side = cell;
                            if let Some(b) = side[axis].checked_add(if positive { 1 } else { -1 }) {
                                side[axis] = b;
                                world(side)
                            } else {
                                0
                            }
                        };
                        if !filled(adjacent, neighbor) {
                            surface.push(Facet {
                                part,
                                face: Face { axis, positive },
                            });
                        }
                    }
                }
            }
        }
    }
    surface
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MicroTarget {
    pub cell: [i32; 3],
    pub hit: ShapeHit,
}

fn inside(at: [i32; 3], seams: u8, world: &mut impl FnMut([i32; 3]) -> u8) -> bool {
    // At a plane parallel to the ray, true solid interior only exists if
    // both adjacent half-cells are filled. All combinations are required
    // along the intersection of two parallel planes.
    for quadrant in 0..8 {
        if quadrant & !seams != 0 {
            continue;
        }
        let q = std::array::from_fn::<_, 3, _>(|i| at[i] - i32::from(quadrant & (1 << i) != 0));
        let part = q.map(|v| v.rem_euclid(2) as u8);
        if !filled(world(q.map(|v| v.div_euclid(2))), part) {
            return false;
        }
    }
    true
}

/// Trace the real solid union, in world-space block units. Motion along an
/// internal coplanar seam hits; silhouette tangency alone doesn't. At an
/// exact simultaneous grid crossing advance every tied axis and use the
/// first actual exposed entry face (X/Y/Z order). Inside origins have no face.
pub fn trace(
    origin: [f64; 3],
    direction: [f64; 3],
    reach: f64,
    mut world: impl FnMut([i32; 3]) -> u8,
) -> Option<MicroTarget> {
    if !origin.iter().all(|v| v.is_finite() && v.abs() < 1024.)
        || !direction.iter().all(|v| v.is_finite())
        || !(0. ..=32.).contains(&reach)
    {
        return None;
    }
    let size = direction.iter().map(|d| d.abs()).fold(0., f64::max);
    if size == 0. {
        return None;
    }
    let scaled = direction.map(|d| d / size);
    let len = scaled.iter().map(|v| v * v).sum::<f64>().sqrt();
    let dir = scaled.map(|v| v / len);
    let half = origin.map(|v| 2. * v);
    let mut q = half.map(|v| v.floor() as i32);
    let start_boundary = half.iter().enumerate().fold(0_u8, |mask, (i, n)| {
        mask | ((u8::from(n.fract() == 0.)) << i)
    });
    let mut parallel = 0_u8;
    let mut entering = 0_u8;
    let (mut step, mut next, mut delta) = ([0; 3], [f64::INFINITY; 3], [f64::INFINITY; 3]);
    for i in 0..3 {
        if dir[i] == 0. {
            parallel |= start_boundary & (1 << i);
        } else {
            step[i] = if dir[i] > 0. { 1 } else { -1 };
            if step[i] > 0 {
                entering |= start_boundary & (1 << i);
            }
            let edge = q[i] + i32::from(step[i] > 0);
            next[i] = (f64::from(edge) - half[i]) * 0.5 / dir[i];
            delta[i] = 0.5 / dir[i].abs();
        }
    }
    let origin_inside = inside(q, start_boundary, &mut world);
    let mut enter = 0.;
    for _ in 0..128 {
        let exit = next.iter().copied().fold(f64::INFINITY, f64::min);
        if exit > enter && inside(q, parallel, &mut world) {
            let face = if enter == 0. && origin_inside {
                None
            } else {
                (0..3)
                    .filter(|&i| entering & (1 << i) != 0)
                    .find(|&i| {
                        let mut before = q;
                        before[i] -= step[i];
                        !inside(before, parallel, &mut world)
                    })
                    .map(|i| Face {
                        axis: i,
                        positive: step[i] < 0,
                    })
            };
            let mut point = std::array::from_fn(|i| origin[i] + dir[i] * enter);
            if let Some(f) = face {
                point[f.axis] = f64::from(q[f.axis] + i32::from(f.positive)) * 0.5;
            }
            return Some(MicroTarget {
                cell: q.map(|v| v.div_euclid(2)),
                hit: ShapeHit {
                    distance: enter,
                    point,
                    face,
                },
            });
        }
        if exit > reach || !exit.is_finite() {
            return None;
        }
        entering = 0;
        for i in 0..3 {
            if next[i] == exit {
                q[i] += step[i];
                next[i] += delta[i];
                entering |= 1 << i;
            }
        }
        enter = exit;
    }
    None
}

#[cfg(test)]
mod tests;
