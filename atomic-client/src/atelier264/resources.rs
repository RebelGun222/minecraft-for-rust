//! Original 64 px surfaces and cutouts in row-major order. Resolve only
//! explicit paths. A tile is uploaded on its own, never sampled across cells.
use image::RgbaImage;
use std::sync::OnceLock;

const SIDE: u32 = 64;
struct Sheet {
    png: &'static [u8],
    paths: [&'static str; 16],
    decoded: OnceLock<RgbaImage>,
}

static SHEETS: [Sheet; 4] = [
    Sheet {
        png: include_bytes!("../../assets/atelier/terrain.png"),
        paths: [
            "block/grass_block_top.png",
            "block/grass_block_side.png",
            "block/dirt.png",
            "block/stone.png",
            "block/oak_log.png",
            "block/oak_log_top.png",
            "block/oak_planks.png",
            "block/cobblestone.png",
            "block/granite.png",
            "block/diorite.png",
            "block/andesite.png",
            "block/cobbled_deepslate.png",
            "block/tuff.png",
            "block/stone_bricks.png",
            "block/bricks.png",
            "block/mossy_stone_bricks.png",
        ],
        decoded: OnceLock::new(),
    },
    Sheet {
        png: include_bytes!("../../assets/atelier/ores.png"),
        paths: [
            "block/coal_ore.png",
            "block/iron_ore.png",
            "block/copper_ore.png",
            "block/gold_ore.png",
            "block/redstone_ore.png",
            "block/lapis_ore.png",
            "block/diamond_ore.png",
            "block/emerald_ore.png",
            "block/deepslate_coal_ore.png",
            "block/deepslate_iron_ore.png",
            "block/deepslate_copper_ore.png",
            "block/deepslate_gold_ore.png",
            "block/deepslate_redstone_ore.png",
            "block/deepslate_lapis_ore.png",
            "block/deepslate_diamond_ore.png",
            "block/deepslate_emerald_ore.png",
        ],
        decoded: OnceLock::new(),
    },
    Sheet {
        png: include_bytes!("../../assets/atelier/workshop.png"),
        paths: [
            "block/crafting_table_top.png",
            "block/crafting_table_front.png",
            "block/crafting_table_side.png",
            "block/coal_block.png",
            "block/furnace_top.png",
            "block/furnace_front.png",
            "block/furnace_side.png",
            "block/iron_block.png",
            "block/blast_furnace_top.png",
            "block/blast_furnace_front.png",
            "block/blast_furnace_side.png",
            "block/raw_iron_block.png",
            "block/smoker_top.png",
            "block/smoker_front.png",
            "block/smoker_side.png",
            "block/cracked_stone_bricks.png",
        ],
        decoded: OnceLock::new(),
    },
    Sheet {
        png: include_bytes!("../../assets/atelier/loot.png"),
        paths: [
            "item/coal.png",
            "item/raw_iron.png",
            "item/raw_copper.png",
            "item/raw_gold.png",
            "item/redstone.png",
            "item/lapis_lazuli.png",
            "item/diamond.png",
            "item/emerald.png",
            "item/charcoal.png",
            "item/iron_ingot.png",
            "item/copper_ingot.png",
            "item/gold_ingot.png",
            "item/amethyst_shard.png",
            "item/stick.png",
            "item/wooden_pickaxe.png",
            "item/stone_pickaxe.png",
        ],
        decoded: OnceLock::new(),
    },
];

#[cfg(test)]
pub(crate) fn paths() -> impl Iterator<Item = &'static str> {
    SHEETS.iter().flat_map(|sheet| sheet.paths)
}

pub(crate) fn pixels(path: &str) -> Option<RgbaImage> {
    SHEETS.iter().find_map(|sheet| {
        let i = sheet.paths.iter().position(|&key| key == path)? as u32;
        let data = sheet.decoded.get_or_init(|| {
            image::load_from_memory_with_format(sheet.png, image::ImageFormat::Png)
                .expect("embedded resource sheet")
                .into_rgba8()
        });
        Some(image::imageops::crop_imm(data, (i % 4) * SIDE, (i / 4) * SIDE, SIDE, SIDE).to_image())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn distinct_cards_have_clean_boundaries_and_visible_small_silhouettes() {
        let mut paths = BTreeSet::new();
        let mut unique = BTreeSet::new();
        for sheet in &SHEETS {
            for path in sheet.paths {
                assert!(paths.insert(path));
                let tile = pixels(path).unwrap();
                assert_eq!(sheet.decoded.get().unwrap().dimensions(), (256, 256));
                assert!(
                    unique.insert(tile.as_raw().clone()),
                    "duplicate art: {path}"
                );
                if path.starts_with("block/") {
                    assert!(tile.pixels().all(|p| p[3] == 255), "{path}");
                } else {
                    assert!(
                        tile.enumerate_pixels().all(|(x, y, p)| {
                            p[3] == 0
                                || (p[3] == 255 && (1..63).contains(&x) && (1..63).contains(&y))
                        }),
                        "clipped or translucent sprite: {path}"
                    );
                    for side in [16, 24, 32] {
                        let icon =
                            image::imageops::resize(&tile, side, side, image::imageops::Nearest);
                        let filled = icon.pixels().filter(|p| p[3] == 255).count() as u32;
                        assert!(
                            (side * side / 12..side * side * 4 / 5).contains(&filled),
                            "{path} at {side}px: {filled}"
                        );
                    }
                }
            }
        }
        assert_eq!(paths.len(), 64);
        assert!(pixels("block/../stone.png").is_none());
    }
}
