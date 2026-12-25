//! Per-axis sweep and step-up adapted from Rustcraft (MIT).
//! Copyright (c) 2026 Rustcraft contributors. See third_party/rc-world/LICENSE-MIT.
//! Source and changes are listed in third_party/manifest.toml.
use super::Aabb;
use crate::World;

const EPS: f64 = 1.0e-7;

impl Aabb {
    fn offset(&self, x: f64, y: f64, z: f64) -> Aabb {
        Aabb {
            min: [self.min[0] + x, self.min[1] + y, self.min[2] + z],
            max: [self.max[0] + x, self.max[1] + y, self.max[2] + z],
        }
    }

    /// Extent towards a movement (the side matching the sign of each component).
    fn expand_towards(&self, d: [f64; 3]) -> Aabb {
        let mut b = *self;
        for ((lo, hi), v) in b.min.iter_mut().zip(b.max.iter_mut()).zip(d) {
            if v < 0.0 {
                *lo += v;
            } else {
                *hi += v;
            }
        }
        b
    }
}

// Ask the same shape provider used by placement and interaction. Gates can
// protrude into the next layer. Slabs and stairs keep their component boxes.
fn collect(world: &World, zone: Aabb, boxes: &mut Vec<Aabb>) {
    boxes.clear();
    let mut lo = zone.min.map(|v| v.floor() as i32);
    let hi = zone.max.map(|v| v.floor() as i32);
    lo[1] -= i32::from(world.has_gates());
    for y in lo[1]..=hi[1] {
        for z in lo[2]..=hi[2] {
            for x in lo[0]..=hi[0] {
                for b in world.collision_boxes([x, y, z]).into_iter().flatten() {
                    if b.overlaps(zone) {
                        boxes.push(b);
                    }
                }
            }
        }
    }
}

/// `clip_axis` over boxes given in several slices, walked in order as if they were one: the
/// order matters (the walk stops as soon as the distance falls under `EPS`).
fn clip_axis_parts(parts: &[&[Aabb]], b: &Aabb, axis: usize, mut d: f64) -> f64 {
    let (o1, o2) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    for part in parts {
        for s in *part {
            if d.abs() < EPS {
                return 0.0;
            }
            let overlap = |a: usize| s.max[a] - EPS > b.min[a] && s.min[a] + EPS < b.max[a];
            if !overlap(o1) || !overlap(o2) {
                continue;
            }
            if d > 0.0 && s.min[axis] >= b.max[axis] - EPS {
                d = d.min(s.min[axis] - b.max[axis]);
            } else if d < 0.0 && s.max[axis] <= b.min[axis] + EPS {
                d = d.max(s.max[axis] - b.min[axis]);
            }
        }
    }
    if d.abs() < EPS { 0.0 } else { d }
}

/// Sweep Y, then X and Z (the larger first); returns the allowed movement.
fn sweep(boxes: &[Aabb], start: &Aabb, d: [f64; 3]) -> [f64; 3] {
    sweep_parts(&[boxes], start, d)
}

/// `sweep` over boxes given in several slices, in order (see `clip_axis_parts`).
fn sweep_parts(parts: &[&[Aabb]], start: &Aabb, d: [f64; 3]) -> [f64; 3] {
    let mut m = [0.0f64; 3];
    let mut b = *start;
    let order = if d[0].abs() >= d[2].abs() {
        [1, 0, 2]
    } else {
        [1, 2, 0]
    };
    for axis in order {
        if d[axis] != 0.0 {
            let v = clip_axis_parts(parts, &b, axis, d[axis]);
            m[axis] = v;
            let mut o = [0.0; 3];
            o[axis] = v;
            b = b.offset(o[0], o[1], o[2]);
        }
    }
    m
}

/// Box the step-up starts from and zone it searches, or `None` when no step-up is tried: no step
/// height, neither blocked downwards nor on the ground, or nothing blocked horizontally.
fn step_up_zone(
    start: &Aabb,
    d: [f64; 3],
    allowed: [f64; 3],
    on_ground: bool,
    step: f64,
) -> Option<(Aabb, Aabb)> {
    let blocked_down = d[1] != allowed[1] && d[1] < 0.0;
    let horizontal = d[0] != allowed[0] || d[2] != allowed[2];
    if step <= 0.0 || !(blocked_down || on_ground) || !horizontal {
        return None;
    }
    let step_base = if blocked_down {
        start.offset(0.0, allowed[1], 0.0)
    } else {
        *start
    };
    let mut zone = step_base.expand_towards([d[0], step, d[2]]);
    if !blocked_down {
        zone = zone.expand_towards([0.0, f64::from(-1.0e-5f32), 0.0]);
    }
    Some((step_base, zone))
}

/// Candidate step heights: Y edges of the boxes relative to the bottom of `step_base`, in f32,
/// sorted increasing without duplicates.
fn push_step_heights<'a>(
    boxes: impl Iterator<Item = &'a Aabb>,
    step_base: &Aabb,
    allowed: [f64; 3],
    step: f64,
    heights: &mut Vec<f32>,
) {
    let allowed_y = allowed[1] as f32;
    for s in boxes {
        for y in [s.min[1], s.max[1]] {
            let c = (y - step_base.min[1]) as f32;
            // Match the existing f32 candidate representation at the boundary.
            // Promoting a rounded 0.60f32 to f64 rejected exactly 0.60.
            if c >= 0.0 && c != allowed_y && c <= step as f32 {
                heights.push(c);
            }
        }
    }
    heights.sort_by(f32::total_cmp);
    heights.dedup();
}

pub(crate) fn resolve(
    world: &World,
    start: &Aabb,
    d: [f64; 3],
    on_ground: bool,
    step: f64,
) -> [f64; 3] {
    resolve_collected(start, d, on_ground, step, |zone, boxes| collect(world, zone, boxes))
}

fn resolve_collected(
    start: &Aabb, d: [f64;3], on_ground: bool, step: f64,
    mut collect_zone: impl FnMut(Aabb, &mut Vec<Aabb>),
) -> [f64;3] {
    let mut boxes = Vec::new();
    collect_zone(start.expand_towards(d), &mut boxes);
    let allowed = sweep(&boxes, start, d);
    let Some((step_base, zone)) = step_up_zone(start, d, allowed, on_ground, step) else {
        return allowed;
    };
    collect_zone(zone, &mut boxes);
    let mut heights: Vec<f32> = Vec::new();
    push_step_heights(boxes.iter(), &step_base, allowed, step, &mut heights);
    let horizontal_len_sq = |v: [f64; 3]| v[0] * v[0] + v[2] * v[2];
    for c in heights {
        let stepped = sweep(&boxes, &step_base, [d[0], f64::from(c), d[2]]);
        if horizontal_len_sq(stepped) > horizontal_len_sq(allowed) {
            let dy = start.min[1] - step_base.min[1];
            return [stepped[0], stepped[1] - dy, stepped[2]];
        }
    }
    allowed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Material, geometry::SlabKind};

    fn body(x: f64, y: f64, z: f64) -> Aabb {
        Aabb::new([x - 0.3, y, z - 0.3], [x + 0.3, y + 1.8, z + 0.3]).unwrap()
    }

    #[test]
    fn fast_diagonal_sweep_does_not_tunnel_or_freeze_the_free_axis() {
        let mut world = World::starter();
        for z in -8..=8 {
            world.place([-3, 1, z], Material::Stone);
        }
        let d = resolve(&world, &body(0.5, 1.0, 0.5), [-7., -0.1, 2.], true, 0.5);
        assert!((d[0] + 2.2).abs() < 1e-8);
        assert_eq!(d[1], 0.);
        assert_eq!(d[2], 2.);
    }

    #[test]
    fn half_steps_need_support_and_room_for_the_head() {
        let mut world = World::starter();
        assert!(world.put_slab([1, 1, 0], SlabKind::Bottom));
        let p = body(0.5, 1., 0.5);
        assert_eq!(
            resolve(&world, &p, [1., -0.02, 0.], true, 0.5),
            [1., 0.5, 0.]
        );
        assert!(resolve(&world, &p, [1., 0., 0.], false, 0.5)[0] < 0.3);
        assert!(world.place([0, 3, 0], Material::Stone));
        let d = resolve(&world, &p, [1., -0.02, 0.], true, 0.5);
        assert!(d[0] < 0.3 && d[1] == 0.);
    }
    #[test]
    fn ordinary_step_limit_in_same_sweep_handles_exact_and_neighboring_heights() {
        // Test-only collision shapes: do not introduce decorative blocks into a world.
        for (height,allowed) in [(0.59,true),(0.60,true),(0.61,false)] {
            let floor=Aabb::new([-2.,0.,-2.],[3.,1.,3.]).unwrap();
            let ledge=Aabb::new([1.,1.,0.],[2.,1.+height,1.]).unwrap();
            let body=body(0.5,1.,0.5);
            let run=|step,extra:Option<Aabb>|resolve_collected(&body,[1.,-0.02,0.],true,step,|zone,boxes|{
                boxes.clear();boxes.extend([Some(floor),Some(ledge),extra].into_iter().flatten().filter(|b|b.overlaps(zone)));
            });
            // Same old limit and shape: a 0.5-cap never clears 0.59+.
            assert!(run(0.5,None)[0]<0.3);
            let exact=run(crate::player_profile264::STEP_HEIGHT,None);
            if allowed {
                assert_eq!(exact[0],1.,"height {height}");
                assert!((exact[1]-height).abs()<1e-7,"height {height}, {exact:?}");
            } else {
                assert!(exact[0]<0.3 && exact[1]==0.,"height {height}, {exact:?}");
            }
            // Lack of headroom still prevents any attempted rise.
            let ceiling=Aabb::new([0.,2.8,0.],[2.,3.8,1.]).unwrap();
            assert!(run(crate::player_profile264::STEP_HEIGHT,Some(ceiling))[0]<0.3);
        }
    }

}
