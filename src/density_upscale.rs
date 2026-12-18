//! Vanilla 26.4.1 upscale nodes in the scalar density sampler.
//! Volume-plan/caching optimizations are outside this helper.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpscaleMode {
    NearestNeighbor,
    InterpolateLinear,
    InterpolateCosine,
    InterpolateCubic,
    BSplineCubic,
}

impl UpscaleMode {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "nearest_neighbor" => Self::NearestNeighbor,
            "interpolate_linear" => Self::InterpolateLinear,
            "interpolate_cosine" => Self::InterpolateCosine,
            "interpolate_cubic" => Self::InterpolateCubic,
            "b_spline_cubic" => Self::BSplineCubic,
            _ => return None,
        })
    }

    fn exact_at_vertex(self) -> bool {
        self != Self::BSplineCubic
    }

    fn before(self) -> i32 {
        i32::from(matches!(self, Self::InterpolateCubic | Self::BSplineCubic))
    }

    fn coefficients(self, t: f32) -> Coefficients {
        let t2 = t * t;
        let t3 = t2 * t;
        match self {
            Self::NearestNeighbor => Coefficients::One,
            Self::InterpolateLinear => Coefficients::Two([1.0 - t, t]),
            Self::InterpolateCosine => {
                let w = -(cotable_cos(f64::from(core::f32::consts::PI * t)) - 1.0) / 2.0;
                Coefficients::Two([1.0 - w, w])
            }
            Self::InterpolateCubic => Coefficients::Four([
                (-0.5 * t3 + t2) - 0.5 * t,
                (1.5 * t3 - 2.5 * t2) + 1.0,
                (-1.5 * t3 + 2.0 * t2) + 0.5 * t,
                0.5 * t3 - 0.5 * t2,
            ]),
            Self::BSplineCubic => {
                let u = 1.0 - t;
                Coefficients::Four([
                    ((u * u) * u) / 6.0,
                    ((3.0 * t3 - 6.0 * t2) + 4.0) / 6.0,
                    (((-3.0 * t3 + 3.0 * t2) + 3.0 * t) + 1.0) / 6.0,
                    t3 / 6.0,
                ])
            }
        }
    }
}

// For an upscale phase the angle is nonnegative. Match Vanilla's quantized
// cosine, including its exact values at the four cardinal indices.
fn cotable_cos(angle: f64) -> f32 {
    const STEPS_PER_RADIAN: f64 = 10_430.378_350_470_453;
    let index = (((angle * STEPS_PER_RADIAN) + 16_384.0 + 0.5) as usize) & 65_535;
    match index {
        0 | 32_768 => 0.0,
        16_384 => 1.0,
        49_152 => -1.0,
        _ => ((index as f64) / STEPS_PER_RADIAN).sin() as f32,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UpscaleAxis {
    cell_size: i32,
    mode: UpscaleMode,
}

impl UpscaleAxis {
    pub fn new(cell_size: i32, mode: UpscaleMode) -> Option<Self> {
        (1..=64).contains(&cell_size).then_some(Self { cell_size, mode })
    }
}

#[derive(Clone, Copy)]
enum Coefficients {
    One,
    Two([f32; 2]),
    Four([f32; 4]),
}

impl Coefficients {
    fn taps(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two(_) => 2,
            Self::Four(_) => 4,
        }
    }

    fn blend(self, [a, b, c, d]: [f32; 4]) -> f32 {
        match self {
            Self::One => a,
            Self::Two([w0, w1]) => w0 * a + w1 * b,
            Self::Four([w0, w1, w2, w3]) => ((w0 * a + w1 * b) + w2 * c) + w3 * d,
        }
    }
}

/// Scalar Minecraft upscale in X-Z-Y order; samples a cell's coarse lattice.
/// With all axes at an exact vertex, the original uses the unmodified input
/// directly. B-spline cubic is not exact on vertices.
pub fn sample_upscale(
    axes: [UpscaleAxis; 3],
    p: [i32; 3],
    mut sample: impl FnMut([i32; 3]) -> f32,
) -> f32 {
    let remainder = std::array::from_fn::<_, 3, _>(|i| p[i].rem_euclid(axes[i].cell_size));
    if (0..3).all(|i| remainder[i] == 0 && axes[i].mode.exact_at_vertex()) {
        return sample(p);
    }
    let coef = std::array::from_fn::<_, 3, _>(|i| {
        axes[i].mode.coefficients((remainder[i] as f32) / (axes[i].cell_size as f32))
    });
    let corner = std::array::from_fn::<_, 3, _>(|i| {
        p[i].wrapping_sub(remainder[i]).wrapping_sub(axes[i].mode.before() * axes[i].cell_size)
    });
    let at = |i: usize, tap: usize| corner[i].wrapping_add((tap as i32) * axes[i].cell_size);
    let mut lattice = [[[0.0; 4]; 4]; 4];
    for x in 0..coef[0].taps() {
        for z in 0..coef[2].taps() {
            for y in 0..coef[1].taps() {
                lattice[y][z][x] = sample([at(0, x), at(1, y), at(2, z)]);
            }
        }
    }
    coef[1].blend(lattice.map(|z_row| coef[2].blend(z_row.map(|x_row| coef[0].blend(x_row)))))
}

#[test]
#[ignore = "uses the pinned Java 26.4.1 density upscale oracle"]
fn vanilla_scalar_upscale_five_modes() {
    fn original_input(affine: bool, [x, y, z]: [i32; 3]) -> f32 {
        if affine {
            return (((x as f32) * 0.125 - (y as f32) * 0.75) + (z as f32) * 0.03125) + 1.25;
        }
        let h = (x as u32).wrapping_mul(0x9e3779b9).rotate_left(7)
            ^ (y as u32).wrapping_mul(0x7f4a7c15).rotate_left(13)
            ^ (z as u32).wrapping_mul(0x85ebca6b);
        (((h & 0x7fffff) as i32 - 0x400000) as f32) / 123457.0
    }

    let path = std::env::var_os("MC_DENSITY_UPSCALE_FIXTURE").expect("Java upscale fixture path");
    let rows = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for row in rows.lines() {
        let f = row.split_ascii_whitespace().collect::<Vec<_>>();
        assert_eq!(f.len(), 12, "{row}");
        assert_eq!(f[0], "MC_UPSCALE");
        let axes = std::array::from_fn(|i| UpscaleAxis::new(f[i + 5].parse().unwrap(), UpscaleMode::from_name(f[i + 2]).unwrap()).unwrap());
        let p = std::array::from_fn(|i| f[i + 8].parse().unwrap());
        let expected = u32::from_str_radix(f[11], 16).unwrap();
        assert_eq!(sample_upscale(axes, p, |v| original_input(f[1] == "1", v)).to_bits(), expected, "{row}");
        count += 1;
    }
    assert_eq!(count, 5370);
}

#[test]
fn exact_vertices_and_negative_nearest_use_single_lattice_sample() {
    for mode in [UpscaleMode::NearestNeighbor, UpscaleMode::InterpolateLinear, UpscaleMode::InterpolateCubic, UpscaleMode::InterpolateCosine] {
        let axes = [UpscaleAxis::new(4, mode).unwrap(); 3];
        let mut calls = 0;
        assert_eq!(sample_upscale(axes, [-4, 8, 0], |p| {
            assert_eq!(p, [-4, 8, 0]);
            calls += 1;
            -0.0
        }).to_bits(), (-0.0_f32).to_bits());
        assert_eq!(calls, 1);
    }
    let nearest = [UpscaleAxis::new(4, UpscaleMode::NearestNeighbor).unwrap(); 3];
    assert_eq!(sample_upscale(nearest, [-1, -3, 3], |p| { assert_eq!(p, [-4, -4, 0]); 8.0 }), 8.0);
    assert!(UpscaleAxis::new(0, UpscaleMode::InterpolateLinear).is_none());
    assert!(UpscaleAxis::new(65, UpscaleMode::InterpolateLinear).is_none());
}
