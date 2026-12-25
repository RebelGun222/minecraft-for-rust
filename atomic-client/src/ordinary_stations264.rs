//! Narrow ordinary thermal station identity and plain block break admission.
//! Existing 26.4 recipe/thermal/harvest tables stay authoritative. Not a new
//! world generation or food-acquisition route.
use crate::{
    Material,
    catalog::{Item, catalog},
    thermal264::Station,
};

pub(crate) const fn key(material: Material) -> Option<&'static str> {
    match material {
        Material::Furnace => Some("minecraft:furnace"),
        Material::BlastFurnace => Some("minecraft:blast_furnace"),
        Material::Smoker => Some("minecraft:smoker"),
        _ => None,
    }
}
pub(crate) fn material_for_item(key: &str) -> Option<Material> {
    match key {
        "minecraft:blast_furnace" => Some(Material::BlastFurnace),
        "minecraft:smoker" => Some(Material::Smoker),
        _ => None,
    }
}
pub(crate) const fn station(material: Material) -> Option<Station> {
    match material {
        Material::Furnace => Some(Station::Furnace),
        Material::BlastFurnace => Some(Station::BlastFurnace),
        Material::Smoker => Some(Station::Smoker),
        _ => None,
    }
}
/// Whole canonical 26.4 table equality against Minestom and pinned mcmeta
/// confirms the only copied component is custom_name; ordinary stations have
/// no custom_name/component field in their storage. No explosion or enchanted
/// context. The station item is independent of contents and XP; the caller
/// stages those separately before removing the block.
pub(crate) fn plain_station_drop(material: Material) -> Result<(Item, u8), String> {
    let name = key(material).ok_or("Unsupported station block")?;
    let (table, hash) = match material {
        Material::Furnace => (
            "minecraft:blocks/furnace",
            "88001b053defb551c63a7d128166323dd973bdc337e24227ffe8bf970408e8f5",
        ),
        Material::BlastFurnace => (
            "minecraft:blocks/blast_furnace",
            "982c34c1126a240bea490d08c3e5f7bf4e7dd72b1c1cfda8ea473d375a443b06",
        ),
        Material::Smoker => (
            "minecraft:blocks/smoker",
            "ce260907514e113b72752997924ca62a47f9f40472da8894a4b2bb7456adb763",
        ),
        _ => return Err("Unadmitted station loot".into()),
    };
    let row = crate::loot264::index()
        .table(table)
        .ok_or("Missing pinned station loot table")?;
    if row.sha256 != hash {
        return Err("Unrecognized 26.4 station loot table".into());
    }
    let item = catalog()
        .item_from_java(name)
        .ok_or("Missing station item")?;
    if catalog().item(item).place != Some(material) {
        return Err("Station item mapping mismatch".into());
    }
    Ok((item, 1))
}
