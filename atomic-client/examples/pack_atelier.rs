//! Import four Atomic artwork sheets into game-ready 4x4 atlases.
//! Each subtexture is sampled on its own. A small inset keeps the artwork
//! sheet's dividers out of the game and never crops an item's silhouette.
//! cargo run --example pack_atelier -- OUT_DIR terrain.png ores.png workshop.png loot.png
use image::{Rgba, RgbaImage, imageops};
use std::{env, path::PathBuf};

const EDGE: u32 = 64;
const GRID: u32 = 4;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let out = PathBuf::from(args.next().expect("output folder"));
    std::fs::create_dir_all(&out)?;
    for name in ["terrain", "ores", "workshop", "loot"] {
        let input = image::open(args.next().expect("missing input sheet"))?.into_rgba8();
        assert_eq!(input.dimensions(), (1254, 1254), "unexpected source size");
        let mut sheet = RgbaImage::new(EDGE * GRID, EDGE * GRID);
        let sprite = name == "loot";
        let inset = if sprite { 0 } else { 4 };
        let cut = |i: u32| (i * input.width() + 2) / GRID;
        for y in 0..GRID {
            for x in 0..GRID {
                let tile = imageops::crop_imm(
                    &input,
                    cut(x) + inset,
                    cut(y) + inset,
                    cut(x + 1) - cut(x) - 2 * inset,
                    cut(y + 1) - cut(y) - 2 * inset,
                )
                .to_image();
                let mut packed =
                    imageops::resize(&tile, EDGE, EDGE, imageops::FilterType::Lanczos3);
                if sprite {
                    // Binary coverage keeps transparent edges clean in the 3D cutout pass.
                    for p in packed.pixels_mut() {
                        if p[3] < 128 {
                            *p = Rgba([0; 4]);
                        } else {
                            p[3] = 255;
                        }
                    }
                }
                imageops::replace(&mut sheet, &packed, (x * EDGE).into(), (y * EDGE).into());
            }
        }
        sheet.save(out.join(format!("{name}.png")))?;
    }
    Ok(())
}
