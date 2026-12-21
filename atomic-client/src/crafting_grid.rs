//! One positional recipe catalog for the Mine UI and transactional crafting.
//! Declaration alone does not grant an item, station, or placement behavior.
use crate::catalog::{Item, Station};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GridSource {
    Practice,
    Processing,
    Gate,
    Storage,
}

#[derive(Clone, Copy)]
pub(crate) struct GridRecipe {
    pub output: Item,
    pub rule: &'static str,
    pub count: u16,
    pub source: GridSource,
    min_station: Station,
}
impl GridRecipe {
    pub(crate) fn available_at(self, station: Station) -> bool {
        self.min_station == Station::Hands || station == Station::Workbench
    }
}

const fn binding(
    output: Item,
    rule: &'static str,
    count: u16,
    source: GridSource,
    min_station: Station,
) -> GridRecipe {
    GridRecipe {
        output,
        rule,
        count,
        source,
        min_station,
    }
}

pub(crate) const GRID_RECIPES: [GridRecipe; 9] = [
    binding(
        Item::StonePickaxe,
        "minecraft:stone_pickaxe",
        1,
        GridSource::Practice,
        Station::Workbench,
    ),
    binding(
        Item::Furnace,
        "minecraft:furnace",
        1,
        GridSource::Processing,
        Station::Workbench,
    ),
    binding(
        Item::OakFenceGate,
        "minecraft:oak_fence_gate",
        1,
        GridSource::Gate,
        Station::Workbench,
    ),
    binding(
        Item::CoalBlock,
        "minecraft:coal_block",
        1,
        GridSource::Storage,
        Station::Workbench,
    ),
    binding(
        Item::IronBlock,
        "minecraft:iron_block",
        1,
        GridSource::Storage,
        Station::Workbench,
    ),
    binding(
        Item::RawIronBlock,
        "minecraft:raw_iron_block",
        1,
        GridSource::Storage,
        Station::Workbench,
    ),
    binding(
        Item::Coal,
        "minecraft:coal",
        9,
        GridSource::Storage,
        Station::Hands,
    ),
    binding(
        Item::IronIngot,
        "minecraft:iron_ingot_from_iron_block",
        9,
        GridSource::Storage,
        Station::Hands,
    ),
    binding(
        Item::RawIron,
        "minecraft:raw_iron",
        9,
        GridSource::Storage,
        Station::Hands,
    ),
];
