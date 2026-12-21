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

fn inside(at: [i32; 3], seams: u8, occupied: &mut impl FnMut([i32; 3]) -> bool) -> bool {
    // At a plane parallel to the ray, true solid interior only exists if
    // both adjacent cells are filled. All combinations are required
    // along the intersection of two parallel planes.
    for quadrant in 0..8 {
        if quadrant & !seams != 0 {
            continue;
        }
        let q = std::array::from_fn::<_, 3, _>(|i| at[i] - i32::from(quadrant & (1 << i) != 0));
        if !occupied(q) {
            return false;
        }
    }
    true
}

fn entry_face(
    at: [i32; 3],
    step: [i32; 3],
    entering: u8,
    parallel: u8,
    occupied: &mut impl FnMut([i32; 3]) -> bool,
) -> Option<Face> {
    let axes = (0..3).filter(|&i| entering & (1 << i) != 0);
    // Prefer a directly adjacent exposed face, keeping X/Y/Z tie order.
    axes.clone()
        .find(|&axis| {
            let mut before = at;
            before[axis] -= step[axis];
            !inside(before, parallel, occupied)
        })
        .or_else(|| {
            // At some re-entrant edges all the final voxel's adjacent predecessors
            // are solid. Another tied quadrant still borders the true exterior.
            axes.into_iter().find(|&axis| {
                (1..8).any(|back| {
                    if back & !entering != 0 || back & (1 << axis) != 0 {
                        return false;
                    }
                    let after =
                        std::array::from_fn(|i| at[i] - step[i] * i32::from(back & (1 << i) != 0));
                    let mut before = after;
                    before[axis] -= step[axis];
                    inside(after, parallel, occupied) && !inside(before, parallel, occupied)
                })
            })
        })
        .map(|axis| Face {
            axis,
            positive: step[axis] < 0,
        })
}

/// Trace the real solid union, in world-space block units. Motion along an
/// internal coplanar seam hits; silhouette tangency alone doesn't. At an
/// exact simultaneous crossing, advance every tied axis. Prefer directly
/// adjacent exposed faces, then tied quadrant faces, each in X/Y/Z order.
/// Strict interior origins have no face.
pub fn trace(
    origin: [f64; 3],
    direction: [f64; 3],
    reach: f64,
    mut world: impl FnMut([i32; 3]) -> u8,
) -> Option<MicroTarget> {
    let hit = trace_grid::<2, 128>(origin, direction, reach, |q| {
        let local = q.map(|v| v.rem_euclid(2) as u8);
        filled(world(q.map(|v| v.div_euclid(2))), local)
    })?;
    Some(MicroTarget {
        cell: hit.cell.map(|v| v.div_euclid(2)),
        hit: hit.hit,
    })
}

/// Internal grid traversal shared by exact half- and sixteenth-grid solids.
/// The returned cell is the integer **scaled-grid voxel**, not a block.
pub(super) fn trace_grid<const UNIT: i32, const LIMIT: usize>(
    origin: [f64; 3],
    direction: [f64; 3],
    reach: f64,
    mut occupied: impl FnMut([i32; 3]) -> bool,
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
    let unit_grid = f64::from(UNIT);
    let inv_grid = 1. / unit_grid;
    let grid = origin.map(|v| unit_grid * v);
    let mut q = grid.map(|v| v.floor() as i32);
    let start_boundary = grid.iter().enumerate().fold(0_u8, |mask, (i, n)| {
        mask | ((u8::from(n.fract() == 0.)) << i)
    });
    let mut parallel = 0_u8;
    let mut entering = 0_u8;
    let origin_inside = inside(q, start_boundary, &mut occupied);
    let on_plane = |i: usize, q: i32| {
        let edge = q + i32::from(dir[i] > 0.);
        (f64::from(edge) - grid[i]) * inv_grid / dir[i]
    };
    let (mut step, mut next) = ([0; 3], [f64::INFINITY; 3]);
    for i in 0..3 {
        if dir[i] == 0. {
            parallel |= start_boundary & (1 << i);
        } else {
            step[i] = if dir[i] > 0. { 1 } else { -1 };
            let at_plane = start_boundary & (1 << i);
            entering |= at_plane;
            // Start in the voxel after a boundary in the direction of motion.
            // This preserves the positive and negative entry axes together at t=0.
            if at_plane != 0 && step[i] < 0 {
                q[i] -= 1;
            }
            next[i] = on_plane(i, q[i]);
        }
    }
    let mut enter = 0.;
    for _ in 0..LIMIT {
        let exit = next.iter().copied().fold(f64::INFINITY, f64::min);
        if exit > enter && inside(q, parallel, &mut occupied) {
            let face = if enter == 0. && origin_inside {
                None
            } else {
                entry_face(q, step, entering, parallel, &mut occupied)
            };
            let mut point = std::array::from_fn(|i| origin[i] + dir[i] * enter);
            if let Some(f) = face {
                point[f.axis] = f64::from(q[f.axis] + i32::from(f.positive)) * inv_grid;
            }
            return Some(MicroTarget {
                cell: q,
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
                // Compute from the original point, not repeated addition:
                // rounding drift can otherwise turn an exact-reach hit into a miss.
                next[i] = on_plane(i, q[i]);
                entering |= 1 << i;
            }
        }
        enter = exit;
    }
    None
}

#[cfg(test)]
mod tests;
