//! Original authored textures, baked into a single executable. Each crop is uploaded
//! as its own GPU texture (no atlas bleed at edges); the decoded atlas is shared.
pub(crate) mod resources;
use image::RgbaImage;
use std::sync::OnceLock;
pub(crate) const SURFACES: &str = include_str!("../assets/atelier/keys.txt");
pub(crate) const ICONS: &str = include_str!("../assets/atelier/items.txt");
const SURFACE_PNG: &[u8] = include_bytes!("../assets/atelier/surfaces.png");
const ICON_PNG: &[u8] = include_bytes!("../assets/atelier/items.png");
pub(crate) fn pixels(key: &str) -> Option<RgbaImage> {
    static TILE: OnceLock<RgbaImage> = OnceLock::new();
    static ITEMS: OnceLock<RgbaImage> = OnceLock::new();
    let (keys, src, atlas) = if key.starts_with("item/") { (ICONS, ICON_PNG, &ITEMS) } else { (SURFACES, SURFACE_PNG, &TILE) };
    let i = keys.lines().position(|k| k == key)? as u32;
    let a = atlas.get_or_init(|| image::load_from_memory_with_format(src, image::ImageFormat::Png).expect("tested embedded Atomic artwork").into_rgba8());
    Some(image::imageops::crop_imm(a, (i%12)*32, (i/12)*32, 32, 32).to_image())
}
/// Native GUI QA only. Frame-to-frame clock includes swap/compositor time; it is
/// not a GPU timer or a performance claim for the player's hardware.
#[derive(Debug, Clone)]
pub(crate) struct FrameMeter {
    previous:std::time::Instant,
    micros:Vec<u128>,
}
impl FrameMeter {
    pub(crate) fn opt_in()->Option<Self>{
        (std::env::var("ATOMIC_VISUAL_FRAME_SAMPLE").as_deref()==Ok("1")).then(||
            Self { previous:std::time::Instant::now(), micros:Vec::with_capacity(65) })
    }
    pub(crate) fn sample(&mut self){
        let now=std::time::Instant::now();self.micros.push((now-self.previous).as_micros());self.previous=now;
        if self.micros.len()==65 {
            // Discard the first interval (including loading the scene) of each batch.
            let vals=&mut self.micros[1..];vals.sort_unstable();
            eprintln!("Atomic native frame sample: count=64 p50_us={} p95_us={}",vals[31],vals[60]);
            self.micros.clear();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    #[test]
    fn embedded_materials_and_equipment_have_distinct_decoded_pixels_and_correct_alpha() {
        for (src, opaque) in [(SURFACES,true),(ICONS,false)] {
            let mut footprints=BTreeSet::new();
            for key in src.lines() {
                let p=pixels(key).unwrap();
                assert_eq!(p.dimensions(),(32,32),"{key}");
                let filled=p.pixels().filter(|v|v[3]==255).count();
                assert!(if opaque {filled==1024} else {(45..850).contains(&filled)},"{key} {filled}");
                assert!(footprints.insert(p.into_raw()),"exact visual duplicate: {key}");
            }
            assert!(footprints.len()>=if opaque{120}else{48});
        }
        assert!(pixels("block/made_up.png").is_none());
    }
}

/// D4 UV transform per stock grass cell, plus locally continuous tint at its
/// world-space corners. Material ID, world RNG, mesh topology and user art stay untouched.
fn cell_hash(x:i32,z:i32)->u32 {
    let v=(x as u32).wrapping_mul(0x9e3779b1) ^ (z as u32).wrapping_mul(0xa511e9b3);
    let v=(v^(v>>16)).wrapping_mul(0x7feb352d);
    let v=(v^(v>>15)).wrapping_mul(0x846ca68b);
    v^(v>>16)
}
pub(crate) fn grass_uv(cell:[i32;3],(mut u,mut v):(f32,f32))->(f32,f32) {
    let h=cell_hash(cell[0],cell[2]);if h&1!=0 {std::mem::swap(&mut u,&mut v);}
    (if h&2==0{u}else{1.-u},if h&4==0{v}else{1.-v})
}
fn blend_field(x:i32,z:i32,size:i32)->f32{
    let (a,b)=(x.div_euclid(size),z.div_euclid(size));
    let smooth=|v:f32|v*v*(3.-2.*v);let mix=|a:f32,b:f32,t:f32|a+(b-a)*t;
    let (u,v)=(smooth(x.rem_euclid(size) as f32/size as f32),smooth(z.rem_euclid(size) as f32/size as f32));
    let n=|dx,dz|((cell_hash(a+dx,b+dz)&255) as f32-127.5)/127.5;
    mix(mix(n(0,0),n(1,0),u),mix(n(0,1),n(1,1),u),v)
}
pub(crate) fn grass_colour(x:i32,z:i32)->[f32;3]{
    let f=0.68*blend_field(x,z,7)+0.32*blend_field(x,z,13);
    [0.958+f*0.040,0.967+f*0.031,0.955-f*0.035]
}
#[test]
fn outdoor_field_avoids_straight_repeats_and_restarts_at_same_uv() {
    let mut mapping=std::collections::BTreeSet::new();
    for x in -12..12 {for z in -12..12 {
        let c=[x,0,z];let corners=[(0.,0.),(1.,0.),(1.,1.),(0.,1.)];
        let rotated:Vec<_>=corners.map(|p|grass_uv(c,p)).into_iter().map(|(u,v)|(u as u8,v as u8)).collect();
        assert_eq!(rotated.iter().copied().collect::<std::collections::BTreeSet<_>>().len(),4);
        mapping.insert(rotated);assert_eq!(grass_uv(c,(0.,0.)),grass_uv([x,42,z],(0.,0.)));
        for (u,v) in grass_colour(x,z).into_iter().zip(grass_colour(x+1,z)){
            assert!((u-v).abs()<0.025 && (0.9..=1.0).contains(&u));
        }
    }}
    assert_eq!(mapping.len(),8);
}
