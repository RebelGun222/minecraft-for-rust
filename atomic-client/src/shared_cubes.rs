//! Verified static data for the first shared cube. No actions, assets or world shortcuts.
use crate::{bulk_catalog::strict_value, geometry::Aabb};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

const TARGET: &str = "26.3";
const SCHEMA: &str = "atomic-shared-cubes-v1";
const MODEL: &str = "atomic:model/full_cube";
const COLORS: [&str; 16] = [
    "black",
    "blue",
    "brown",
    "cyan",
    "gray",
    "green",
    "light_blue",
    "light_gray",
    "lime",
    "magenta",
    "orange",
    "pink",
    "purple",
    "red",
    "white",
    "yellow",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Channel {
    Visual,
    Collision,
    Selection,
    Occlusion,
    Interaction,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Face {
    PositiveX,
    NegativeX,
    PositiveY,
    NegativeY,
    PositiveZ,
    NegativeZ,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Family {
    Concrete,
    Terracotta,
}
impl Family {
    fn name(self) -> &'static str {
        match self {
            Self::Concrete => "concrete",
            Self::Terracotta => "terracotta",
        }
    }
    fn physical(self) -> (f32, f32) {
        match self {
            Self::Concrete => (1.8, 1.8),
            Self::Terracotta => (1.25, 4.2),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MinimumTool {
    Wood,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CubeEntry {
    #[serde(skip)]
    state264: OnceLock<u16>,
    block_key: String,
    java_key: String,
    item_key: String,
    texture: String,
    family: Family,
    hardness: f32,
    blast_resistance: f32,
    minimum_tool: MinimumTool,
    stack: u16,
    blocked_light: u8,
    emitted_light: u8,
    // Required null: this is not an authoritative Java timing rule.
    break_ticks: serde_json::Value,
}
impl CubeEntry {
    fn validate(&self) -> Result<(), String> {
        let local = self
            .block_key
            .strip_prefix("atomic:")
            .ok_or("Invalid Atomic cube ID")?;
        let family = self.family.name();
        let same_family = self.family == Family::Terracotta && local == "terracotta"
            || local
                .strip_suffix(family)
                .and_then(|part| part.strip_suffix('_'))
                .is_some_and(|color| COLORS.contains(&color));
        if !same_family
            || self.java_key != format!("minecraft:{local}")
            || self.item_key != self.block_key
            || self.texture != format!("block/{local}.png")
        {
            return Err("Invalid shared-cube block, texture, state or item binding".into());
        }
        if (self.hardness, self.blast_resistance) != self.family.physical()
            || self.stack != 64
            || self.blocked_light != 15
            || self.emitted_light != 0
            || !self.break_ticks.is_null()
        {
            return Err("Unreviewed shared-cube facts".into());
        }
        Ok(())
    }
    pub fn atomic_key(&self) -> &str {
        &self.block_key
    }
    pub fn java_key(&self) -> &str {
        &self.java_key
    }
    pub fn drop_item(&self) -> &str {
        &self.item_key
    }
    pub fn model_key(&self) -> &'static str {
        MODEL
    }
    pub fn family_name(&self) -> &'static str {
        self.family.name()
    }
    pub fn texture(&self, _: Face) -> &str {
        &self.texture
    }
    pub fn bounds(&self, channel: Channel) -> Option<Aabb> {
        match channel {
            Channel::Visual => Some(Aabb::FULL), // our render mesh, not a camera/visibility box
            _ => {
                let physical=match channel {Channel::Collision=>crate::shapes264::Channel::Collision,
                    Channel::Selection=>crate::shapes264::Channel::Outline,Channel::Occlusion=>crate::shapes264::Channel::Occlusion,
                    Channel::Interaction=>crate::shapes264::Channel::Interaction,_=>unreachable!()};
                let id=*self.state264.get_or_init(||crate::registry264::registry().default_state(&self.java_key).expect("reviewed shared cube"));
                crate::shapes264::shapes().single(id,physical)
            }
        }
    }
    pub fn stack_capacity(&self) -> u16 {
        self.stack
    }
    pub fn hardness(&self) -> f32 {
        self.hardness
    }
    pub fn blast_resistance(&self) -> f32 {
        self.blast_resistance
    }
    pub fn minimum_tool(&self) -> MinimumTool {
        self.minimum_tool
    }
    pub fn light_block(&self) -> u8 {
        self.blocked_light
    }
    pub fn emitted_light(&self) -> u8 {
        self.emitted_light
    }
    pub fn break_ticks(&self) -> Option<u16> {
        None
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema: String,
    target: String,
    model: String,
    blocks: Vec<CubeEntry>,
}

#[derive(Debug)]
pub struct CubeRegistry {
    rows: BTreeMap<String, CubeEntry>,
    by_java: BTreeMap<String, String>,
}
impl CubeRegistry {
    pub fn parse(raw: &[u8]) -> Result<Self, String> {
        if raw.len() > 64 * 1024 {
            return Err("Shared cube facts exceed the size bound".into());
        }
        let doc = strict_value(raw).map_err(|_| "Invalid or duplicate shared cube JSON")?;
        let doc: Document =
            serde_json::from_value(doc).map_err(|_| "Invalid shared cube fields")?;
        if doc.schema != SCHEMA
            || doc.target != TARGET
            || doc.model != MODEL
            || doc.blocks.len() != 33
        {
            return Err("Unverified shared cube scope".into());
        }
        let mut rows = BTreeMap::new();
        let mut by_java = BTreeMap::new();
        let mut concrete = 0;
        for row in doc.blocks {
            row.validate()?;
            concrete += usize::from(row.family == Family::Concrete);
            if by_java
                .insert(row.java_key.clone(), row.block_key.clone())
                .is_some()
                || rows.insert(row.block_key.clone(), row).is_some()
            {
                return Err("Duplicate block, state or item identity".into());
            }
        }
        if concrete != 16 || rows.len() - concrete != 17 {
            return Err("Incomplete shared cube family".into());
        }
        Ok(Self { rows, by_java })
    }
    pub fn embedded() -> &'static Self {
        static REGISTRY: OnceLock<CubeRegistry> = OnceLock::new();
        REGISTRY.get_or_init(|| {
            Self::parse(include_bytes!("../assets/shared-cubes-26.3.json"))
                .expect("pinned Atomic shared cube facts")
        })
    }
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    pub fn model_count(&self) -> usize {
        1
    }
    pub fn by_atomic(&self, key: &str) -> Option<&CubeEntry> {
        self.rows.get(key)
    }
    pub fn by_java(&self, state: &str) -> Option<&CubeEntry> {
        self.rows.get(self.by_java.get(state)?)
    }
    pub fn entries(&self) -> impl Iterator<Item = &CubeEntry> {
        self.rows.values()
    }
}
