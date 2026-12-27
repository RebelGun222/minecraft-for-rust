//! Seeded-world presentation only. Source pin + licence: tools/seeded-terrain-art/README.md.
use image::RgbaImage;
use macroquad::prelude::*;
/// Separate Atelier extension: original 64px color maps and ground-anchored
/// cutouts, not modifications to the approved 207 cards or MIT donor atlas.
pub(crate) const NATURE_PATHS: [&str;9] = [
    "block/oak_leaves.png","block/water_still.png","block/poppy.png",
    "block/dandelion.png","block/short_grass.png","block/fern.png",
    "block/red_mushroom.png","block/brown_mushroom.png","block/sugar_cane.png",
];
pub(crate) fn nature_pixels(key:&str)->Option<RgbaImage>{
    static SHEET:std::sync::OnceLock<RgbaImage>=std::sync::OnceLock::new();
    let i=NATURE_PATHS.iter().position(|&path|path==key)? as u32;
    let atlas=SHEET.get_or_init(||image::load_from_memory(include_bytes!("../assets/atelier/nature.png")).expect("compiled Atelier nature sheet").into_rgba8());
    Some(image::imageops::crop_imm(atlas,i%3*64,i/3*64,64,64).to_image())
}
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
 vec4 tex=texture2D(Texture,uv);if(surface.w<0.5 && tex.a<0.5)discard;
 float alpha=1.0;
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
  float fresnel=min(0.5,0.02+0.98*pow(1.0-clamp(abs(dot(-I,surface.xyz)),0.0,1.0),5.0));
  base=mix(base,sky,fresnel);
  // Shallow water transmits the terrain pass beneath; in grazing light
  // increased reflectance also increases coverage. No simulated depth.
  alpha=mix(0.42,0.84,clamp(fresnel*1.7,0.0,1.0))*clamp(tex.a,0.55,1.0);
 }
 gl_FragColor=vec4(base,alpha);
}"#;
pub struct TerrainMaterial {
    opaque: macroquad::material::Material,
    water: macroquad::material::Material,
}
pub fn terrain_material() -> TerrainMaterial {
    TerrainMaterial { opaque: make_material(false), water: make_material(true) }
}
fn make_material(water:bool) -> macroquad::material::Material {
    use macroquad::miniquad::{BlendFactor,BlendState,BlendValue,Equation};
    load_material(
        ShaderSource::Glsl {
            vertex: VERT,
            fragment: FRAG,
        },
        MaterialParams {
            pipeline_params: PipelineParams {
                depth_write: !water,
                color_blend: water.then(|| BlendState::new(Equation::Add,BlendFactor::Value(BlendValue::SourceAlpha),BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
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
pub fn between<'a>(
    camera: &Camera3D,
    geometry: impl IntoIterator<Item=&'a Mesh>,
    material: Option<&TerrainMaterial>,
) {
    if material.is_some() {
        set_default_camera();
        background(camera);
    }
    set_camera(camera);
    if let Some(m) = material {
        apply(&m.opaque,camera);
        for mesh in geometry.into_iter().filter(|mesh|!is_water(mesh)){draw_mesh(mesh);}
        gl_use_default_material();
    } else {
        for mesh in geometry{draw_mesh(mesh);}
    }
}
fn is_water(mesh:&Mesh)->bool{mesh.vertices.first().is_some_and(|v|v.normal.w>0.5)}
fn apply(mat:&macroquad::material::Material,camera:&Camera3D){
    mat.set_uniform("Eye",camera.position);
    mat.set_uniform("SceneTime",(get_time()%4096.) as f32);
    gl_use_material(mat);
}
/// Draw only after opaque world objects / bodies and before the near-depth
/// first person hand and overlays. Nearer dry objects already in the depth
/// buffer occlude the water; submerged objects receive its surface tint.
pub fn water_after_entities<'a>(camera:&Camera3D,geometry:impl IntoIterator<Item=&'a Mesh>,material:Option<&TerrainMaterial>){
    let Some(m)=material else{return};
    set_camera(camera);
    apply(&m.water,camera);
    let mut water:Vec<_>=geometry.into_iter().filter(|mesh|is_water(mesh)).map(|mesh|{
        let center=mesh.vertices.iter().fold(Vec3::ZERO,|sum,v|sum+v.position)/mesh.vertices.len() as f32;
        (center.distance_squared(camera.position),mesh)
    }).collect();
    water.sort_by(|a,b|b.0.total_cmp(&a.0));
    for (_,mesh) in water{draw_mesh(mesh);}
    gl_use_default_material();
}

#[cfg(test)]
mod tests {
    use super::*;
    use atomic_voxelgen::block as b;
    #[test]
    fn nature_extension_covers_real_ids_and_binary_grounded_cutouts() {
        let ids=[b::LEAVES,b::WATER,b::POPPY,b::DANDELION,b::TALL_GRASS,b::FERN,b::RED_MUSHROOM,b::BROWN_MUSHROOM,b::SUGAR_CANE];
        let mut distinct=std::collections::BTreeSet::new();
        for (id,key) in ids.into_iter().zip(NATURE_PATHS) {
            assert_eq!(crate::exploration264::surface_key(id),Some(key));
            let tile=nature_pixels(key).unwrap();
            assert_eq!(tile.dimensions(),(64,64));
            assert!(distinct.insert(tile.as_raw().clone()));
            assert!(tile.pixels().all(|p|p[3]==0||p[3]==255));
            if b::is_plant(id){
                let covered=tile.pixels().filter(|p|p[3]==255).count();
                assert!((150..3500).contains(&covered),"{key} {covered}");
                assert!((0..64).any(|x|tile.get_pixel(x,63)[3]==255),"floating plant {key}");
                assert!((0..64).all(|y|tile.get_pixel(0,y)[3]==0&&tile.get_pixel(63,y)[3]==0),"clipped plant {key}");
            }else{
                assert!(tile.pixels().all(|p|p[3]==255),"{key}");
            }
        }
    }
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
