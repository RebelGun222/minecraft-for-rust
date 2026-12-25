use crate::{Axis, Material, Tile};
use serde::Deserialize;
use std::{collections::HashSet, sync::OnceLock};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) enum Item {
    Log,
    Planks,
    Stick,
    Workbench,
    WoodenPickaxe,
    Cobblestone,
    CobblestoneSlab,
    StonePickaxe,
    Coal,
    RawIron,
    Furnace,
    IronIngot,
    OakFenceGate,
    CoalBlock,
    IronBlock,
    RawIronBlock,
    Named(&'static str),
}
const LEGACY_KEYS: &[(&str, Item, &str)] = &[
    ("atomic:wood", Item::Log, "minecraft:oak_log"),
    ("atomic:planks", Item::Planks, "minecraft:oak_planks"),
    ("atomic:stick", Item::Stick, "minecraft:stick"),
    ("atomic:crafting_table", Item::Workbench, "minecraft:crafting_table"),
    ("atomic:wooden_pickaxe", Item::WoodenPickaxe, "minecraft:wooden_pickaxe"),
    ("atomic:cobblestone", Item::Cobblestone, "minecraft:cobblestone"),
    ("atomic:cobblestone_slab", Item::CobblestoneSlab, "minecraft:cobblestone_slab"),
    ("atomic:stone_pickaxe", Item::StonePickaxe, "minecraft:stone_pickaxe"),
    ("atomic:coal", Item::Coal, "minecraft:coal"),
    ("atomic:raw_iron", Item::RawIron, "minecraft:raw_iron"),
    ("atomic:furnace", Item::Furnace, "minecraft:furnace"),
    ("atomic:iron_ingot", Item::IronIngot, "minecraft:iron_ingot"),
    ("atomic:oak_fence_gate", Item::OakFenceGate, "minecraft:oak_fence_gate"),
    ("atomic:coal_block", Item::CoalBlock, "minecraft:coal_block"),
    ("atomic:iron_block", Item::IronBlock, "minecraft:iron_block"),
    ("atomic:raw_iron_block", Item::RawIronBlock, "minecraft:raw_iron_block"),
];
impl serde::Serialize for Item {
    fn serialize<S: serde::Serializer>(&self, serializer:S)->Result<S::Ok,S::Error> {
        let key = match self { Self::Named(k)=>*k, _=>LEGACY_KEYS.iter().find(|r| r.1==*self)
            .expect("all legacy items").0 };
        serializer.serialize_str(key)
    }
}
impl<'de> serde::Deserialize<'de> for Item {
    fn deserialize<D: serde::Deserializer<'de>>(d:D)->Result<Self,D::Error>{
        let key=String::deserialize(d)?;
        if let Some((_,item,_))=LEGACY_KEYS.iter().find(|r|r.0==key){return Ok(*item)}
        if key=="minecraft:air" || LEGACY_KEYS.iter().any(|r|r.2==key){
            return Err(serde::de::Error::custom("empty item or noncanonical saved alias"))
        }
        let row=crate::registry264::registry().item(&key).ok_or_else(||serde::de::Error::custom("unknown versioned item"))?;
        Ok(Self::Named(row.key))
    }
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
            Self::CobblestoneSlab => "Cobblestone Slab",
            Self::StonePickaxe => "Stone pickaxe",
            Self::Coal => "Coal",
            Self::RawIron => "Raw iron",
            Self::Furnace => "Furnace",
            Self::IronIngot => "Iron ingot",
            Self::OakFenceGate => "Oak fence gate",
            Self::CoalBlock => "Coal block",
            Self::IronBlock => "Iron block",
            Self::RawIronBlock => "Raw iron block",
            Self::Named(key) => key.strip_prefix("minecraft:").unwrap_or(key),
        }
    }

    pub(crate) fn compacted_material(self) -> Option<Material> {
        match self {
            Self::CoalBlock => Some(Material::CoalBlock),
            Self::IronBlock => Some(Material::IronBlock),
            Self::RawIronBlock => Some(Material::RawIronBlock),
            _ => None,
        }
    }

    pub(crate) fn is_compacted(self) -> bool {
        self.compacted_material().is_some()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PickTier {
    Wood,
    Stone,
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
    pub java_key: String,
    pub pick_tier: Option<PickTier>,
    pub mining_speed_reference: Option<f32>,
    pub stack_limit: u8,
    pub durability: u16,
    pub place: Option<Material>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BlockDef {
    pub id: String,
    pub java_key: String,
    pub stone_pick_ticks: Option<u16>,
    pub min_pick_tier: Option<PickTier>,
    pub loot_table: Option<String>,
    pub hardness_reference: Option<f32>,
    pub blast_resistance_reference: Option<f32>,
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
    pub rule: Option<String>,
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
    #[serde(skip)]
    extras: std::collections::BTreeMap<&'static str, ItemDef>,
    pub recipes: Vec<RecipeDef>,
}

impl Catalog {
    fn load() -> Self {
        let mut c: Self = serde_json::from_str(include_str!("../assets/catalog-v1.json"))
            .expect("valid embedded catalog schema");
        // Preserve serialized Atomic keys; use one version's actual limits for
        // mining wear, cursor transfers, picking up, crafting and save validation.
        for item in &mut c.items {
            let facts = crate::registry264::registry().item(&item.java_key)
                .expect("every admitted legacy item maps to a 26.4 key");
            item.stack_limit = facts.stack_size;
            item.durability = facts.max_damage;
        }
        for key in crate::registry264::registry().item_keys() {
            if key=="minecraft:air" || LEGACY_KEYS.iter().any(|r|r.2==key) { continue }
            let facts=crate::registry264::registry().item(key).unwrap();
            c.extras.insert(key,ItemDef{id:Item::Named(key),java_key:key.to_owned(),pick_tier:None,
                mining_speed_reference:None,stack_limit:facts.stack_size,durability:facts.max_damage,
                // The smelted stone item returns to the already represented
                // legacy stone block and its existing texture, never a new shared ID.
                place: match key {
                    "minecraft:stone" => Some(Material::Stone),
                    "minecraft:dirt" => Some(Material::Dirt),
                    _ => crate::ordinary_stations264::material_for_item(key),
                }});
        }
        // A fast-station block descriptor is derived from the exact published
        // harvest table, not a new manually-authored mining rule or 26.3 data.
        for kind in [Material::BlastFurnace, Material::Smoker] {
            let key = crate::ordinary_stations264::key(kind).expect("known fast station");
            let hand = crate::harvest264::dry_plan(key, None, 0).expect("26.4 hand block fact");
            let wood = crate::harvest264::dry_plan(key, Some("minecraft:wooden_pickaxe"), 0)
                .expect("26.4 wood block fact");
            let stone = crate::harvest264::dry_plan(key, Some("minecraft:stone_pickaxe"), 0)
                .expect("26.4 stone block fact");
            c.blocks.push(BlockDef {
                id: kind.catalog_id().into(),
                java_key: key.into(),
                stone_pick_ticks: Some(stone.ticks.try_into().expect("bounded station ticks")),
                min_pick_tier: None,
                loot_table: None,
                hardness_reference: Some(hand.hardness),
                blast_resistance_reference: None,
                state: "default".into(),
                axes: vec![],
                textures: std::array::from_fn(|_| "stone".into()),
                fallback: true,
                recipe: None,
                hand_ticks: hand.ticks.try_into().expect("bounded station ticks"),
                pick_ticks: wood.ticks.try_into().expect("bounded station ticks"),
                needs_pick: !hand.can_harvest,
                drop: None,
            });
        }
        c
    }

    fn validate(&self) -> Result<(), String> {
        fn ensure(valid: bool, message: impl FnOnce() -> String) -> Result<(), String> {
            if valid { Ok(()) } else { Err(message()) }
        }
        ensure(self.version == 1, || "unsupported catalog version".into())?;
        let mut blocks = HashSet::new();
        let mut items = HashSet::new();
        let mut java_items = HashSet::new();
        let mut recipes = HashSet::new();
        for item in &self.items {
            ensure(items.insert(item.id), || {
                format!("duplicate item {:?}", item.id)
            })?;
            ensure(
                item.java_key.starts_with("minecraft:")
                    && java_items.insert(&item.java_key)
                    && item.pick_tier.is_some() == item.mining_speed_reference.is_some()
                    && item.pick_tier.is_some() == (item.durability > 0)
                    && item
                        .mining_speed_reference
                        .is_none_or(|v| v > 0. && v.is_finite()),
                || format!("invalid item reference {:?}", item.id),
            )?;
            ensure(
                (1..=64).contains(&item.stack_limit)
                    && (item.durability == 0 || item.stack_limit == 1),
                || format!("invalid stack or durability {:?}", item.id),
            )?;
        }
        ensure(items.len() == 16, || "incomplete item catalog".into())?;
        for item in self.items.iter().filter(|item| item.id.is_compacted()) {
            ensure(
                item.stack_limit == 64
                    && item.place == item.id.compacted_material()
                    && item.durability == 0,
                || format!("invalid compact storage item {:?}", item.id),
            )?;
        }
        for r in &self.recipes {
            ensure(
                r.id.starts_with("atomic:") && recipes.insert(r.id.as_str()),
                || format!("invalid or duplicate recipe {}", r.id),
            )?;
            ensure(
                r.rule.as_deref().is_none_or(|id| {
                    r.station == Station::Workbench
                        && matches!(
                            (id, r.output),
                            ("minecraft:stone_pickaxe", Item::StonePickaxe)
                                | ("minecraft:furnace", Item::Furnace)
                        )
                }),
                || format!("bad rule reference {}", r.id),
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
            ensure(
                b.java_key.starts_with("minecraft:")
                    && b.min_pick_tier.is_none_or(|_| b.needs_pick)
                    && b.stone_pick_ticks
                        .is_none_or(|n| n > 0 && n <= b.pick_ticks)
                    && b.loot_table.as_ref().is_none_or(|id| {
                        id.starts_with("minecraft:blocks/")
                            && b.drop.is_none()
                            && (b.needs_pick
                                || (kind == Material::OakFenceGate
                                    && id == "minecraft:blocks/oak_fence_gate"))
                            && b.hardness_reference
                                .is_some_and(|v| v >= 0. && v.is_finite())
                            && b.blast_resistance_reference
                                .is_some_and(|v| v >= 0. && v.is_finite())
                    }),
                || format!("mining rule/reference {}", b.id),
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
    pub fn item_from_java(&self, id: &str) -> Option<Item> {
        self.extras.get(id).or_else(||self.items.iter().find(|f| f.java_key == id)).map(|f| f.id)
    }
    pub fn item(&self, id: Item) -> &ItemDef {
        if let Item::Named(k)=id { return &self.extras[k]; }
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
        assert_eq!(c.blocks.len(),16);
        assert_eq!(c.blocks.iter().filter(|b|!matches!(b.java_key.as_str(),"minecraft:blast_furnace"|"minecraft:smoker")).count(),14);
        let gate = c.state("atomic:oak_fence_gate", "default").unwrap();
        assert_eq!(gate.java_key, "minecraft:oak_fence_gate");
        assert_eq!(
            (gate.hardness_reference, gate.blast_resistance_reference),
            (Some(2.), Some(3.))
        );
        assert!(!gate.needs_pick);
        assert!(c.state("atomic:oak_fence_gate", "axis=x").is_none());
        assert!(c.state("atomic:stone", "default").is_some());
        assert!(c.state("atomic:stone", "axis=y").is_none());
        let wood = c.state("atomic:wood", "default").unwrap();
        for axis in ["axis=x", "axis=y", "axis=z"] {
            assert!(std::ptr::eq(wood, c.state("atomic:wood", axis).unwrap()));
        }
        assert!(c.state("atomic:wood", "axis=w").is_none());
        assert_eq!(
            c.blocks.iter().map(|b| b.axes.len().max(1)).sum::<usize>(),
            18
        );
        for kind in [Material::BlastFurnace,Material::Smoker] {
            let b=c.state(kind.catalog_id(),"default").unwrap();
            let key=crate::ordinary_stations264::key(kind).unwrap();
            let hand=crate::harvest264::dry_plan(key,None,0).unwrap();
            let wood=crate::harvest264::dry_plan(key,Some("minecraft:wooden_pickaxe"),0).unwrap();
            let stone=crate::harvest264::dry_plan(key,Some("minecraft:stone_pickaxe"),0).unwrap();
            assert_eq!(b.java_key,key);
            assert_eq!(u32::from(b.hand_ticks),hand.ticks);
            assert_eq!(u32::from(b.pick_ticks),wood.ticks);
            assert_eq!(b.stone_pick_ticks.map(u32::from),Some(stone.ticks));
            assert_eq!(b.hardness_reference,Some(hand.hardness));
            assert_eq!(b.needs_pick,!hand.can_harvest);
            assert_eq!(c.item(c.item_from_java(key).unwrap()).place,Some(kind));
            assert!(b.fallback);
        }
        let furnace = c.state("atomic:furnace", "default").unwrap();
        assert!(furnace.fallback && furnace.axes.is_empty());
        assert!(c.state("atomic:furnace", "axis=x").is_none());
        assert_eq!(
            c.item_from_java("minecraft:iron_ingot"),
            Some(Item::IronIngot)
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
