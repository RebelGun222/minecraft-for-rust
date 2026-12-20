use crate::{Axis, Material, Tile};
use serde::Deserialize;
use std::{collections::HashSet, sync::OnceLock};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, serde::Serialize, Deserialize)]
pub(crate) enum Item {
    #[serde(rename = "atomic:wood")]
    Log,
    #[serde(rename = "atomic:planks")]
    Planks,
    #[serde(rename = "atomic:stick")]
    Stick,
    #[serde(rename = "atomic:crafting_table")]
    Workbench,
    #[serde(rename = "atomic:wooden_pickaxe")]
    WoodenPickaxe,
    #[serde(rename = "atomic:cobblestone")]
    Cobblestone,
}
impl Item {
    pub fn label(self) -> &'static str {
        match self {
            Self::Log => "Log",
            Self::Planks => "Planks",
            Self::Stick => "Stick",
            Self::Workbench => "Crafting table",
            Self::WoodenPickaxe => "Wooden pickaxe",
            Self::Cobblestone => "Cobblestone",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Station {
    Hands,
    Workbench,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ItemDef {
    pub id: Item,
    pub stack_limit: u8,
    pub durability: u16,
    pub place: Option<Material>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BlockDef {
    pub id: String,
    pub state: String,
    #[serde(default)]
    pub axes: Vec<Axis>,
    pub textures: [String; 3],
    pub fallback: bool,
    pub recipe: Option<String>,
    pub hand_ticks: u16,
    pub pick_ticks: u16,
    pub needs_pick: bool,
    pub drop: Option<Item>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecipeDef {
    pub id: String,
    pub output: Item,
    pub amount: u8,
    pub station: Station,
    pub input: Vec<(Item, u8)>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Catalog {
    pub version: u8,
    pub blocks: Vec<BlockDef>,
    pub items: Vec<ItemDef>,
    pub recipes: Vec<RecipeDef>,
}

impl Catalog {
    fn load() -> Self {
        serde_json::from_str(include_str!("../assets/catalog-v1.json"))
            .expect("valid embedded catalog schema")
    }

    fn validate(&self) -> Result<(), String> {
        fn ensure(valid: bool, message: impl FnOnce() -> String) -> Result<(), String> {
            if valid { Ok(()) } else { Err(message()) }
        }
        ensure(self.version == 1, || "unsupported catalog version".into())?;
        let mut blocks = HashSet::new();
        let mut items = HashSet::new();
        let mut recipes = HashSet::new();
        for item in &self.items {
            ensure(items.insert(item.id), || {
                format!("duplicate item {:?}", item.id)
            })?;
            ensure(
                (1..=64).contains(&item.stack_limit)
                    && (item.durability == 0 || item.stack_limit == 1),
                || format!("invalid stack or durability {:?}", item.id),
            )?;
        }
        ensure(items.len() == 6, || "incomplete item catalog".into())?;
        for r in &self.recipes {
            ensure(
                r.id.starts_with("atomic:") && recipes.insert(r.id.as_str()),
                || format!("invalid or duplicate recipe {}", r.id),
            )?;
            let limit = self
                .items
                .iter()
                .find(|i| i.id == r.output)
                .map_or(0, |i| i.stack_limit);
            ensure(
                r.amount > 0 && r.amount <= limit && !r.input.is_empty(),
                || format!("recipe output/input: {}", r.id),
            )?;
            let mut used = HashSet::new();
            for &(id, n) in &r.input {
                let limit = self
                    .items
                    .iter()
                    .find(|i| i.id == id)
                    .map_or(0, |i| i.stack_limit);
                ensure(n > 0 && n <= limit && used.insert(id), || {
                    format!("bad ingredient in {}", r.id)
                })?;
            }
        }
        for b in &self.blocks {
            let material = Material::CATALOG
                .iter()
                .copied()
                .find(|m| m.catalog_id() == b.id);
            ensure(
                material.is_some() && b.state == "default" && blocks.insert(b.id.as_str()),
                || format!("unknown or duplicate block state {}/{}", b.id, b.state),
            )?;
            let kind = material.unwrap();
            ensure(
                if kind == Material::Wood {
                    b.axes == [Axis::X, Axis::Y, Axis::Z]
                } else {
                    b.axes.is_empty()
                },
                || format!("invalid axis vocabulary for {}", b.id),
            )?;
            ensure(b.hand_ticks > 0 && b.pick_ticks > 0, || {
                format!("invalid mining ticks for {}", b.id)
            })?;
            ensure(b.drop.is_none_or(|id| items.contains(&id)), || {
                format!("unknown drop for {}", b.id)
            })?;
            ensure(
                b.recipe.as_deref().is_none_or(|r| recipes.contains(r)),
                || format!("unknown recipe for {}", b.id),
            )?;
            let real = [kind.tile(1).id(), kind.tile(0).id(), kind.tile(-1).id()];
            ensure(
                b.textures.iter().zip(real).all(|(name, real)| {
                    name == real && Tile::ALL.iter().any(|tile| tile.id() == name)
                }),
                || format!("invalid texture reference for {}", b.id),
            )?;
        }
        ensure(blocks.len() == Material::CATALOG.len(), || {
            "block catalog missing a material".into()
        })?;
        for i in &self.items {
            ensure(
                i.place
                    .is_none_or(|block| blocks.contains(block.catalog_id())),
                || format!("missing block for {:?}", i.id),
            )?;
        }
        Ok(())
    }

    pub fn state(&self, id: &str, state: &str) -> Option<&BlockDef> {
        self.blocks.iter().find(|b| {
            b.id == id && (b.state == state || b.axes.iter().any(|axis| axis.state_id() == state))
        })
    }
    pub fn item(&self, id: Item) -> &ItemDef {
        self.items
            .iter()
            .find(|i| i.id == id)
            .expect("embedded item reference")
    }
}

pub(crate) fn catalog() -> &'static Catalog {
    static REGISTRY: OnceLock<Catalog> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let c = Catalog::load();
        c.validate().expect("verified catalog references");
        c
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_catalog_recognizes_each_block_id_and_wood_axis_alias() {
        let c = Catalog::load();
        c.validate().unwrap();
        assert_eq!(c.blocks.len(), 7);
        assert!(c.state("atomic:stone", "default").is_some());
        assert!(c.state("atomic:stone", "axis=y").is_none());
        let wood = c.state("atomic:wood", "default").unwrap();
        for axis in ["axis=x", "axis=y", "axis=z"] {
            assert!(std::ptr::eq(wood, c.state("atomic:wood", axis).unwrap()));
        }
        assert!(c.state("atomic:wood", "axis=w").is_none());
        assert_eq!(
            c.blocks.iter().map(|b| b.axes.len().max(1)).sum::<usize>(),
            9
        );
        assert!(c.state("minecraft:stone", "default").is_none());
    }
    #[test]
    fn rejects_duplicates_missing_resources_bad_ranges_and_unknown_states() {
        let valid = Catalog::load();
        let invalid: [fn(&mut Catalog); 12] = [
            |c| c.blocks.push(c.blocks[0].clone()),
            |c| c.items.push(c.items[0].clone()),
            |c| c.recipes.push(c.recipes[0].clone()),
            |c| c.blocks[0].textures[0] = "missing".into(),
            |c| c.blocks[0].recipe = Some("atomic:nonexistent".into()),
            |c| c.items[0].stack_limit = 0,
            |c| c.blocks[0].state = "axis=invalid".into(),
            |c| c.recipes[0].input[0].1 = 0,
            |c| {
                c.items.remove(1);
            },
            |c| c.blocks[0].hand_ticks = 0,
            |c| c.blocks[0].axes.push(Axis::Y),
            |c| {
                c.blocks
                    .iter_mut()
                    .find(|b| b.id == "atomic:wood")
                    .unwrap()
                    .axes[0] = Axis::Y
            },
        ];
        for mutate in invalid {
            let mut c = valid.clone();
            mutate(&mut c);
            assert!(c.validate().is_err());
        }
    }
}
