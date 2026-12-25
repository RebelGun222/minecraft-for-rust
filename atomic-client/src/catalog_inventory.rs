//! Inventory facts keyed by stable names, separate from legacy saves and world behavior.
use crate::bulk_catalog::{BulkCatalog, strict_value};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

const FACTS_MAX: usize = 8 * 1024 * 1024;
const INVENTORY_MAX: usize = 32 * 1024;
const TARGET: &str = "26.3";
const SCHEMA: &str = "atomic-catalog-inventory-v1";
const FACT_STATUS: &str = "agreed_reference_not_measured";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ItemFacts {
    pub stack_limit: u16,
    pub max_wear: Option<u16>,
}

#[derive(Debug)]
pub struct ItemRegistry(BTreeMap<String, ItemFacts>, &'static str);

fn valid_item_id(key: &str) -> bool {
    key.strip_prefix("minecraft:").is_some_and(|path| {
        !path.is_empty()
            && path.len() <= 124
            && path.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || matches!(b, b'_' | b'.' | b'-' | b'/')
            })
            && !path.split('/').any(|p| matches!(p, "" | "." | ".."))
    })
}

fn agreed<'a>(facts: &'a Value, field: &str, key: &str) -> Result<&'a Value, String> {
    facts
        .get(field)
        .and_then(|row| row.as_object())
        .filter(|row| row.get("status").and_then(Value::as_str) == Some(FACT_STATUS))
        .and_then(|row| row.get("value"))
        .ok_or_else(|| format!("Missing agreed {field} for {key}"))
}

fn number(val: &Value, hi: u16) -> Option<u16> {
    val.as_u64()
        .and_then(|v| u16::try_from(v).ok())
        .filter(|n| (1..=hi).contains(n))
}

impl ItemRegistry {
    pub fn from_catalog(catalog: &BulkCatalog) -> Result<Self, String> {
        let facts = Self::from_value(catalog.read_section("item-properties")?)?;
        if catalog.summary().get("items") != Some(&facts.len()) {
            return Err("Missing item facts in the checked catalogue".into());
        }
        Ok(facts)
    }

    /// Parse only normalized factual rows. For real data use the version-checked catalogue.
    pub fn from_facts(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > FACTS_MAX {
            return Err("Item facts file too large".into());
        }
        Self::from_value(strict_value(bytes).map_err(|_| "Invalid or duplicate item facts JSON")?)
    }

    fn from_value(value: Value) -> Result<Self, String> {
        let rows = value
            .as_object()
            .filter(|o| !o.is_empty() && o.len() <= 16_384)
            .ok_or("Invalid item facts table")?;
        let mut registry = BTreeMap::new();
        for (key, fields) in rows {
            if !valid_item_id(key) {
                return Err("Invalid canonical catalogue item key".into());
            }
            let stack_limit = number(agreed(fields, "stack_limit", key)?, 99)
                .ok_or_else(|| format!("Invalid stack limit for {key}"))?;
            let wear_val = agreed(fields, "max_durability", key)?;
            let max_wear = if wear_val.is_null() {
                None
            } else {
                Some(
                    number(wear_val, u16::MAX)
                        .filter(|_| stack_limit == 1)
                        .ok_or_else(|| format!("Invalid durability fact for {key}"))?,
                )
            };
            registry.insert(
                key.clone(),
                ItemFacts {
                    stack_limit,
                    max_wear,
                },
            );
        }
        Ok(Self(registry, TARGET))
    }

    /// Exact 26.4 facts, never mislabeled as the older 26.3 file format.
    pub fn java264() -> &'static Self {
        static CACHE: std::sync::OnceLock<ItemRegistry> = std::sync::OnceLock::new();
        CACHE.get_or_init(|| {
            let facts = crate::registry264::registry();
            Self(facts.item_keys().map(|k| {
                let row = facts.item(k).unwrap();
                (k.to_owned(), ItemFacts { stack_limit: u16::from(row.stack_size),
                    max_wear: (row.max_damage != 0).then_some(row.max_damage) })
            }).collect(), "26.4")
        })
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn facts(&self, key: &str) -> Option<ItemFacts> {
        self.0.get(key).copied()
    }
    pub fn stack_limit(&self, key: &str) -> Option<u16> {
        (key != "minecraft:air")
            .then(|| self.facts(key).map(|facts| facts.stack_limit))
            .flatten()
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StableStack {
    key: String,
    count: u16,
    wear: u16,
}

impl StableStack {
    pub fn checked(
        registry: &ItemRegistry,
        key: &str,
        count: u16,
        wear: u16,
    ) -> Result<Self, String> {
        let s = Self {
            key: key.to_owned(),
            count,
            wear,
        };
        s.validate(registry)?;
        Ok(s)
    }

    fn validate(&self, registry: &ItemRegistry) -> Result<(), String> {
        let facts = registry
            .facts(&self.key)
            .filter(|_| self.key != "minecraft:air")
            .ok_or("Unregistered inventory item")?;
        if !(1..=facts.stack_limit).contains(&self.count)
            || facts
                .max_wear
                .map_or(self.wear != 0, |max| self.wear >= max)
        {
            return Err("Stack count or durability is outside the item's limits".into());
        }
        Ok(())
    }

    pub fn item_key(&self) -> &str {
        &self.key
    }
    pub fn count(&self) -> u16 {
        self.count
    }
    pub fn wear(&self) -> u16 {
        self.wear
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StableInventory {
    hotbar: [Option<StableStack>; 9],
    bag: [Option<StableStack>; 27],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredInventory {
    schema: String,
    target: String,
    hotbar: [Option<StableStack>; 9],
    bag: [Option<StableStack>; 27],
}

#[derive(Serialize)]
struct SaveInventory<'a> {
    schema: &'static str,
    target: &'static str,
    hotbar: &'a [Option<StableStack>; 9],
    bag: &'a [Option<StableStack>; 27],
}

impl StableInventory {
    pub fn get(&self, slot: usize) -> Option<&StableStack> {
        if slot < self.hotbar.len() {
            self.hotbar[slot].as_ref()
        } else {
            self.bag.get(slot - self.hotbar.len())?.as_ref()
        }
    }

    pub fn set(
        &mut self,
        slot: usize,
        stack: Option<StableStack>,
        registry: &ItemRegistry,
    ) -> Result<(), String> {
        let dest = if slot < self.hotbar.len() {
            &mut self.hotbar[slot]
        } else {
            self.bag
                .get_mut(slot - self.hotbar.len())
                .ok_or("Invalid inventory slot")?
        };
        if let Some(s) = &stack {
            s.validate(registry)?;
        }
        *dest = stack;
        Ok(())
    }

    fn validate(&self, registry: &ItemRegistry) -> Result<(), String> {
        for stack in self.hotbar.iter().chain(self.bag.iter()).flatten() {
            stack.validate(registry)?;
        }
        Ok(())
    }

    pub fn encode(&self, registry: &ItemRegistry) -> Result<Vec<u8>, String> {
        self.validate(registry)?;
        serde_json::to_vec(&SaveInventory {
            schema: SCHEMA,
            target: registry.1,
            hotbar: &self.hotbar,
            bag: &self.bag,
        })
        .map_err(|_| "Could not encode inventory".into())
    }

    pub fn decode(bytes: &[u8], registry: &ItemRegistry) -> Result<Self, String> {
        if bytes.len() > INVENTORY_MAX {
            return Err("Inventory file too large".into());
        }
        let doc = strict_value(bytes).map_err(|_| "Invalid or duplicate inventory JSON")?;
        let doc: StoredInventory =
            serde_json::from_value(doc).map_err(|_| "Invalid inventory fields")?;
        if doc.schema != SCHEMA || doc.target != registry.1 {
            return Err("Unsupported inventory version".into());
        }
        let result = Self {
            hotbar: doc.hotbar,
            bag: doc.bag,
        };
        result.validate(registry)?;
        Ok(result)
    }
}

/// A dry transaction. The consuming UI must recheck the original slots and
/// commit the grid, output and every overflow stack together or reject it.
#[derive(Debug, Eq, PartialEq)]
pub struct StableCraft {
    pub recipe: String,
    pub output: StableStack,
    pub remaining: [[Option<StableStack>; 3]; 3],
    pub overflow: Vec<StableStack>,
}

/// Uses the existing exact matcher and transaction evaluator. Inspects the
/// packed data only; it cannot change the supplied slots or world.
pub fn prepare_craft(
    rules: &crate::rules::RuleSet,
    registry: &ItemRegistry,
    workbench: bool,
    grid: &[[Option<StableStack>; 3]; 3],
) -> Result<Option<StableCraft>, String> {
    use crate::rules::{GridStack, GridTransaction};

    for s in grid.iter().flatten().flatten() {
        s.validate(registry)?;
        if s.wear != 0 {
            return Err("Worn inputs need confirmed item-component rules".into());
        }
    }

    let original = std::array::from_fn(|y| {
        std::array::from_fn(|x| {
            grid[y][x].as_ref().map(|s| GridStack {
                item: s.item_key().to_string(),
                count: s.count(),
            })
        })
    });
    let Some((id, txn)) =
        rules.catalog_transaction(workbench, &original, |item| registry.stack_limit(item))?
    else {
        return Ok(None);
    };
    let GridTransaction {
        output,
        remaining,
        overflow,
    } = txn;
    let stable = |s: GridStack| StableStack::checked(registry, &s.item, s.count, 0);
    let mut remainder = std::array::from_fn(|_| std::array::from_fn(|_| None));
    for (out, row) in remainder.iter_mut().zip(remaining) {
        for (dest, s) in out.iter_mut().zip(row) {
            *dest = s.map(stable).transpose()?;
        }
    }
    Ok(Some(StableCraft {
        recipe: id.to_string(),
        output: stable(output)?,
        remaining: remainder,
        overflow: overflow.into_iter().map(stable).collect::<Result<_, _>>()?,
    }))
}
