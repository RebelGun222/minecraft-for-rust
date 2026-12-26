//! Decode only the already-validated local PNG. Preserve each outer layer
//! as a raised cutout box on the exact same transform as its base limb.
//! Geometry/UV offsets: BrendanH18/VoxelCraft af4618ba (MIT); see sources.md.
use super::super::{FACES, illumination};
use ::image::RgbaImage;
use macroquad::prelude::*;
use std::cell::RefCell;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Region {
    Head,
    Body,
    RightArm,
    LeftArm,
    RightLeg,
    LeftLeg,
}

impl Region {
    const ALL:[Self;6]=[Self::Head,Self::Body,Self::RightArm,Self::LeftArm,Self::RightLeg,Self::LeftLeg];
    fn index(self)->usize{match self{Self::Head=>0,Self::Body=>1,Self::RightArm=>2,Self::LeftArm=>3,Self::RightLeg=>4,Self::LeftLeg=>5}}
    // Upper left of the box net, followed by width, depth and height.
    fn net(self) -> [u32; 5] {
        match self {
            Self::Head => [0, 0, 8, 8, 8],
            Self::Body => [16, 16, 8, 4, 12],
            Self::RightArm => [40, 16, 4, 4, 12],
            Self::LeftArm => [32, 48, 4, 4, 12],
            Self::RightLeg => [0, 16, 4, 4, 12],
            Self::LeftLeg => [16, 48, 4, 4, 12],
        }
    }
    /// VoxelCraft's six OVERLAYS UV origins, in donor pose order. Legacy
    /// 64×32 skins only contain the independent head hat.
    fn outer_net(self,legacy:bool)->Option<[u32;5]>{
        if legacy && self!=Self::Head{return None}
        const OVERLAYS:[[u32;2];6]=[[32,0],[16,32],[40,32],[48,48],[0,32],[0,48]];
        let [x,y]=OVERLAYS[self.index()];
        let [_,_,w,d,h]=self.net();
        Some([x,y,w,d,h])
    }
    /// VoxelCraft textured_box_grown: add the same local pixel growth on
    /// both sides, preserving the UV net and the unmodified limb transform.
    fn outer_size(self,size:Vec3)->Vec3{
        let [_,_,w,d,h]=self.net();
        let grow=if self==Self::Head{0.5}else{0.25};
        size+size/vec3(w as f32,h as f32,d as f32)*(2.*grow)
    }
}

/// Original Atomic "Sienna Explorer" texture. Painted directly in the
/// compatible cuboid net; no imported skin, Mojang pixels or armor silhouette.
/// Same pixels are used for the head, bare hands and every external camera.
pub(super) fn original_explorer() -> RgbaImage {
    use ::image::Rgba;
    let mut out=RgbaImage::new(64,64);
    let skin=[182u8,117,88];
    let shirt=[100,59,91]; let sleeve=[117,74,108];
    let trousers=[64,69,83]; let boot=[62,44,42]; let hair=[53,29,25];
    for region in [Region::Head,Region::Body,Region::RightArm,Region::LeftArm,Region::RightLeg,Region::LeftLeg] {
        let [x,y,w,d,h]=region.net();
        // top, bottom, right, front, left, back
        for (face,ox,oy,fw,fh) in [(0,x+d,y,w,d),(1,x+d+w,y,w,d),
          (2,x,y+d,d,h),(3,x+d,y+d,w,h),(4,x+d+w,y+d,d,h),(5,x+2*d+w,y+d,w,h)] {
            for v in 0..fh {for u in 0..fw {
                let c=match region {
                    Region::Head => {
                        if face==0 || face==5 || (v<=1 && face!=1)
                          || ((face==2 || face==4) && v<=3) {hair}
                        else if face==3 && v==3 && (u==1||u==2||u==5||u==6) {
                            if u==1||u==6 {[225,211,188]} else {[58,44,27]}
                        } else if face==3 && v==6 && (3..=4).contains(&u) {[105,61,52]}
                        else if face==3 && (u==3||u==4) && v==4 {[198,128,95]}
                        else {skin}
                    }
                    Region::Body => {
                        if face==3 && v<3 && (2..=5).contains(&u) {
                            if v==0 && (3..=4).contains(&u) {skin} else {[146,107,126]}
                        } else if v==10 && u==4 && face==3 {[170,136,86]}
                        else if v==10 {[72,50,49]} else {shirt}
                    }
                    Region::RightArm|Region::LeftArm => {
                        if face==1 || (face>=2 && v>=7) {skin}
                        else if face>=2 && v==6 {[143,102,135]} else {sleeve}
                    }
                    Region::RightLeg|Region::LeftLeg => {
                        if face==1 || (face>=2 && v>=9) {boot} else {trousers}
                    }
                };
                let delta=[-5i16,2,6,-1,-3][((u*3+v*5+face)%5) as usize];
                let shaded=c.map(|q| (i16::from(q)+delta).clamp(0,255) as u8);
                out.put_pixel(ox+u,oy+v,Rgba([shaded[0],shaded[1],shaded[2],255]));
            }}
        }
    }
    out
}

// Match the old base-alpha normalization on the original base rectangles,
// but do not composite any of the raised layer's pixels onto them.
fn base_pixels(src:&RgbaImage)->Option<RgbaImage>{
    if !matches!(src.dimensions(),(64,64|32)){return None}
    let mut out=src.clone();
    for region in Region::ALL{
        let [x,y,w,d,h]=region.net();
        if y>=src.height(){continue}
        for a in 0..2*(w+d){for b in 0..h+d{out.get_pixel_mut(x+a,y+b)[3]=255;}}
    }
    Some(out)
}
/// Only a real face counts; padding in unused skin-net corners is ignored.
/// VoxelCraft entity.wgsl material 1 discards alpha below 0.5.
fn has_outer(src:&RgbaImage,net:[u32;5])->bool{
    let [x,y,w,d,h]=net;
    let faces=[[x+d,y,w,d],[x+d+w,y,w,d],
        [x,y+d,d,h],[x+d,y+d,w,h],[x+d+w,y+d,d,h],[x+2*d+w,y+d,w,h]];
    faces.into_iter().any(|[x,y,w,h]|(x..x+w).any(|u|(y..y+h).any(|v|src[(u,v)][3]>=128)))
}
const OUTER_VERT:&str=r#"#version 100
attribute vec3 position;attribute vec2 texcoord;attribute vec4 color0;
uniform mat4 Projection;uniform mat4 Model;
varying mediump vec2 uv;varying lowp vec4 tint;
void main(){gl_Position=Projection*Model*vec4(position,1.0);uv=texcoord;tint=color0/255.0;}"#;
const OUTER_FRAG:&str=r#"#version 100
precision mediump float;
varying mediump vec2 uv;varying lowp vec4 tint;
uniform sampler2D Texture;
void main(){vec4 tex=texture2D(Texture,uv);if(tex.a<0.5)discard;gl_FragColor=vec4(tex.rgb*tint.rgb,1.0);}"#;
fn outer_material()->macroquad::material::Material{
    load_material(ShaderSource::Glsl{vertex:OUTER_VERT,fragment:OUTER_FRAG},
        MaterialParams{pipeline_params:PipelineParams{
            depth_write:true,depth_test:Comparison::LessOrEqual,..Default::default()
        },..Default::default()}).expect("profile skin alpha cutout")
}

pub(super) struct Skin {
    mesh: RefCell<Mesh>,
    legacy: bool,
    outer:[bool;6],
    cutout:Option<macroquad::material::Material>,
}

impl Skin {
    pub(super) fn new(src: &RgbaImage) -> Option<Self> {
        let pixels=base_pixels(src)?;
        let legacy=src.height()==32;
        let outer=Region::ALL.map(|r|r.outer_net(legacy).is_some_and(|net|has_outer(src,net)));
        let cutout=outer.iter().any(|&shown|shown).then(outer_material);
        let texture = crate::app::upload(&pixels);
        Some(Self {
            mesh: RefCell::new(Mesh {
                texture: Some(texture),
                vertices: Vec::with_capacity(24),
                indices: Vec::with_capacity(36),
            }),
            legacy,outer,cutout,
        })
    }
    pub(super) fn draw(&self, region: Region, pose: Mat4, size: Vec3) {
        let (region, mirror) = match (self.legacy, region) {
            (true, Region::LeftArm) => (Region::RightArm, true),
            (true, Region::LeftLeg) => (Region::RightLeg, true),
            _ => (region, false),
        };
        let pose = if mirror {
            pose * Mat4::from_scale(vec3(-1., 1., 1.))
        } else { pose };
        self.draw_layer(region.net(),pose,size);
        if self.outer[region.index()]{
            let material=self.cutout.as_ref().expect("covered outer layer");
            gl_use_material(material);
            self.draw_layer(region.outer_net(self.legacy).expect("admitted outer layer"),pose,region.outer_size(size));
            gl_use_default_material();
        }
    }
    fn draw_layer(&self,net:[u32;5],pose:Mat4,size:Vec3){
        let [x,y,w,d,h]=net.map(|n|n as f32);
        // Face order in the renderer is back, front, right, left, top, bottom.
        let faces = [
            [x + d + w + d, y + d, w, h],
            [x + d, y + d, w, h],
            [x, y + d, d, h],
            [x + d + w, y + d, d, h],
            [x + d + w, y + d, -w, -d],
            [x + d + 2. * w, y, -w, d],
        ];
        let mut m = self.mesh.borrow_mut();
        m.vertices.clear();
        m.indices.clear();
        let dims = vec2(64., if self.legacy { 32. } else { 64. });
        for ((n, down, right), [u, v, w, h]) in FACES.into_iter().zip(faces) {
            let i = m.vertices.len() as u16;
            let shade = illumination(pose.transform_vector3(n));
            for (s, t) in [(0., 0.), (0., 1.), (1., 1.), (1., 0.)] {
                let at = (n * 0.5 + right * (s - 0.5) + down * (t - 0.5)) * size;
                let uv = vec2(u + s * w, v + t * h) / dims;
                m.vertices
                    .push(Vertex::new2(pose.transform_point3(at), uv, shade));
            }
            m.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        }
        draw_mesh(&m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::image::Rgba;
    #[test]
    fn original_fallback_has_human_hands_face_and_no_metal_parts() {
        let s=original_explorer();assert_eq!(s.dimensions(),(64,64));
        let palm=s[(44,30)];let cuff=s[(44,23)];
        assert!(palm[0]>160 && palm[0]>palm[1]+45 && palm[1]>palm[2]+20);
        assert!(cuff[0]<140 && cuff[2]>100);
        assert!(s[(10,11)][0]<100 && s[(8,12)][0]>160);
        assert_eq!(s[(63,63)][3],0); // independent transparent optional overlays
        assert_eq!(s[(32,0)][3],0);
        assert!(base_pixels(&s).is_some());
        assert!(Region::ALL.into_iter().all(|r|!has_outer(&s,r.outer_net(false).unwrap())));
    }
    #[test]
    fn original_overlay_uv_layers_and_binary_cutouts_are_independent(){
        let mut img=RgbaImage::new(64,64);
        let colors=[Rgba([254,19,211,255]),Rgba([245,150,20,255]),Rgba([245,20,40,255]),
            Rgba([20,230,240,255]),Rgba([245,240,20,255]),Rgba([30,40,250,255])];
        for (r,color) in Region::ALL.into_iter().zip(colors){
            let [x,y,_,d,_]=r.outer_net(false).unwrap();
            img.put_pixel(x+d,y+d,color);
        }
        let base=base_pixels(&img).unwrap();
        for (r,color) in Region::ALL.into_iter().zip(colors){
            let [x,y,_,d,_]=r.outer_net(false).unwrap();
            let [bx,by,_,bd,_]=r.net();
            assert_eq!(base[(x+d,y+d)],color);
            assert_eq!(base[(bx+bd,by+bd)],Rgba([0,0,0,255]));
            assert!(has_outer(&img,r.outer_net(false).unwrap()));
        }
        let mut threshold=RgbaImage::new(64,64);
        let net=Region::Head.outer_net(false).unwrap();
        threshold.put_pixel(32,0,Rgba([1,2,3,255])); // unused corner
        threshold.put_pixel(40,8,Rgba([1,2,3,127]));
        assert!(!has_outer(&threshold,net));
        threshold.put_pixel(40,8,Rgba([1,2,3,128]));
        assert!(has_outer(&threshold,net));
        let legacy=RgbaImage::new(64,32);
        assert!(base_pixels(&legacy).is_some());
        assert_eq!(Region::Head.outer_net(true),Some([32,0,8,8,8]));
        assert!(Region::ALL.into_iter().skip(1).all(|r|r.outer_net(true).is_none()));
        assert!(base_pixels(&RgbaImage::new(32,32)).is_none());
    }
    #[test]
    fn pinned_voxelcraft_shell_inflates_pixels_without_moving_pivots_or_uv(){
        let px=0.9375/16.;
        for (r,expected) in Region::ALL.into_iter().zip([[32,0],[16,32],[40,32],[48,48],[0,32],[0,48]]){
            let [x,y,w,d,h]=r.outer_net(false).unwrap();
            let [_,_,bw,bd,bh]=r.net();
            assert_eq!([x,y],expected);assert_eq!([w,d,h],[bw,bd,bh]);
            let size=vec3(w as f32,h as f32,d as f32)*px;
            let grow=if r==Region::Head{px}else{0.5*px};
            assert!(r.outer_size(size).abs_diff_eq(size+Vec3::splat(grow),1e-7));
        }
        assert!(Region::RightArm.outer_size(vec3(0.25,0.75,0.25)).abs_diff_eq(vec3(0.28125,0.78125,0.28125),1e-7));
    }
}
