//! Decode only the user's already-validated local PNG. Compose the outer
//! layer once at world entry, then share one texture with both cameras.
use super::super::{FACES, illumination};
use ::image::{Pixel, RgbaImage};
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

fn flatten(src: &RgbaImage) -> Option<RgbaImage> {
    if !matches!(src.dimensions(), (64, 64 | 32)) {
        return None;
    }
    let mut out = src.clone();
    for (region, ox, oy) in [
        (Region::Head, 32, 0),
        (Region::Body, 16, 32),
        (Region::RightArm, 40, 32),
        (Region::LeftArm, 48, 48),
        (Region::RightLeg, 0, 32),
        (Region::LeftLeg, 0, 48),
    ] {
        let [x, y, w, d, h] = region.net();
        if y >= src.height() {
            continue;
        }
        for a in 0..2 * (w + d) {
            for b in 0..h + d {
                let p = out.get_pixel_mut(x + a, y + b);
                p[3] = 255;
                if oy < src.height() {
                    p.blend(src.get_pixel(ox + a, oy + b));
                }
            }
        }
    }
    Some(out)
}

pub(super) struct Skin {
    mesh: RefCell<Mesh>,
    legacy: bool,
}

impl Skin {
    pub(super) fn new(src: &RgbaImage) -> Option<Self> {
        let texture = crate::app::upload(&flatten(src)?);
        Some(Self {
            mesh: RefCell::new(Mesh {
                texture: Some(texture),
                vertices: Vec::with_capacity(24),
                indices: Vec::with_capacity(36),
            }),
            legacy: src.height() == 32,
        })
    }
    pub(super) fn draw(&self, region: Region, pose: Mat4, size: Vec3) {
        let (region, mirror) = match (self.legacy, region) {
            (true, Region::LeftArm) => (Region::RightArm, true),
            (true, Region::LeftLeg) => (Region::RightLeg, true),
            _ => (region, false),
        };
        let [x, y, w, d, h] = region.net().map(|n| n as f32);
        // Face order in the renderer is back, front, right, left, top, bottom.
        let faces = [
            [x + d + w + d, y + d, w, h],
            [x + d, y + d, w, h],
            [x, y + d, d, h],
            [x + d + w, y + d, d, h],
            [x + d + w, y + d, -w, -d],
            [x + d + 2. * w, y, -w, d],
        ];
        let pose = if mirror {
            pose * Mat4::from_scale(vec3(-1., 1., 1.))
        } else {
            pose
        };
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
        assert!(flatten(&s).is_some());
    }
    #[test]
    fn custom_sleeves_hat_and_left_arm_stay_independent() {
        let mut img = RgbaImage::new(64, 64);
        let gold = Rgba([255, 170, 15, 255]);
        let teal = Rgba([21, 164, 123, 255]);
        img.put_pixel(44, 36, gold);
        img.put_pixel(52, 52, teal);
        img.put_pixel(40, 8, gold);
        let baked = flatten(&img).unwrap();
        assert_eq!(baked[(44, 20)], gold);
        assert_eq!(baked[(36, 52)], teal);
        assert_eq!(baked[(8, 8)], gold);
        assert_eq!(img[(44, 20)][3], 0);
        let mut legacy = RgbaImage::new(64, 32);
        legacy.put_pixel(44, 20, teal);
        assert_eq!(flatten(&legacy).unwrap()[(44, 20)], teal);
        assert!(flatten(&RgbaImage::new(32, 32)).is_none());
    }
}
