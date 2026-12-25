//! Original authored textures, baked into a single executable. Each crop is uploaded
//! as its own GPU texture (no atlas bleed at edges); the decoded atlas is shared.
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
