//! Collision boxes sampled from Java 26.4.1 in an empty block context.
//! None means unresolved, distinct from an empty collision shape.

use std::{collections::HashMap, sync::OnceLock};

pub struct StateShape {
    pub boxes: Box<[[f32; 6]]>,
    pub tile: u8,
}

pub fn state_shape(id: u32) -> Option<&'static StateShape> {
    static TABLE: OnceLock<HashMap<u32, StateShape>> = OnceLock::new();
    TABLE.get_or_init(|| {
        include_str!("../../tests/fixtures/26.4.1-block-shapes.txt")
            .lines().chain(include_str!("../../tests/fixtures/26.4.1-spruce-block-shapes.txt").lines()).map(|line| {
                let mut fields = line.split_whitespace();
                let id = fields.next().unwrap().parse().unwrap();
                // This chooses the existing visual material, not the collision geometry.
                let tile = match fields.next().unwrap() {
                    "air" | "cave_air" | "void_air" => 0,
                    "water" => 7,
                    "oak_slab" | "oak_stairs" => 8,
                    "spruce_slab" | "spruce_stairs" => 10,
                    "stone" => 3,
                    _ => unreachable!("fixture block family"),
                };
                let distances: Vec<f32> = fields.map(|v| v.parse().unwrap()).collect();
                assert_eq!(distances.len() % 6, 0);
                let boxes = distances.chunks_exact(6).map(|b| b.try_into().unwrap()).collect();
                (id, StateShape { boxes, tile })
            }).collect()
    }).get(&id)
}
