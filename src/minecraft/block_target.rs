//! Finite-segment outline picking, ported from the Java 26.4.1 BlockGetter /
//! VoxelShape / AABB path. This module has no renderer or network dependencies.

const EPS: f64 = 1.0e-7;
pub const CUBE: [[f32; 6]; 1] = [[0., 0., 0., 1., 1., 1.]];
const NORMALS: [[i32; 3]; 6] = [[0,-1,0],[0,1,0],[0,0,-1],[0,0,1],[-1,0,0],[1,0,0]];

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub block: [i32; 3],
    pub face: u8,
    pub point: [f64; 3],
}

fn floor(p: [f64; 3]) -> [i32; 3] { p.map(|x| x.floor() as i32) }

fn shape_clip(
    block: [i32; 3], boxes: &[[f32; 6]], start: [f64; 3], d: [f64; 3],
) -> Option<Hit> {
    let point_at = |t: f64| std::array::from_fn(|i| start[i] + t*d[i]);
    let inside = point_at(0.001);
    let coord = |b: &[f32; 6], i: usize| f64::from(block[i % 3]) + f64::from(b[i]);
    if boxes.iter().any(|b| (0..3).all(|i| inside[i] >= coord(b, i) && inside[i] < coord(b, i+3))) {
        let d = d.map(|x| x as f32);
        let mut nearest = 0;
        let mut score = f32::NEG_INFINITY;
        for (face, n) in NORMALS.iter().enumerate() {
            let dot = d[0]*n[0] as f32 + d[1]*n[1] as f32 + d[2]*n[2] as f32;
            if dot > score { score = dot; nearest = face; }
        }
        return Some(Hit { block, face: (nearest ^ 1) as u8, point: inside });
    }
    let mut time = 1.;
    let mut face = None;
    for b in boxes {
        for (i, start) in start.iter().copied().enumerate() {
            let positive = d[i] > EPS;
            if !positive && d[i] >= -EPS { continue; }
            let t = (coord(b, i + if positive {0} else {3}) - start) / d[i];
            if !(0. < t && t < time) { continue; }
            let p = point_at(t);
            if !(0..3).filter(|&j| j != i).all(|j| coord(b,j)-EPS < p[j] && p[j] < coord(b,j+3)+EPS) {
                continue;
            }
            time = t;
            face = Some([4,0,2][i] + u8::from(!positive));
        }
    }
    face.map(|face| Hit { block, face, point: point_at(time) })
}

pub fn clip(
    start: [f64; 3], end: [f64; 3], boxes: impl Fn([i32; 3]) -> &'static [[f32; 6]],
) -> Option<Hit> {
    let d: [f64; 3] = std::array::from_fn(|i| end[i] - start[i]);
    if d.iter().any(|v| !v.is_finite()) || d.iter().map(|x| x*x).sum::<f64>() < EPS {
        return None;
    }
    // Vanilla expands only the traversal bounds; shape clip uses the original endpoints.
    let first = std::array::from_fn(|i| start[i] - EPS * d[i]);
    let last = std::array::from_fn(|i| end[i] + EPS * d[i]);
    let mut block = floor(first);
    let end_block = floor(last);
    let step = d.map(|v| if v > 0. {1} else if v < 0. {-1} else {0});
    let stride: [f64; 3] = std::array::from_fn(|i| {
        if step[i] == 0 { f64::INFINITY } else { 1. / (last[i]-first[i]).abs() }
    });
    let mut next: [f64; 3] = std::array::from_fn(|i| {
        if step[i] == 0 { return f64::INFINITY; }
        let fraction = first[i] - first[i].floor();
        stride[i] * if step[i] == 1 {1. - fraction} else {fraction}
    });
    // Current client uses a short, fixed segment; this also bounds invalid callers.
    for _ in 0..1024 {
        if let Some(hit) = shape_clip(block, boxes(block), start, d) { return Some(hit); }
        if block == end_block { break; }
        let axis = if next[0] < next[1] && next[0] < next[2] {0}
            else if next[1] < next[2] {1} else {2};
        if next[axis] > 1. { break; }
        block[axis] += step[axis];
        next[axis] += stride[axis];
    }
    None
}
