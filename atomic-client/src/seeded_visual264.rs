//! Seeded-world presentation only. Source pin + licence: tools/seeded-terrain-art/README.md.
use image::RgbaImage;
use macroquad::prelude::*;
const ATLAS: &[u8] = include_bytes!("../assets/seeded-donor/natural-materials.png");
pub fn surfaces() -> Vec<(u32, RgbaImage)> {
    let atlas = image::load_from_memory_with_format(ATLAS, image::ImageFormat::Png)
        .expect("compiled donor atlas")
        .into_rgba8();
    (0..256)
        .filter_map(|tile| {
            let rgba =
                image::imageops::crop_imm(&atlas, (tile % 16) * 16, (tile / 16) * 16, 16, 16)
                    .to_image();
            rgba.pixels().any(|p| p[3] != 0).then_some((tile, rgba))
        })
        .collect()
}
/// Donor mesher::emit_cross: X quads, margins and UV bounds from the original code.
/// Both are two-sided; alpha test discards the transparent texel before the depth write.
pub fn cross(cell: [i32; 3]) -> [[Vec3; 4]; 2] {
    let [x, y, z] = cell.map(|i| i as f32);
    let (x0, x1) = (x + 0.06, x + 0.94);
    let (z0, z1) = (z + 0.06, z + 0.94);
    [
        [
            vec3(x0, y, z0),
            vec3(x1, y, z1),
            vec3(x1, y + 1., z1),
            vec3(x0, y + 1., z0),
        ],
        [
            vec3(x1, y, z0),
            vec3(x0, y, z1),
            vec3(x0, y + 1., z1),
            vec3(x1, y + 1., z0),
        ],
    ]
}
pub const CROSS_UV: [(f32, f32); 4] = [(0.01, 0.99), (0.99, 0.99), (0.99, 0.01), (0.01, 0.01)];
const VERT: &str = r#"#version 100
attribute vec3 position;attribute vec2 texcoord;attribute vec4 color0;attribute vec4 normal;
uniform mat4 Projection;uniform mat4 Model;
varying mediump vec2 uv;varying lowp vec4 tint;varying highp vec3 wp;varying mediump vec4 surface;
void main(){vec4 p=Model*vec4(position,1.0);wp=p.xyz;gl_Position=Projection*p;uv=texcoord;tint=color0/255.0;surface=normal;}"#;
// Mouse/controls are independent of this shader. This is a sky-only water reflection,
// not the donor's optional ray-tracing or Beer-Lambert depth/terrain-reflection pass.
const FRAG: &str = r#"#version 100
precision highp float;
varying mediump vec2 uv;varying lowp vec4 tint;varying highp vec3 wp;varying mediump vec4 surface;
uniform sampler2D Texture;uniform vec3 Eye;uniform float SceneTime;
void main(){
 vec4 tex=texture2D(Texture,uv);if(tex.a<0.5)discard;
 vec3 base=tex.rgb*tint.rgb;
 if(surface.w>0.5){
  vec2 p=wp.xz;float t=SceneTime;
  vec2 d0=vec2(0.80,0.60),d1=vec2(-0.50,0.87),d2=vec2(0.20,-0.98);
  vec2 g=0.55*cos(dot(d0,p)*0.55+t)*d0+0.55*0.935*cos(dot(d1,p)*0.935+t*1.3)*d1+0.28*1.595*cos(dot(d2,p)*1.595+t*1.9)*d2;
  vec3 N=normalize(mix(surface.xyz,normalize(vec3(-g.x*0.06,1.0,-g.y*0.06)),clamp(surface.y,0.0,1.0)));
  vec3 I=normalize(wp-Eye);vec3 R=reflect(I,N);
  vec3 sun=normalize(vec3(0.34,0.82,0.45));
  float glint=pow(max(dot(R,sun),0.0),60.0)*sun.y;
  vec3 sky=mix(vec3(0.78,0.86,0.95),vec3(0.32,0.52,0.86),clamp(R.y*0.5+0.5,0.0,1.0))+vec3(glint);
  float fresnel=min(0.5,0.02+0.98*pow(1.0-clamp(dot(-I,surface.xyz),0.0,1.0),5.0));
  base=mix(base,sky,fresnel);
 }
 gl_FragColor=vec4(base,1.0);
}"#;
pub fn terrain_material() -> macroquad::material::Material {
    load_material(
        ShaderSource::Glsl {
            vertex: VERT,
            fragment: FRAG,
        },
        MaterialParams {
            pipeline_params: PipelineParams {
                depth_write: true,
                depth_test: Comparison::LessOrEqual,
                ..Default::default()
            },
            uniforms: vec![
                UniformDesc::new("Eye", UniformType::Float3),
                UniformDesc::new("SceneTime", UniformType::Float1),
            ],
            ..Default::default()
        },
    )
    .expect("seeded terrain cutout shader")
}
fn sky(ray: Vec3) -> Color {
    let t = (ray.y * 0.5 + 0.5).clamp(0., 1.);
    let c = vec3(0.78, 0.86, 0.95).lerp(vec3(0.32, 0.52, 0.86), t);
    let sun = vec3(0.34, 0.82, 0.45).normalize();
    let glint = ray.dot(sun).max(0.).powi(60) * sun.y;
    Color::new(
        (c.x + glint).min(1.),
        (c.y + glint).min(1.),
        (c.z + glint).min(1.),
        1.,
    )
}
pub fn background(camera: &Camera3D) {
    let f = (camera.target - camera.position).normalize_or_zero();
    let r = f.cross(camera.up).normalize_or_zero();
    let u = r.cross(f);
    let (w, h) = (screen_width(), screen_height());
    let yf = (camera.fovy / 2.).tan();
    let xf = yf * w / h;
    let mut mesh = Mesh {
        vertices: Vec::with_capacity(273),
        indices: Vec::with_capacity(1440),
        texture: None,
    };
    for j in 0..=12 {
        for i in 0..=20 {
            let x = i as f32 / 20.;
            let y = j as f32 / 12.;
            let ray = (f + (2. * x - 1.) * xf * r + (1. - 2. * y) * yf * u).normalize();
            mesh.vertices
                .push(Vertex::new2(vec3(x * w, y * h, 0.), Vec2::ZERO, sky(ray)));
            let a = (j * 21 + i) as u16;
            if i < 20 && j < 12 {
                mesh.indices
                    .extend([a, a + 1, a + 21, a + 1, a + 22, a + 21]);
            }
        }
    }
    draw_mesh(&mesh)
}
pub fn between(
    camera: &Camera3D,
    geometry: &[Mesh],
    material: Option<&macroquad::material::Material>,
) {
    if material.is_some() {
        set_default_camera();
        background(camera);
    }
    set_camera(camera);
    if let Some(m) = material {
        m.set_uniform("Eye", camera.position);
        m.set_uniform("SceneTime", (get_time() % 4096.) as f32);
        gl_use_material(m);
    }
    for m in geometry {
        draw_mesh(m);
    }
    if material.is_some() {
        gl_use_default_material();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use atomic_voxelgen::block as b;
    #[test]
    fn exact_donor_rgba_and_distinct_natural_alpha() {
        use sha2::{Digest, Sha256};
        let atlas = image::load_from_memory(ATLAS).unwrap().into_rgba8();
        assert_eq!(
            format!("{:x}", Sha256::digest(atlas.as_raw())),
            "06ed93b366bb5b919faf9d395855eee4bd3bdded9b33f2f6cb35bae3e5e93cf9"
        );
        let ts = surfaces();
        for id in [
            b::WATER,
            b::LEAVES,
            b::POPPY,
            b::DANDELION,
            b::FERN,
            b::TALL_GRASS,
            b::SAND,
        ] {
            let k = b::face_tile(id, [0, 1, 0]);
            let t = &ts.iter().find(|(n, _)| *n == k).unwrap().1;
            let colors = t
                .pixels()
                .filter(|p| p[3] > 0)
                .map(|p| p.0)
                .collect::<std::collections::BTreeSet<_>>();
            assert!(colors.len() >= 2, "{}", b::display_name(id));
            if b::is_plant(id) {
                assert!(t.pixels().filter(|p| p[3] == 0).count() > 36);
            }
        }
    }
    #[test]
    fn two_cross_planes_do_not_form_a_solid_coloured_box() {
        let q = cross([-3, 2, 4]);
        for plane in q {
            assert!((plane[2].y - plane[0].y - 1.).abs() < 1e-5);
            assert!((plane[1].x - plane[0].x).abs() > 0.8 && (plane[1].z - plane[0].z).abs() > 0.8);
        }
        assert!(sky(Vec3::Y).b > sky(Vec3::Y).r);
        assert!(sky(Vec3::Y).r < sky(Vec3::X).r);
    }
}
