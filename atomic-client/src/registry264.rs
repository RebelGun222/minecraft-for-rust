//! Version-scoped facts, not a second simulation. Numeric IDs never enter Atomic saves.
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Debug, Deserialize)]
struct ItemRow(String, u8, u16, Option<u16>);
#[derive(Debug, Deserialize)]
struct BlockRow(String, u16, u16, Vec<(String, Vec<String>)>);
#[derive(Debug, Deserialize)]
struct EntityRow(String, f32, f32, f32);
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rows {
    version: (String, u16, u16, String, String),
    states: u16,
    items: Vec<ItemRow>,
    blocks: Vec<BlockRow>,
    entities: Vec<EntityRow>,
    block_tags: BTreeMap<String, Vec<u16>>,
    item_tags: BTreeMap<String, Vec<u16>>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item<'a> {
    pub key: &'a str,
    pub stack_size: u8,
    pub max_damage: u16,
    pub crafting_remainder: Option<&'a str>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entity<'a> {
    pub key: &'a str,
    pub width: f32,
    pub height: f32,
    pub eye_height: f32,
}
#[derive(Debug, PartialEq, Eq)]
pub struct State<'a> {
    pub block_key: &'a str,
    pub properties: Vec<(&'a str, &'a str)>,
}

pub struct Registry {
    rows: Rows,
    items: BTreeMap<String, u16>,
    blocks: BTreeMap<String, u16>,
    entities: BTreeMap<String, u16>,
}
fn index<'a>(keys: impl Iterator<Item = &'a str>) -> Result<BTreeMap<String, u16>, String> {
    let mut result = BTreeMap::new();
    for (i, key) in keys.enumerate() {
        if !key.strip_prefix("minecraft:").is_some_and(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        }) || result
            .insert(
                key.to_owned(),
                u16::try_from(i).map_err(|_| "oversized registry")?,
            )
            .is_some()
        {
            return Err(format!("bad or duplicate resource key {key}"));
        }
    }
    Ok(result)
}
impl Registry {
    fn parse(bytes: &str) -> Result<Self, String> {
        let rows: Rows = serde_json::from_str(bytes).map_err(|e| e.to_string())?;
        if (
            rows.version.0.as_str(),
            rows.version.1,
            rows.version.2,
            rows.version.3.as_str(),
            rows.version.4.as_str(),
        ) != ("26.4", 778, 5136, "104.0", "129.0")
        {
            return Err("wrong registry version".into());
        }
        let items = index(rows.items.iter().map(|r| r.0.as_str()))?;
        let blocks = index(rows.blocks.iter().map(|r| r.0.as_str()))?;
        let entities = index(rows.entities.iter().map(|r| r.0.as_str()))?;
        if items.get("minecraft:air") != Some(&0) || blocks.get("minecraft:air") != Some(&0) {
            return Err("missing empty ID".into());
        }
        if rows.items.iter().any(|r| {
            !(1..=99).contains(&r.1)
                || (r.2 > 0 && r.1 != 1)
                || r.3.is_some_and(|x| x == 0 || usize::from(x) >= items.len())
        }) {
            return Err("invalid item facts".into());
        }
        if rows.entities.iter().any(|r| {
            [r.1, r.2, r.3]
                .into_iter()
                .any(|n| !n.is_finite() || n < 0.)
        }) {
            return Err("invalid entity dimensions".into());
        }
        let mut next = 0u32;
        for BlockRow(_, first, default, props) in &rows.blocks {
            if u32::from(*first) != next || !props.windows(2).all(|p| p[0].0 < p[1].0) {
                return Err("invalid state order".into());
            }
            let mut size = 1u32;
            for (p, domain) in props {
                if p.is_empty()
                    || domain.is_empty()
                    || domain
                        .iter()
                        .enumerate()
                        .any(|(i, v)| v.is_empty() || domain[..i].contains(v))
                {
                    return Err("invalid state property".into());
                }
                size = size
                    .checked_mul(domain.len().try_into().map_err(|_| "state domain")?)
                    .ok_or("state range overflow")?;
            }
            next = next.checked_add(size).ok_or("state range overflow")?;
            if !(u32::from(*first)..next).contains(&u32::from(*default)) {
                return Err("invalid default state".into());
            }
        }
        if next != u32::from(rows.states) {
            return Err("incomplete state table".into());
        }
        for (tags, len) in [
            (&rows.block_tags, blocks.len()),
            (&rows.item_tags, items.len()),
        ] {
            if tags.values().any(|v| {
                v.windows(2).any(|p| p[0] >= p[1])
                    || v.last().is_some_and(|n| usize::from(*n) >= len)
            }) {
                return Err("invalid tag member IDs".into());
            }
        }
        Ok(Self {
            rows,
            items,
            blocks,
            entities,
        })
    }
    pub fn counts(&self) -> [usize; 6] {
        [
            self.items.len(),
            self.blocks.len(),
            usize::from(self.rows.states),
            self.entities.len(),
            self.rows.item_tags.len(),
            self.rows.block_tags.len(),
        ]
    }
    pub fn item_keys(&self) -> impl Iterator<Item = &str> {
        self.rows.items.iter().map(|r| r.0.as_str())
    }
    pub fn item(&self, key: &str) -> Option<Item<'_>> {
        let r = self.rows.items.get(usize::from(*self.items.get(key)?))?;
        Some(Item {
            key: &r.0,
            stack_size: r.1,
            max_damage: r.2,
            crafting_remainder: r.3.map(|i| self.rows.items[usize::from(i)].0.as_str()),
        })
    }
    pub fn entity(&self, key: &str) -> Option<Entity<'_>> {
        let r = self
            .rows
            .entities
            .get(usize::from(*self.entities.get(key)?))?;
        Some(Entity {
            key: &r.0,
            width: r.1,
            height: r.2,
            eye_height: r.3,
        })
    }
    pub fn in_item_tag(&self, tag: &str, key: &str) -> Option<bool> {
        Some(
            self.rows
                .item_tags
                .get(tag)?
                .binary_search(self.items.get(key)?)
                .is_ok(),
        )
    }
    pub fn in_block_tag(&self, tag: &str, key: &str) -> Option<bool> {
        Some(
            self.rows
                .block_tags
                .get(tag)?
                .binary_search(self.blocks.get(key)?)
                .is_ok(),
        )
    }
    pub fn block_id(&self, key: &str) -> Option<u16> {
        self.blocks.get(key).copied()
    }
    pub fn default_state(&self, key: &str) -> Option<u16> {
        Some(self.rows.blocks.get(usize::from(*self.blocks.get(key)?))?.2)
    }
    pub fn state_id(&self, key: &str, properties: &[(&str, &str)]) -> Option<u16> {
        let r = self.rows.blocks.get(usize::from(*self.blocks.get(key)?))?;
        if properties.len() != r.3.len() {
            return None;
        }
        let mut offset = 0usize;
        for (p, domain) in &r.3 {
            let (_, value) = properties.iter().find(|(k, _)| *k == p)?;
            offset = offset * domain.len() + domain.iter().position(|v| v == value)?;
        }
        u16::try_from(usize::from(r.1) + offset).ok()
    }
    /// Reading the owner alone doesn't allocate state properties.
    pub fn state_owner(&self, id: u16) -> Option<(usize, &str)> {
        if id >= self.rows.states {
            return None;
        }
        let i = self
            .rows
            .blocks
            .partition_point(|r| r.1 <= id)
            .checked_sub(1)?;
        Some((i, &self.rows.blocks[i].0))
    }
    /// Projects one property from the registry's mixed-radix encoding without
    /// building a vector of properties. Same order as state_key and state_id.
    pub fn state_property(&self, id: u16, name: &str) -> Option<&str> {
        let owner = self.state_owner(id)?.0;
        self.known_state_property(owner, id, name)
    }
    pub(crate) fn known_state_property(&self, owner: usize, id: u16, name: &str) -> Option<&str> {
        let row = self.rows.blocks.get(owner)?;
        let mut offset = usize::from(id.checked_sub(row.1)?);
        if self
            .rows
            .blocks
            .get(owner + 1)
            .map_or(self.rows.states, |r| r.1)
            <= id
        {
            return None;
        }
        for (k, domain) in row.3.iter().rev() {
            if k == name {
                return Some(&domain[offset % domain.len()]);
            }
            offset /= domain.len();
        }
        None
    }
    pub fn state_key(&self, id: u16) -> Option<State<'_>> {
        let i = self.state_owner(id)?.0;
        let r = &self.rows.blocks[i];
        let mut offset = usize::from(id - r.1);
        let mut props: Vec<_> =
            r.3.iter()
                .rev()
                .map(|(p, vs)| {
                    let v = vs[offset % vs.len()].as_str();
                    offset /= vs.len();
                    (p.as_str(), v)
                })
                .collect();
        props.reverse();
        Some(State {
            block_key: &r.0,
            properties: props,
        })
    }
}
/// Shipped facts for this specific version, validated once on first use.
pub fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        Registry::parse(include_str!("../assets/registry-26.4.json"))
            .expect("invalid embedded 26.4 registry")
    })
}
