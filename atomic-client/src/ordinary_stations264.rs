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
/// Execute the shared invariant 26.4 component template for a validated
/// actual plain owning station; inventory contents and XP remain independent
/// outer transaction plans. Unknown/name-bearing hosts are not admitted.
pub(crate) fn plain_station_drop(
    material: Material,
    thermal: Option<&crate::thermal264::Thermal>,
    held: Option<crate::survival::Stack>,
    eligibility: crate::loot264::HarvestEligibility,
    receipt: &mut Option<String>,
) -> Result<Option<(Item, u8)>, String> {
    use crate::{loot_program264, loot264::Outcome, ordinary_loot264};
    let outcome = loot_program264::roll_thermal(
        material,
        thermal,
        ordinary_loot264::plain_tool(held),
        eligibility,
    );
    match &outcome {
        Outcome::NoDrop => {
            *receipt = loot_program264::component_receipt(material, &outcome);
            Ok(None)
        }
        Outcome::Drop { item, count } => {
            // A station item must preserve its exact ordinary placement
            // identity. No item or count guess, no component stripping.
            let name = key(material).ok_or("Unsupported station block")?;
            if item != name || *count != 1 {
                return Err("Unexpected station loot plan".into());
            }
            let mapped = catalog()
                .item_from_java(name)
                .ok_or("Missing station item")?;
            if catalog().item(mapped).place != Some(material) {
                return Err("Station item mapping mismatch".into());
            }
            *receipt = loot_program264::component_receipt(material, &outcome);
            Ok(Some((mapped, 1)))
        }
        Outcome::Unsupported(reason) => Err(format!("26.4 station loot unsupported: {reason}")),
    }
}
