//! Turn the resolved item alpha mask into a thin closed model. The texture
//! is shared with the inventory. Empty texels never write to the depth buffer.
use image::RgbaImage;
use macroquad::prelude::*;

#[derive(Clone, Copy)]
struct Strip {
    // Pixel boundaries, measured from the upper left corner of the art.
    from: [u16; 2],
    to: [u16; 2],
    face: Face,
}

#[derive(Clone, Copy, PartialEq)]
enum Face {
    Cap,
    West,
    East,
    North,
    South,
}

pub(crate) struct Relief {
    strips: Vec<Strip>,
    units: Vec2,
}

impl Relief {
    pub(crate) fn new(image: &RgbaImage) -> Self {
        let (w, h) = image.dimensions();
        let mut strips = Vec::new();
        let visible = |x: i32, y: i32| {
            image
                .get_pixel_checked(x as u32, y as u32)
                .is_some_and(|p| p[3] >= 128)
        };
        // Merge adjacent texels along a run. A side is present only at a
        // transition, including cutouts such as the opening of a helmet.
        for face in [Face::Cap, Face::West, Face::East, Face::North, Face::South] {
            let vertical = matches!(face, Face::West | Face::East);
            let (rows, len) = if vertical { (w, h) } else { (h, w) };
            for row in 0..rows {
                let xy = |i| if vertical { [row, i] } else { [i, row] };
                let mut start = None;
                for i in 0..=len {
                    let [x, y] = xy(i).map(|a| a as i32);
                    let on = i < len
                        && visible(x, y)
                        && match face {
                            Face::Cap => true,
                            Face::West => !visible(x - 1, y),
                            Face::East => !visible(x + 1, y),
                            Face::North => !visible(x, y - 1),
                            Face::South => !visible(x, y + 1),
                        };
                    if on {
                        start.get_or_insert(i);
                    } else if let Some(first) = start.take() {
                        strips.push(Strip {
                            from: xy(first).map(|a| a as u16),
                            to: xy(i - 1).map(|a| (a + 1) as u16),
                            face,
                        });
                    }
                }
            }
        }
        Self {
            strips,
            units: vec2(1. / w as f32, 1. / h as f32),
        }
    }

    pub(super) fn geometry(&self, pose: Mat4, depth: f32, mut emit: impl FnMut([Vertex; 4])) {
        let half = depth * 0.5;
        let mut surface = |flip: bool, mut quad: [Vertex; 4]| {
            if flip {
                quad.swap(1, 3);
            }
            emit(quad);
        };
        let point = |u, v, z| pose.transform_point3(vec3(u - 0.5, 0.5 - v, z));
        let light = |n: Vec3| super::render::illumination(pose.transform_vector3(n));
        let shades = [
            Vec3::Z,
            Vec3::NEG_Z,
            Vec3::NEG_X,
            Vec3::X,
            Vec3::Y,
            Vec3::NEG_Y,
        ]
        .map(light);
        for s in &self.strips {
            let uv = |p: [u16; 2]| vec2(p[0] as f32, p[1] as f32) * self.units;
            let a = uv(s.from);
            let b = uv(s.to);
            let mid = (a + b) * 0.5;
            let vertex = |p, u, v, shade| Vertex::new2(p, vec2(u, v), shade);
            match s.face {
                Face::Cap => {
                    for (z, shade) in [(half, shades[0]), (-half, shades[1])] {
                        surface(
                            z < 0.,
                            [
                                vertex(point(a.x, a.y, z), a.x, a.y, shade),
                                vertex(point(a.x, b.y, z), a.x, b.y, shade),
                                vertex(point(b.x, b.y, z), b.x, b.y, shade),
                                vertex(point(b.x, a.y, z), b.x, a.y, shade),
                            ],
                        );
                    }
                }
                Face::West | Face::East => {
                    let (u, c) = if s.face == Face::West {
                        (a.x, shades[2])
                    } else {
                        (b.x, shades[3])
                    };
                    surface(
                        s.face == Face::West,
                        [
                            vertex(point(u, a.y, half), mid.x, a.y, c),
                            vertex(point(u, b.y, half), mid.x, b.y, c),
                            vertex(point(u, b.y, -half), mid.x, b.y, c),
                            vertex(point(u, a.y, -half), mid.x, a.y, c),
                        ],
                    );
                }
                Face::North | Face::South => {
                    let (v, c) = if s.face == Face::North {
                        (a.y, shades[4])
                    } else {
                        (b.y, shades[5])
                    };
                    surface(
                        s.face == Face::North,
                        [
                            vertex(point(a.x, v, half), a.x, mid.y, c),
                            vertex(point(a.x, v, -half), a.x, mid.y, c),
                            vertex(point(b.x, v, -half), b.x, mid.y, c),
                            vertex(point(b.x, v, half), b.x, mid.y, c),
                        ],
                    );
                }
            }
        }
    }
}

// Keep each batch below Macroquad's default geometry limits even for a
// fragmented custom 128 px icon. A single workspace serves the whole scene.
pub(crate) struct Batch(Mesh);

impl Batch {
    pub(crate) fn new() -> Self {
        Self(Mesh {
            vertices: Vec::with_capacity(800),
            indices: Vec::with_capacity(1200),
            texture: None,
        })
    }

    pub(crate) fn draw(&mut self, texture: &Texture2D, model: &Relief, pose: Mat4, depth: f32) {
        let mesh = &mut self.0;
        mesh.texture = Some(texture.clone());
        let flush = |m: &mut Mesh| {
            if !m.indices.is_empty() {
                draw_mesh(m);
                m.vertices.clear();
                m.indices.clear();
            }
        };
        model.geometry(pose, depth, |quad| {
            if mesh.vertices.len() >= 800 {
                flush(mesh);
            }
            let i = mesh.vertices.len() as u16;
            mesh.vertices.extend(quad);
            mesh.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        });
        flush(mesh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atelier264::resources;

    #[test]
    fn geometry_covers_both_faces_and_only_the_exposed_edges() {
        let mut count = 0;
        for path in resources::paths().filter(|p| p.starts_with("item/")) {
            let image = resources::pixels(path).unwrap();
            let model = Relief::new(&image);
            let n = image.width() as usize;
            let mut cap = vec![false; n * n];
            let mut edge = 0;
            let mut opaque = 0;
            for s in &model.strips {
                let [x0, y0] = s.from.map(usize::from);
                let [x1, y1] = s.to.map(usize::from);
                if s.face == Face::Cap {
                    assert_eq!(y1, y0 + 1);
                    for x in x0..x1 {
                        assert!(!std::mem::replace(&mut cap[y0 * n + x], true));
                    }
                }
            }
            for (x, y, p) in image.enumerate_pixels() {
                assert_eq!(cap[y as usize * n + x as usize], p[3] == 255, "{path}");
                if p[3] == 0 {
                    continue;
                }
                opaque += 1;
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let q = image.get_pixel_checked((x as i32 + dx) as u32, (y as i32 + dy) as u32);
                    edge += usize::from(q.is_none_or(|p| p[3] == 0));
                }
            }
            let mut surfaces = [0usize; 3];
            let mut volume = 0.;
            model.geometry(Mat4::IDENTITY, 0.125, |q| {
                let a = q[1].position - q[0].position;
                let b = q[3].position - q[0].position;
                let area = a.cross(b).length();
                volume += a.cross(b).dot(q[0].position) / 3.;
                assert!(area > 0.);
                let side = a.z != 0. || b.z != 0.;
                if side {
                    surfaces[2] += (area * n as f32 / 0.125).round() as usize;
                } else {
                    surfaces[usize::from(q[0].position.z < 0.)] +=
                        (area * (n * n) as f32).round() as usize;
                }
                assert!(q.iter().all(|v| v.position.is_finite()
                    && v.uv.min_element() >= 0.
                    && v.uv.max_element() <= 1.));
            });
            assert_eq!(surfaces, [opaque, opaque, edge], "{path}");
            let expected = opaque as f32 * 0.125 / (n * n) as f32;
            assert!((volume - expected).abs() < 1e-5, "{path}");
            count += 1;
        }
        // Cover every original held-item relief, plus both newly visible food assets.
        for p in ["item/mushroom_stew.png","item/bowl.png"] {
            assert!(resources::paths().any(|path| path == p), "absent real inventory icon: {p}");
        }
        assert_eq!(count, 69 + 2);
    }

    #[test]
    fn interior_holes_and_custom_icon_sizes_keep_their_walls() {
        for n in [16, 32, 64, 128] {
            let icon = RgbaImage::from_fn(n, n, |x, y| {
                image::Rgba([73, 102, 162, if x == n / 2 && y == n / 2 { 0 } else { 255 }])
            });
            let shape = Relief::new(&icon);
            assert_eq!(
                shape.strips.iter().filter(|s| s.face != Face::Cap).count(),
                8
            );
            assert!(Relief::new(&RgbaImage::new(n, n)).strips.is_empty());
        }
    }
}
