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
    #[serde(rename = "coal_ore")]
    CoalOre,
    #[serde(rename = "iron_ore")]
    IronOre,
    Furnace,
    #[serde(rename = "oak_fence_gate")]
    OakFenceGate,
    #[serde(rename = "coal_block")]
    CoalBlock,
    #[serde(rename = "iron_block")]
    IronBlock,
    #[serde(rename = "raw_iron_block")]
    RawIronBlock,
    #[serde(rename = "blast_furnace")]
    BlastFurnace,
    Smoker,
}

impl Material {
    pub const ALL: [Self; 4] = [Self::Grass, Self::Dirt, Self::Stone, Self::Wood];

    pub(crate) const CATALOG: [Self; 16] = [
        Self::Grass,
        Self::Dirt,
        Self::Stone,
        Self::Wood,
        Self::Planks,
        Self::CraftingTable,
        Self::Cobblestone,
        Self::CoalOre,
        Self::IronOre,
        Self::Furnace,
        Self::OakFenceGate,
        Self::CoalBlock,
        Self::IronBlock,
        Self::RawIronBlock,
        Self::BlastFurnace,
        Self::Smoker,
    ];

    pub(crate) fn is_mineral_cube(self) -> bool {
        matches!(self, Self::CoalBlock | Self::IronBlock | Self::RawIronBlock)
    }

    pub(crate) const fn fast_station(self) -> bool {
        matches!(self, Self::BlastFurnace | Self::Smoker)
    }
    pub(crate) fn catalog_id(self) -> &'static str {
        match self {
            Self::Grass => "atomic:grass",
            Self::Dirt => "atomic:dirt",
            Self::Stone => "atomic:stone",
            Self::Wood => "atomic:wood",
            Self::Planks => "atomic:planks",
            Self::CraftingTable => "atomic:crafting_table",
            Self::Cobblestone => "atomic:cobblestone",
            Self::CoalOre => "atomic:coal_ore",
            Self::IronOre => "atomic:iron_ore",
            Self::Furnace => "atomic:furnace",
            Self::OakFenceGate => "atomic:oak_fence_gate",
            Self::CoalBlock => "atomic:coal_block",
            Self::IronBlock => "atomic:iron_block",
            Self::RawIronBlock => "atomic:raw_iron_block",
            Self::BlastFurnace => "atomic:blast_furnace",
            Self::Smoker => "atomic:smoker",
        }
    }

    /// Stable registry identity of the actual represented block, not the
    /// historical broad Atomic display name. Oak bark/end is oak_log and
    /// the grass surface with dirt sides is grass_block, not short_grass.
    pub(crate) fn java_block_id(self)->&'static str {
        match self {
            Self::Grass=>"minecraft:grass_block",Self::Dirt=>"minecraft:dirt",Self::Stone=>"minecraft:stone",
            Self::Wood=>"minecraft:oak_log",Self::Planks=>"minecraft:oak_planks",
            Self::CraftingTable=>"minecraft:crafting_table",Self::Cobblestone=>"minecraft:cobblestone",
            Self::CoalOre=>"minecraft:coal_ore",Self::IronOre=>"minecraft:iron_ore",Self::Furnace=>"minecraft:furnace",
            Self::OakFenceGate=>"minecraft:oak_fence_gate",Self::CoalBlock=>"minecraft:coal_block",
            Self::IronBlock=>"minecraft:iron_block",Self::RawIronBlock=>"minecraft:raw_iron_block",
            Self::BlastFurnace=>"minecraft:blast_furnace",Self::Smoker=>"minecraft:smoker",
        }
    }
    /// Creative hotbar labels: exact pinned Java 26.4 Russian block names
    /// (ru_ru asset SHA1 6daa46d0e8f5cbaa19d34002cb291ffc48a2a220).
    /// Old teaching/debug labels and their log contracts are separate.
    pub(crate) fn creative_label(self,russian:bool)->&'static str {
        let (en,ru)=match self {
            Self::Grass=>("Grass Block","Дёрн"),Self::Dirt=>("Dirt","Земля"),
            Self::Stone=>("Stone","Камень"),Self::Wood=>("Oak Log","Дубовое бревно"),
            Self::Planks=>("Oak Planks","Дубовые доски"),Self::CraftingTable=>("Crafting Table","Верстак"),
            Self::Cobblestone=>("Cobblestone","Булыжник"),Self::CoalOre=>("Coal Ore","Угольная руда"),
            Self::IronOre=>("Iron Ore","Железная руда"),Self::Furnace=>("Furnace","Печь"),
            Self::OakFenceGate=>("Oak Fence Gate","Дубовые ворота"),Self::CoalBlock=>("Block of Coal","Угольный блок"),
            Self::IronBlock=>("Block of Iron","Железный блок"),Self::RawIronBlock=>("Block of Raw Iron","Блок рудного железа"),
            Self::BlastFurnace=>("Blast Furnace","Плавильная печь"),Self::Smoker=>("Smoker","Коптильня"),
        };
        if russian{ru}else{en}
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
            Self::CoalOre => "Coal ore",
            Self::IronOre => "Iron ore",
            Self::Furnace => "Furnace",
            Self::OakFenceGate => "Oak fence gate",
            Self::CoalBlock => "Coal block",
            Self::IronBlock => "Iron block",
            Self::RawIronBlock => "Raw iron block",
            Self::BlastFurnace => "Blast furnace",
            Self::Smoker => "Smoker",
        }
    }

    /// Own placeholder tint over an unchanged Atomic tile; not a Java texture.
    pub(crate) fn tint(self) -> [f32; 3] {
        match self {
            Self::CoalOre => [0.45, 0.49, 0.61],
            Self::IronOre => [0.98, 0.73, 0.57],
            Self::CoalBlock => [0.42, 0.46, 0.56],
            Self::IronBlock => [0.86, 0.91, 1.0],
            Self::RawIronBlock => [0.95, 0.74, 0.54],
            Self::BlastFurnace => [0.65, 0.75, 0.85],
            Self::Smoker => [0.83, 0.66, 0.48],
            _ => [1.; 3],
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
            (
                Self::Stone
                | Self::Cobblestone
                | Self::CoalOre
                | Self::IronOre
                | Self::Furnace
                | Self::BlastFurnace
                | Self::Smoker
                | Self::CoalBlock
                | Self::IronBlock
                | Self::RawIronBlock,
                _,
            ) => Tile::Stone,
            (Self::Wood | Self::CraftingTable, 0) => Tile::Bark,
            (Self::Wood | Self::CraftingTable | Self::Planks | Self::OakFenceGate, _) => {
                Tile::WoodEnd
            }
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
