//! Bake Atomic's material, dye and equipment sheets. Input order and layout
//! are documented in docs/visual-26.4/atelier-sources.md.
use image::{Rgba, RgbaImage, imageops};
use std::{env, path::PathBuf};

const TILE: u32 = 64;

fn cell(source: &RgbaImage, x: u32, y: u32, w: u32, h: u32) -> RgbaImage {
    // The original opaque sheets have no gutters. Stay just inside each cell.
    let left = (source.width() * x + w / 2) / w;
    let top = (source.height() * y + h / 2) / h;
    let right = (source.width() * (x + 1) + w / 2) / w;
    let bottom = (source.height() * (y + 1) + h / 2) / h;
    let crop = imageops::crop_imm(
        source,
        left + 3,
        top + 3,
        right - left - 6,
        bottom - top - 6,
    );
    imageops::resize(&*crop, TILE, TILE, imageops::FilterType::Lanczos3)
}

// Find a clear gutter near each expected division rather than cutting a
// pauldron or sword tip when two adjacent cells differ by several pixels.
fn cuts(extent: u32, count: u32, clear: impl Fn(u32) -> bool) -> Vec<u32> {
    let mut edges = vec![0];
    for i in 1..count {
        let expected = i * extent / count;
        let radius = extent / count / 6;
        let cut = (expected - radius..=expected + radius)
            .filter(|&x| clear(x) && clear(x - 1) && clear(x + 1))
            .min_by_key(|&x| x.abs_diff(expected))
            .expect("no clear sprite gutter");
        edges.push(cut);
    }
    edges.push(extent);
    edges
}

fn sprites(source: &RgbaImage, cols: u32, rows: u32) -> RgbaImage {
    let mut out = RgbaImage::new(cols * TILE, rows * TILE);
    let clear = |x, y| source.get_pixel(x, y)[3] < 128;
    let ys = cuts(source.height(), rows, |y| {
        (0..source.width()).all(|x| clear(x, y))
    });
    for (row, y) in ys.windows(2).enumerate() {
        let xs = cuts(source.width(), cols, |x| (y[0]..y[1]).all(|v| clear(x, v)));
        for (col, x) in xs.windows(2).enumerate() {
            let mut min = [x[1], y[1]];
            let mut max = [0, 0];
            for v in y[0]..y[1] {
                for u in x[0]..x[1] {
                    if !clear(u, v) {
                        min = [min[0].min(u), min[1].min(v)];
                        max = [max[0].max(u + 1), max[1].max(v + 1)];
                    }
                }
            }
            assert!(min[0] < max[0] && min[1] < max[1], "empty sprite");
            let (w, h) = (max[0] - min[0], max[1] - min[1]);
            let art = imageops::crop_imm(source, min[0], min[1], w, h);
            let scale = |d| (d * (TILE - 6) + w.max(h) / 2) / w.max(h);
            let mut icon =
                imageops::resize(&*art, scale(w), scale(h), imageops::FilterType::Lanczos3);
            for p in icon.pixels_mut() {
                if p[3] >= 128 {
                    p[3] = 255;
                } else {
                    *p = Rgba([0; 4]);
                }
            }
            let dx = col as u32 * TILE + (TILE - icon.width()) / 2;
            let dy = row as u32 * TILE + (TILE - icon.height()) / 2;
            imageops::replace(&mut out, &icon, dx.into(), dy.into());
        }
    }
    out
}

// Dye order is identical for wool, concrete and fired clay. Preserve the
// relief of each independently drawn material around its own mean luminance.
const DYES: [[u8; 3]; 16] = [
    [231, 231, 223],
    [181, 183, 181],
    [93, 100, 112],
    [44, 45, 55],
    [124, 78, 49],
    [184, 53, 52],
    [223, 111, 37],
    [234, 187, 50],
    [134, 189, 53],
    [75, 119, 54],
    [33, 141, 149],
    [78, 172, 218],
    [60, 83, 174],
    [126, 62, 170],
    [187, 66, 157],
    [229, 132, 161],
];

fn dyes(source: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(7 * TILE, 7 * TILE);
    let luma = |p: &Rgba<u8>| (p[0] as i32 * 3 + p[1] as i32 * 6 + p[2] as i32) / 10;
    for material in 0..3 {
        let base = cell(source, material % 2, material / 2, 2, 2);
        let mean = base.pixels().map(luma).sum::<i32>() / (TILE * TILE) as i32;
        for (i, dye) in DYES.iter().enumerate() {
            let index = material * 16 + i as u32;
            let tile = RgbaImage::from_fn(TILE, TILE, |x, y| {
                let d = luma(base.get_pixel(x, y)) - mean;
                let mut c = [255; 4];
                for k in 0..3 {
                    let color = dye[k] as i32;
                    let channel = match material {
                        0 => color + d * 7 / 8,
                        1 => color * 93 / 100 + d,
                        _ => (color * 7 + [164, 95, 70][k] * 3) / 10 + d * 4 / 5,
                    };
                    c[k] = channel.clamp(0, 255) as u8;
                }
                Rgba(c)
            });
            imageops::replace(
                &mut out,
                &tile,
                ((index % 7) * TILE).into(),
                ((index / 7) * TILE).into(),
            );
        }
    }
    imageops::replace(
        &mut out,
        &cell(source, 1, 1, 2, 2),
        (6 * TILE).into(),
        (6 * TILE).into(),
    );
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let dir = PathBuf::from(args.next().expect("output directory"));
    std::fs::create_dir_all(&dir)?;
    for (name, cols, rows) in [
        ("timber", 4, 4),
        ("masonry", 5, 5),
        ("dyes", 2, 2),
        ("starter", 4, 2),
        ("metal", 5, 5),
        ("armor", 4, 5),
    ] {
        let input = image::open(args.next().expect(name))?.into_rgba8();
        let sheet = match name {
            "dyes" => dyes(&input),
            "timber" | "masonry" => {
                let mut out = RgbaImage::new(cols * TILE, rows * TILE);
                for y in 0..rows {
                    for x in 0..cols {
                        let tile = cell(&input, x, y, cols, rows);
                        imageops::replace(&mut out, &tile, (x * TILE).into(), (y * TILE).into());
                    }
                }
                out
            }
            _ => sprites(&input, cols, rows),
        };
        sheet.save(dir.join(format!("{name}.png")))?;
    }
    Ok(())
}
