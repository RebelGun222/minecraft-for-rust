use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Material {
    Grass,
    Dirt,
    Stone,
    Wood,
}

impl Material {
    pub const ALL: [Self; 4] = [Self::Grass, Self::Dirt, Self::Stone, Self::Wood];

    pub fn label(self) -> &'static str {
        match self {
            Self::Grass => "Grass",
            Self::Dirt => "Dirt",
            Self::Stone => "Stone",
            Self::Wood => "Wood",
        }
    }

    pub fn tile(self, vertical_normal: i32) -> Tile {
        match (self, vertical_normal) {
            (Self::Grass, 1) => Tile::GrassTop,
            (Self::Grass, -1) | (Self::Dirt, _) => Tile::Dirt,
            (Self::Grass, _) => Tile::GrassSide,
            (Self::Stone, _) => Tile::Stone,
            (Self::Wood, 0) => Tile::Bark,
            (Self::Wood, _) => Tile::WoodEnd,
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
