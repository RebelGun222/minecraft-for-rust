use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Material {
    Grass,
    Dirt,
    Stone,
    Wood,
    Planks,
    #[serde(rename = "crafting_table")]
    CraftingTable,
    Cobblestone,
}

impl Material {
    pub const ALL: [Self; 4] = [Self::Grass, Self::Dirt, Self::Stone, Self::Wood];

    pub(crate) const CATALOG: [Self; 7] = [
        Self::Grass,
        Self::Dirt,
        Self::Stone,
        Self::Wood,
        Self::Planks,
        Self::CraftingTable,
        Self::Cobblestone,
    ];

    pub(crate) fn catalog_id(self) -> &'static str {
        match self {
            Self::Grass => "atomic:grass",
            Self::Dirt => "atomic:dirt",
            Self::Stone => "atomic:stone",
            Self::Wood => "atomic:wood",
            Self::Planks => "atomic:planks",
            Self::CraftingTable => "atomic:crafting_table",
            Self::Cobblestone => "atomic:cobblestone",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Grass => "Grass",
            Self::Dirt => "Dirt",
            Self::Stone => "Stone",
            Self::Wood => "Wood",
            Self::Planks => "Planks",
            Self::CraftingTable => "Crafting table",
            Self::Cobblestone => "Cobblestone",
        }
    }

    pub fn face_tile(self, face: crate::Cell, axis: crate::Axis) -> Tile {
        if self == Self::Wood {
            if face[axis.component()] != 0 {
                Tile::WoodEnd
            } else {
                Tile::Bark
            }
        } else {
            self.tile(face[1])
        }
    }

    pub fn tile(self, vertical_normal: i32) -> Tile {
        match (self, vertical_normal) {
            (Self::Grass, 1) => Tile::GrassTop,
            (Self::Grass, -1) | (Self::Dirt, _) => Tile::Dirt,
            (Self::Grass, _) => Tile::GrassSide,
            (Self::Stone | Self::Cobblestone, _) => Tile::Stone,
            (Self::Wood | Self::CraftingTable, 0) => Tile::Bark,
            (Self::Wood | Self::CraftingTable | Self::Planks, _) => Tile::WoodEnd,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Tile {
    GrassTop,
    GrassSide,
    Dirt,
    Stone,
    Bark,
    WoodEnd,
}

impl Tile {
    pub const ALL: [Self; 6] = [
        Self::GrassTop,
        Self::GrassSide,
        Self::Dirt,
        Self::Stone,
        Self::Bark,
        Self::WoodEnd,
    ];

    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::GrassTop => "grass-top",
            Self::GrassSide => "grass-side",
            Self::Dirt => "dirt",
            Self::Stone => "stone",
            Self::Bark => "bark",
            Self::WoodEnd => "wood-end",
        }
    }

    pub fn png(self) -> &'static [u8] {
        match self {
            Self::GrassTop => include_bytes!("../assets/tiles/grass-top.png"),
            Self::GrassSide => include_bytes!("../assets/tiles/grass-side.png"),
            Self::Dirt => include_bytes!("../assets/tiles/dirt.png"),
            Self::Stone => include_bytes!("../assets/tiles/stone.png"),
            Self::Bark => include_bytes!("../assets/tiles/bark.png"),
            Self::WoodEnd => include_bytes!("../assets/tiles/wood-end.png"),
        }
    }
}
