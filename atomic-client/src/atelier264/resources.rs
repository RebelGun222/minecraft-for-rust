//! Original 64 px surfaces and cutouts in row-major order. Resolve only
//! explicit paths. A tile is uploaded on its own, never sampled across cells.
use image::RgbaImage;
use std::sync::OnceLock;

const SIDE: u32 = 64;
struct Sheet {
    png: &'static [u8],
    paths: &'static [&'static str],
    decoded: OnceLock<RgbaImage>,
}

static SHEETS: [Sheet; 11] = [
    Sheet {
        png: include_bytes!("../../assets/atelier/terrain.png"),
        paths: &[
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
        paths: &[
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
        paths: &[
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
        paths: &[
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
    Sheet {
        png: include_bytes!("../../assets/atelier/timber.png"),
        paths: &[
            "block/spruce_planks.png",
            "block/birch_planks.png",
            "block/jungle_planks.png",
            "block/acacia_planks.png",
            "block/dark_oak_planks.png",
            "block/mangrove_planks.png",
            "block/cherry_planks.png",
            "block/pale_oak_planks.png",
            "block/bamboo_planks.png",
            "block/crimson_planks.png",
            "block/warped_planks.png",
            "block/poplar_planks.png",
            "block/chiseled_stone_bricks.png",
            "block/mud_bricks.png",
            "block/end_stone.png",
            "block/end_stone_bricks.png",
        ],
        decoded: OnceLock::new(),
    },
    Sheet {
        png: include_bytes!("../../assets/atelier/masonry.png"),
        paths: &[
            "block/polished_granite.png",
            "block/polished_diorite.png",
            "block/polished_andesite.png",
            "block/polished_tuff.png",
            "block/tuff_bricks.png",
            "block/polished_deepslate.png",
            "block/deepslate_bricks.png",
            "block/cracked_deepslate_bricks.png",
            "block/deepslate_tiles.png",
            "block/cracked_deepslate_tiles.png",
            "block/polished_blackstone.png",
            "block/polished_blackstone_bricks.png",
            "block/cracked_polished_blackstone_bricks.png",
            "block/nether_bricks.png",
            "block/cracked_nether_bricks.png",
            "block/red_nether_bricks.png",
            "block/calcite.png",
            "block/polished_calcite.png",
            "block/polished_calcite_bricks.png",
            "block/cinnabar.png",
            "block/polished_cinnabar.png",
            "block/cinnabar_bricks.png",
            "block/sulfur.png",
            "block/polished_sulfur.png",
            "block/sulfur_bricks.png",
        ],
        decoded: OnceLock::new(),
    },
    Sheet {
        png: include_bytes!("../../assets/atelier/dyes.png"),
        paths: &[
            "block/white_wool.png",
            "block/light_gray_wool.png",
            "block/gray_wool.png",
            "block/black_wool.png",
            "block/brown_wool.png",
            "block/red_wool.png",
            "block/orange_wool.png",
            "block/yellow_wool.png",
            "block/lime_wool.png",
            "block/green_wool.png",
            "block/cyan_wool.png",
            "block/light_blue_wool.png",
            "block/blue_wool.png",
            "block/purple_wool.png",
            "block/magenta_wool.png",
            "block/pink_wool.png",
            "block/white_concrete.png",
            "block/light_gray_concrete.png",
            "block/gray_concrete.png",
            "block/black_concrete.png",
            "block/brown_concrete.png",
            "block/red_concrete.png",
            "block/orange_concrete.png",
            "block/yellow_concrete.png",
            "block/lime_concrete.png",
            "block/green_concrete.png",
            "block/cyan_concrete.png",
            "block/light_blue_concrete.png",
            "block/blue_concrete.png",
            "block/purple_concrete.png",
            "block/magenta_concrete.png",
            "block/pink_concrete.png",
            "block/white_terracotta.png",
            "block/light_gray_terracotta.png",
            "block/gray_terracotta.png",
            "block/black_terracotta.png",
            "block/brown_terracotta.png",
            "block/red_terracotta.png",
            "block/orange_terracotta.png",
            "block/yellow_terracotta.png",
            "block/lime_terracotta.png",
            "block/green_terracotta.png",
            "block/cyan_terracotta.png",
            "block/light_blue_terracotta.png",
            "block/blue_terracotta.png",
            "block/purple_terracotta.png",
            "block/magenta_terracotta.png",
            "block/pink_terracotta.png",
            "block/terracotta.png",
        ],
        decoded: OnceLock::new(),
    },
    Sheet {
        png: include_bytes!("../../assets/atelier/starter.png"),
        paths: &[
            "item/wooden_axe.png",
            "item/wooden_shovel.png",
            "item/wooden_hoe.png",
            "item/wooden_sword.png",
            "item/stone_axe.png",
            "item/stone_shovel.png",
            "item/stone_hoe.png",
            "item/stone_sword.png",
        ],
        decoded: OnceLock::new(),
    },
    Sheet {
        png: include_bytes!("../../assets/atelier/metal.png"),
        paths: &[
            "item/copper_pickaxe.png",
            "item/copper_axe.png",
            "item/copper_shovel.png",
            "item/copper_hoe.png",
            "item/copper_sword.png",
            "item/iron_pickaxe.png",
            "item/iron_axe.png",
            "item/iron_shovel.png",
            "item/iron_hoe.png",
            "item/iron_sword.png",
            "item/golden_pickaxe.png",
            "item/golden_axe.png",
            "item/golden_shovel.png",
            "item/golden_hoe.png",
            "item/golden_sword.png",
            "item/diamond_pickaxe.png",
            "item/diamond_axe.png",
            "item/diamond_shovel.png",
            "item/diamond_hoe.png",
            "item/diamond_sword.png",
            "item/netherite_pickaxe.png",
            "item/netherite_axe.png",
            "item/netherite_shovel.png",
            "item/netherite_hoe.png",
            "item/netherite_sword.png",
        ],
        decoded: OnceLock::new(),
    },
    Sheet {
        png: include_bytes!("../../assets/atelier/food.png"),
        paths: &["item/bowl.png", "item/mushroom_stew.png"],
        decoded: OnceLock::new(),
    },
    Sheet {
        png: include_bytes!("../../assets/atelier/armor.png"),
        paths: &[
            "item/copper_helmet.png",
            "item/copper_chestplate.png",
            "item/copper_leggings.png",
            "item/copper_boots.png",
            "item/iron_helmet.png",
            "item/iron_chestplate.png",
            "item/iron_leggings.png",
            "item/iron_boots.png",
            "item/golden_helmet.png",
            "item/golden_chestplate.png",
            "item/golden_leggings.png",
            "item/golden_boots.png",
            "item/diamond_helmet.png",
            "item/diamond_chestplate.png",
            "item/diamond_leggings.png",
            "item/diamond_boots.png",
            "item/netherite_helmet.png",
            "item/netherite_chestplate.png",
            "item/netherite_leggings.png",
            "item/netherite_boots.png",
        ],
        decoded: OnceLock::new(),
    },
];

#[cfg(test)]
pub(crate) fn paths() -> impl Iterator<Item = &'static str> {
    SHEETS.iter().flat_map(|sheet| sheet.paths.iter().copied())
}

pub(crate) fn pixels(path: &str) -> Option<RgbaImage> {
    SHEETS.iter().find_map(|sheet| {
        let i = sheet.paths.iter().position(|&key| key == path)? as u32;
        let data = sheet.decoded.get_or_init(|| {
            image::load_from_memory_with_format(sheet.png, image::ImageFormat::Png)
                .expect("embedded resource sheet")
                .into_rgba8()
        });
        let columns = data.width() / SIDE;
        Some(
            image::imageops::crop_imm(data, (i % columns) * SIDE, (i / columns) * SIDE, SIDE, SIDE)
                .to_image(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn forest_bowl_pair_has_one_contour_and_readable_contents_at_game_sizes() {
        let empty = pixels("item/bowl.png").unwrap();
        let full = pixels("item/mushroom_stew.png").unwrap();
        let ingot = pixels("item/copper_ingot.png").unwrap();
        for side in [16, 24, 32, 64] {
            let size = |tile: &RgbaImage| image::imageops::resize(tile, side, side, image::imageops::Nearest);
            let a = size(&empty);
            let b = size(&full);
            let c = size(&ingot);
            let silhouette = |tile: &RgbaImage| tile.pixels().filter(|p| p[3] == 255).count();
            let n = silhouette(&a);
            assert_eq!(n, silhouette(&b));
            // No visible halo/black rectangle, and comparable occupied area to a
            // small metallic sprite from the existing Atelier collection.
            assert!(n >= silhouette(&c) / 2 && n <= silhouette(&c) * 2);
            assert!(a.pixels().zip(b.pixels()).all(|(p, q)| p[3] == q[3]));
            let differences = a.pixels().zip(b.pixels()).filter(|(p,q)| {
                p[3]==255 && p.0[..3].iter().zip(q.0[..3].iter()).map(|(x,y)| x.abs_diff(*y) as u16).sum::<u16>() > 100
            }).count();
            assert!(differences * 7 >= n, "{side}px: insufficient center contrast: {differences}/{n}");
        }
    }

    #[test]
    fn distinct_cards_have_clean_boundaries_and_visible_small_silhouettes() {
        let mut paths = BTreeSet::new();
        let mut unique = BTreeSet::new();
        for sheet in &SHEETS {
            for &path in sheet.paths {
                assert!(paths.insert(path));
                let tile = pixels(path).unwrap();
                let (w, h) = sheet.decoded.get().unwrap().dimensions();
                assert_eq!((w % SIDE, h % SIDE), (0, 0));
                assert_eq!((w / SIDE * (h / SIDE)) as usize, sheet.paths.len());
                assert_eq!(tile.dimensions(), (SIDE, SIDE));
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
        assert_eq!(
            paths.iter().filter(|p| p.starts_with("block/")).count(),
            138
        );
        assert_eq!(paths.iter().filter(|p| p.starts_with("item/")).count(), 71);
        assert!(pixels("block/../stone.png").is_none());
    }
}
