//! Run explicitly against a locally prepared pinned reference folder. No game starts.
use atomic_client::{
    bulk_catalog::BulkCatalog,
    catalog_inventory::{ItemRegistry, StableStack, prepare_craft},
};
use std::{path::PathBuf, process::ExitCode};

fn report() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(
        args.next()
            .ok_or("Pass one prepared local catalog folder")?,
    );
    if args.next().is_some() {
        return Err("Pass only one local catalog folder".into());
    }
    let catalogue = BulkCatalog::load(&path)?;
    let rules = catalogue.ordinary_rules()?;
    let (recipes, ordinary_loot) = rules.counts();
    let (container_recipes, container_loot) = catalogue.container_rules()?.counts();
    if recipes
        != *catalogue
            .summary()
            .get("recipe_shapes_strict")
            .ok_or("Missing shaped count")?
            + *catalogue
                .summary()
                .get("recipe_shapeless_strict")
                .ok_or("Missing shapeless count")?
            + *catalogue
                .summary()
                .get("recipe_processors_strict")
                .ok_or("Missing processor count")?
        || ordinary_loot
            != *catalogue
                .summary()
                .get("block_loot_tables_strict")
                .ok_or("Missing block loot count")?
                + *catalogue
                    .summary()
                    .get("entity_loot_tables_strict")
                    .ok_or("Missing entity loot count")?
                + *catalogue
                    .summary()
                    .get("fishing_loot_tables_strict")
                    .ok_or("Missing fishing count")?
        || container_recipes != 0
        || container_loot
            != *catalogue
                .summary()
                .get("container_loot_tables_strict")
                .ok_or("Missing container count")?
    {
        return Err("Strict rule counts differ from the catalogue summary".into());
    }
    let target = catalogue.target();
    println!(
        "{} {} / protocol {} / DataVersion {}",
        target.edition, target.version, target.protocol, target.data_version
    );
    println!(
        "Accepted {} local sections; strict maps: {} recipes, {} ordinary loot and {} container loot entries.",
        catalogue.sections().len(),
        recipes,
        ordinary_loot,
        container_loot
    );
    let registry = ItemRegistry::from_catalog(&catalogue)?;
    let mut grid = std::array::from_fn(|_| std::array::from_fn(|_| None));
    for x in 0..3 {
        grid[0][x] = Some(StableStack::checked(
            &registry,
            "minecraft:cobblestone",
            2,
            0,
        )?);
    }
    for y in 1..3 {
        grid[y][1] = Some(StableStack::checked(&registry, "minecraft:stick", 2, 0)?);
    }
    let craft =
        prepare_craft(&rules, &registry, true, &grid)?.ok_or("Pinned craft did not match")?;
    if craft.recipe != "minecraft:stone_pickaxe"
        || craft.output.item_key() != "minecraft:stone_pickaxe"
        || craft.output.count() != 1
        || craft.remaining[0][0]
            .as_ref()
            .is_none_or(|s| s.count() != 1)
        || !craft.overflow.is_empty()
        || prepare_craft(&rules, &registry, false, &grid)?.is_some()
    {
        return Err("Checked catalogue gave an incorrect stone-pickaxe transaction".into());
    }
    println!(
        "Inventory accepts {} stable IDs (names, not network IDs); verified a dry stone-pickaxe transaction.",
        registry.len()
    );
    println!("Gameplay activation: none.");
    for (name, count) in catalogue.summary() {
        println!("{name}: {count}");
    }
    Ok(())
}

fn main() -> ExitCode {
    match report() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Catalog rejected: {e}");
            ExitCode::FAILURE
        }
    }
}
