//! Offline Atomic recipe/loot rules. A registry entry is not a world feature.
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::OnceLock,
};
pub(crate) mod armorer;
mod banner;
mod choose_instrument;
pub use banner::{BannerComponents, BannerLayer, BannerObservation, Rarity, TooltipPolicy};
pub use choose_instrument::Instrument;
mod fixed_enchant;
pub use fixed_enchant::{Component as FixedEnchantments, EnchantStorage};
mod grid;
pub use grid::{GridStack, GridTransaction};
mod loot_crate;
pub use loot_crate::LootCrate;
mod roll;
mod shulker;
pub use shulker::{
    ObservedShulkerSlot, ShulkerComponents, ShulkerContents, ShulkerLock, ShulkerObservation,
    ShulkerSlot, UnresolvedLoot,
};
mod special_blocks;
pub use special_blocks::{
    BeeStay, HeadComponents, HeadObservation, HiveObservation, ObservedHeadProfile,
    StaticHeadProfile,
};
mod strict;
#[cfg(test)]
mod tests;

const MAX_FILE: u64 = 12 * 1024 * 1024;
const MAX_DEPTH: usize = 48;
type Check<T> = Result<T, String>;
type Choices = Vec<String>;

fn require(ok: bool, what: impl FnOnce() -> String) -> Check<()> {
    if ok { Ok(()) } else { Err(what()) }
}
fn key(k: &str) -> bool {
    k.strip_prefix("minecraft:").is_some_and(|s| {
        !s.is_empty()
            && s.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_./-".contains(&c))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatuePose {
    Standing,
    Sitting,
    Running,
    Star,
}

fn statue_key(id: &str) -> bool {
    id.strip_prefix("minecraft:").is_some_and(|k| {
        matches!(
            k.strip_prefix("waxed_").unwrap_or(k),
            "copper_golem_statue"
                | "exposed_copper_golem_statue"
                | "weathered_copper_golem_statue"
                | "oxidized_copper_golem_statue"
        )
    })
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Product {
    pub item: String,
    pub count: u16,
    #[serde(skip)]
    pub potion: Option<String>,
    #[serde(skip)]
    pub remaining_fraction: Option<f64>,
    #[serde(skip)]
    pub ominous_amplifier: Option<u8>,
    #[serde(skip)]
    pub custom_name: Option<String>,
    #[serde(skip)]
    pub copper_pose: Option<StatuePose>,
    #[serde(skip)]
    pub pot_decorations: Option<[String; 4]>,
    #[serde(skip)]
    pub banner: Option<BannerComponents>,
    #[serde(skip)]
    pub shulker: Option<ShulkerComponents>,
    #[serde(skip)]
    pub hive: Option<Vec<BeeStay>>,
    #[serde(skip)]
    pub honey_level: Option<u8>,
    #[serde(skip)]
    pub head: Option<HeadComponents>,
    #[serde(skip)]
    pub enchantments: Option<FixedEnchantments>,
    #[serde(skip)]
    pub instrument: Option<Instrument>,
}
impl Product {
    fn one(k: &str) -> Self {
        Self {
            item: k.into(),
            count: 1,
            potion: None,
            remaining_fraction: None,
            ominous_amplifier: None,
            custom_name: None,
            copper_pose: None,
            pot_decorations: None,
            banner: None,
            shulker: None,
            hive: None,
            honey_level: None,
            head: None,
            enchantments: None,
            instrument: None,
        }
    }
    fn has_other_metadata(&self) -> bool {
        self.potion.is_some()
            || self.remaining_fraction.is_some()
            || self.ominous_amplifier.is_some()
            || self.custom_name.is_some()
            || self.copper_pose.is_some()
            || self.pot_decorations.is_some()
            || self.banner.is_some()
            || self.shulker.is_some()
            || self.hive.is_some()
            || self.honey_level.is_some()
            || self.head.is_some()
            || self.enchantments.is_some()
    }
    pub(crate) fn is_plain(&self) -> bool {
        !self.has_other_metadata() && self.instrument.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RecipeKind {
    Shaped,
    Shapeless,
    Processing,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Station {
    HandOrWorkbench,
    Workbench,
    Smelting,
    Blasting,
    Smoking,
    CampfireCooking,
    Stonecutting,
}

/// A processor is not interchangeable with another by recipe ID alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingStation {
    Furnace,
    BlastFurnace,
    Smoker,
    Campfire,
    Stonecutter,
}

impl From<ProcessingStation> for Station {
    fn from(public: ProcessingStation) -> Self {
        match public {
            ProcessingStation::Furnace => Self::Smelting,
            ProcessingStation::BlastFurnace => Self::Blasting,
            ProcessingStation::Smoker => Self::Smoking,
            ProcessingStation::Campfire => Self::CampfireCooking,
            ProcessingStation::Stonecutter => Self::Stonecutting,
        }
    }
}

/// Remainder of this particular recipe input, not a bucket from fuel or food.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProcessingRemainder<'rules> {
    Unknown,
    None,
    Item(&'rules Product),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcessingPlan<'rules> {
    pub output: &'rules Product,
    /// None means an untimed station. Fuel multipliers are separate.
    pub recipe_ticks: Option<u32>,
    pub experience: Option<f64>,
    pub remainder: ProcessingRemainder<'rules>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    kind: RecipeKind,
    station: Station,
    result: Product,
    shape: Option<Vec<Vec<Option<Choices>>>>,
    mirror: Option<bool>,
    ingredients: Option<Vec<Choices>>,
    ingredient: Option<Choices>,
    ticks: Option<u32>,
    experience: Option<f64>,
    category: Option<String>,
    group: Option<String>,
    show_notification: Option<bool>,
    remainders: Option<BTreeMap<String, Product>>,
}
impl Recipe {
    fn parts(&self) -> Vec<&Choices> {
        match self.kind {
            RecipeKind::Shaped => self
                .shape
                .iter()
                .flatten()
                .flatten()
                .filter_map(Option::as_ref)
                .collect(),
            RecipeKind::Shapeless => self.ingredients.iter().flatten().collect(),
            RecipeKind::Processing => self.ingredient.iter().collect(),
        }
    }
    fn grid_allowed(&self, bench: bool) -> bool {
        self.station == Station::HandOrWorkbench || self.station == Station::Workbench && bench
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextKind {
    Block,
    Entity,
    Fishing,
    Container,
}

/// Deliberately distinguish no ride from a caller that omitted the fact. A
/// wholly or partially unknown entity is not a predicate result to invert.
#[derive(Clone, Debug, Default)]
pub enum Vehicle {
    #[default]
    Unknown,
    OnFoot,
    Riding {
        kind: String,
        tags: BTreeSet<String>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fleece {
    White,
    Orange,
    Magenta,
    LightBlue,
    Yellow,
    Lime,
    Pink,
    Gray,
    LightGray,
    Cyan,
    Purple,
    Blue,
    Brown,
    Green,
    Red,
    Black,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SheepState {
    pub color: Fleece,
    pub sheared: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum FrogVariant {
    #[serde(rename = "minecraft:warm")]
    Warm,
    #[serde(rename = "minecraft:cold")]
    Cold,
    #[serde(rename = "minecraft:temperate")]
    Temperate,
}

#[derive(Clone, Debug, Default)]
pub enum DamageActor {
    #[default]
    Unknown,
    Absent,
    Present(Actor),
}

#[derive(Clone, Debug, Default)]
pub struct DamageState {
    pub tags: Option<BTreeSet<String>>,
    pub direct: DamageActor,
    pub source: DamageActor,
}

#[derive(Clone, Debug, Default)]
pub struct Actor {
    pub kind: String,
    /// A caller must supply relevant attributes explicitly; absent flags do not match.
    pub flags: BTreeMap<String, bool>,
    pub tags: BTreeSet<String>,
    pub mainhand: Option<String>,
    pub enchantments: BTreeMap<String, u8>,
    pub vehicle: Vehicle,
    pub raid_captain: Option<bool>,
    pub sheep: Option<SheepState>,
    pub frog: Option<FrogVariant>,
    pub cube_size: Option<u16>,
}
/// No structural equivalence with a full chat component is implied. A caller
/// must explicitly identify an absent name or supply a plain display literal.
#[derive(Clone, Debug, Default)]
pub enum BlockName {
    #[default]
    Unobserved,
    Absent,
    Literal(String),
    Rich,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlantHalf {
    Upper,
    Lower,
}

#[derive(Clone, Debug)]
pub enum Neighbor {
    Air,
    Block {
        kind: String,
        half: Option<PlantHalf>,
    },
}

#[derive(Clone, Debug)]
pub struct LootContext {
    pub kind: ContextKind,
    pub block: Option<String>,
    pub state: BTreeMap<String, String>,
    pub tool: Option<String>,
    pub enchantments: BTreeMap<String, u8>,
    pub luck: f64,
    pub explosion_radius: Option<f64>,
    pub killed_by_player: Option<bool>,
    pub open_water: Option<bool>,
    pub biome: Option<String>,
    pub actors: BTreeMap<String, Actor>,
    pub damage: Option<DamageState>,
    pub block_name: BlockName,
    pub absent_actors: BTreeSet<String>,
    pub neighbors_y: BTreeMap<i8, Neighbor>,
    /// Four independently observed components, including explicit bricks.
    pub pot_parts: Option<[String; 4]>,
    pub banner: Option<BannerObservation>,
    pub shulker: Option<ShulkerObservation>,
    pub hive: Option<HiveObservation>,
    pub head: Option<HeadObservation>,
}
impl LootContext {
    pub fn empty(kind: ContextKind) -> Self {
        Self {
            kind,
            block: None,
            state: BTreeMap::new(),
            tool: None,
            enchantments: BTreeMap::new(),
            luck: 0.,
            explosion_radius: None,
            killed_by_player: None,
            open_water: None,
            biome: None,
            actors: BTreeMap::new(),
            damage: None,
            block_name: BlockName::Unobserved,
            absent_actors: BTreeSet::new(),
            neighbors_y: BTreeMap::new(),
            pot_parts: None,
            banner: None,
            shulker: None,
            hive: None,
            head: None,
        }
    }
    pub fn block(k: &str) -> Self {
        Self {
            block: Some(k.into()),
            ..Self::empty(ContextKind::Block)
        }
    }
    fn level(&self, k: &str) -> u32 {
        self.enchantments.get(k).copied().unwrap_or(0).into()
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Number {
    Constant {
        value: f64,
    },
    Uniform {
        min: Box<Self>,
        max: Box<Self>,
    },
    Binomial {
        trials: Box<Self>,
        probability: Box<Self>,
    },
}
impl Number {
    fn value(&self, rng: &mut Random, whole: bool) -> Check<f64> {
        match self {
            Self::Constant { value } => Ok(if whole { value.floor() } else { *value }),
            Self::Uniform { min, max } => {
                let a = min.value(rng, whole)?;
                let b = max.value(rng, whole)?;
                require(a <= b && (b - a) <= 200000., || {
                    "invalid number interval".into()
                })?;
                Ok(if whole {
                    a + rng.below((b - a) as u64 + 1) as f64
                } else {
                    a + (b - a) * rng.unit()
                })
            }
            Self::Binomial {
                trials,
                probability,
            } => {
                let n = trials.value(rng, true)?;
                let p = probability.value(rng, false)?;
                require(
                    (0. ..=4096.).contains(&n) && (0. ..=1.).contains(&p),
                    || "invalid binomial".into(),
                )?;
                Ok((0..n as u32).filter(|_| rng.unit() < p).count() as f64)
            }
        }
    }
    fn literal_or_uniform_integer(&self) -> bool {
        match self {
            Self::Constant { value } => value.fract() == 0.,
            Self::Uniform { min, max } => {
                min.literal_or_uniform_integer() && max.literal_or_uniform_integer()
            }
            Self::Binomial { .. } => false,
        }
    }
    fn bounds(&self, depth: usize) -> Check<(f64, f64)> {
        require(depth < MAX_DEPTH, || "number expression too deep".into())?;
        match self {
            Self::Constant { value } => {
                require((-65535. ..=65535.).contains(value), || {
                    "number out of bounds".into()
                })?;
                Ok((*value, *value))
            }
            Self::Uniform { min, max } => {
                let a = min.bounds(depth + 1)?;
                let b = max.bounds(depth + 1)?;
                require(a.1 <= b.0, || {
                    "inverted or overlapping uniform bounds".into()
                })?;
                Ok((a.0, b.1))
            }
            Self::Binomial {
                trials,
                probability,
            } => {
                let n = trials.bounds(depth + 1)?;
                let p = probability.bounds(depth + 1)?;
                require(n.0 >= 0. && n.1 <= 4096. && p.0 >= 0. && p.1 <= 1., || {
                    "invalid binomial bounds".into()
                })?;
                Ok((0., n.1))
            }
        }
    }
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bounds {
    min: Option<f64>,
    max: Option<f64>,
}
impl Bounds {
    fn ok(&self) -> bool {
        self.min.unwrap_or(-65535.) <= self.max.unwrap_or(65535.)
    }
    fn includes(&self, n: f64) -> bool {
        self.min.is_none_or(|x| n >= x) && self.max.is_none_or(|x| n <= x)
    }
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnchantmentTest {
    names: Choices,
    levels: Bounds,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolTest {
    items: Option<Choices>,
    count: Option<Bounds>,
    enchantments: Option<Vec<EnchantmentTest>>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DamageActorTest {
    types: Choices,
    frog_variant: Option<FrogVariant>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Condition {
    AllOf {
        terms: Vec<Self>,
    },
    AnyOf {
        terms: Vec<Self>,
    },
    Inverted {
        term: Box<Self>,
    },
    SurvivesExplosion,
    KilledByPlayer,
    RandomChance {
        chance: Number,
    },
    RandomChanceWithEnchantedBonus {
        enchantment: String,
        unenchanted: f64,
        base: f64,
        increment: f64,
    },
    MatchTool {
        test: ToolTest,
    },
    MatchBlock {
        blocks: Choices,
        state: BTreeMap<String, String>,
    },
    TableBonus {
        enchantment: String,
        chances: Vec<f64>,
    },
    OpenWater {
        required: bool,
    },
    EntityFlags {
        role: String,
        flags: BTreeMap<String, bool>,
    },
    Mainhand {
        role: String,
        test: ToolTest,
    },
    EntityType {
        role: String,
        types: Choices,
    },
    VehicleType {
        role: String,
        types: Choices,
    },
    KnownBaby {
        role: String,
        required: bool,
    },
    RaidCaptain {
        role: String,
        required: bool,
    },
    SheepState {
        role: String,
        color: Fleece,
        sheared: bool,
    },
    CubeSize {
        role: String,
        bounds: Bounds,
    },
    DamageSource {
        tags: BTreeMap<String, bool>,
        direct: Option<DamageActorTest>,
        source: Option<DamageActorTest>,
    },
    ObservedActorExists {
        role: String,
    },
    VerticalPlantHalf {
        offset: i8,
        block: String,
        half: PlantHalf,
    },
    Biome {
        biomes: Choices,
    },
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Bonus {
    OreDrops,
    UniformBonusCount,
    BinomialWithBonusCount,
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    SetCount {
        count: Number,
        add: bool,
        conditions: Vec<Condition>,
    },
    LimitCount {
        bounds: Bounds,
        conditions: Vec<Condition>,
    },
    ApplyBonus {
        enchantment: String,
        formula: Bonus,
        multiplier: Option<u32>,
        extra: Option<u32>,
        probability: Option<f64>,
        conditions: Vec<Condition>,
    },
    EnchantedCountIncrease {
        count: Number,
        enchantment: String,
        limit: u16,
        conditions: Vec<Condition>,
    },
    ExplosionDecay {
        conditions: Vec<Condition>,
    },
    FurnaceSmelt {
        conditions: Vec<Condition>,
    },
    SetPotion {
        potion: String,
        conditions: Vec<Condition>,
    },
    CopyPotDecorations {
        conditions: Vec<Condition>,
    },
    CopyStatuePose {
        block: String,
        conditions: Vec<Condition>,
    },
    CopyHoneyLevel {
        block: String,
        conditions: Vec<Condition>,
    },
    CopyHive {
        conditions: Vec<Condition>,
    },
    CopyHead {
        conditions: Vec<Condition>,
    },
    CopyShulker {
        conditions: Vec<Condition>,
    },
    CopyBanner {
        conditions: Vec<Condition>,
    },
    CopyBlockName {
        conditions: Vec<Condition>,
    },
    SetOminousBottleAmplifier {
        amplifier: Number,
        conditions: Vec<Condition>,
    },
    SetFixedEnchantments {
        levels: fixed_enchant::Levels,
        add: bool,
        conditions: Vec<Condition>,
    },
    SelectInstrument {
        options: Choices,
        conditions: Vec<Condition>,
    },
    SetDamage {
        damage: Number,
        add: bool,
        conditions: Vec<Condition>,
    },
}
impl Action {
    fn when(&self) -> &[Condition] {
        match self {
            Self::SetCount { conditions, .. }
            | Self::LimitCount { conditions, .. }
            | Self::ApplyBonus { conditions, .. }
            | Self::EnchantedCountIncrease { conditions, .. }
            | Self::ExplosionDecay { conditions }
            | Self::FurnaceSmelt { conditions }
            | Self::SetPotion { conditions, .. }
            | Self::CopyBlockName { conditions }
            | Self::CopyBanner { conditions }
            | Self::CopyShulker { conditions }
            | Self::CopyHive { conditions }
            | Self::CopyHoneyLevel { conditions, .. }
            | Self::CopyHead { conditions }
            | Self::CopyPotDecorations { conditions }
            | Self::CopyStatuePose { conditions, .. }
            | Self::SetOminousBottleAmplifier { conditions, .. }
            | Self::SetFixedEnchantments { conditions, .. }
            | Self::SelectInstrument { conditions, .. }
            | Self::SetDamage { conditions, .. } => conditions,
        }
    }
}
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum EntryKind {
    Item,
    Table,
    Empty,
    Tag,
    Alternatives,
    Group,
    Sequence,
    Sherds,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    kind: EntryKind,
    conditions: Vec<Condition>,
    functions: Vec<Action>,
    weight: Option<u32>,
    quality: Option<i32>,
    item: Option<String>,
    table: Option<String>,
    tag: Option<String>,
    expand: Option<bool>,
    children: Option<Vec<Entry>>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pool {
    rolls: Number,
    bonus_rolls: Number,
    conditions: Vec<Condition>,
    functions: Vec<Action>,
    entries: Vec<Entry>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    context: ContextKind,
    pools: Vec<Pool>,
    functions: Vec<Action>,
    random_sequence: Option<String>,
}

fn shared_static_fish(parent: ContextKind, name: &str, child: &Table) -> bool {
    if parent != ContextKind::Entity
        || name != "minecraft:gameplay/fishing/fish"
        || child.context != ContextKind::Fishing
        || !child.functions.is_empty()
    {
        return false;
    }
    let [pool] = child.pools.as_slice() else {
        return false;
    };
    matches!(pool.rolls, Number::Constant { value: 1. })
        && matches!(pool.bonus_rolls, Number::Constant { value: 0. })
        && pool.conditions.is_empty()
        && pool.functions.is_empty()
        && !pool.entries.is_empty()
        && pool.entries.iter().all(|e| {
            e.kind == EntryKind::Item
                && e.quality == Some(0)
                && e.conditions.is_empty()
                && e.functions.is_empty()
        })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleSet {
    schema: u8,
    target: String,
    provenance: String,
    items: Vec<String>,
    item_tags: BTreeMap<String, Choices>,
    enchantment_tags: BTreeMap<String, Choices>,
    #[serde(default)]
    enchantment_limits: fixed_enchant::Definitions,
    #[serde(default)]
    instrument_ids: Choices,
    recipes: BTreeMap<String, Recipe>,
    #[serde(skip)]
    occupancy_index: OnceLock<[Vec<String>; 10]>,
    loot: BTreeMap<String, Table>,
}
impl RuleSet {
    pub fn parse(b: &[u8]) -> Check<Self> {
        Self::parse_target(b, "26.3")
    }
    fn parse_target(b: &[u8], target: &str) -> Check<Self> {
        require(b.len() as u64 <= MAX_FILE, || "rule file too large".into())?;
        let strict::Strict(raw) =
            serde_json::from_slice(b).map_err(|e| format!("Invalid rules: {e}"))?;
        let rules: Self = serde_json::from_value(raw).map_err(|e| format!("Invalid rules: {e}"))?;
        rules.validate(target)?;
        Ok(rules)
    }
    pub fn load_path(path: &Path) -> Check<Self> {
        let bytes = crate::read_existing_save(path, MAX_FILE)
            .map_err(|e| e.to_string())?
            .ok_or("No local rules-26.3.json file")?;
        Self::parse(&bytes)
    }
    pub fn embedded() -> &'static Self {
        static RULES: OnceLock<RuleSet> = OnceLock::new();
        RULES.get_or_init(|| {
            Self::parse(include_bytes!("../../assets/rules-practice-26.3.json"))
                .expect("checked embedded rules")
        })
    }
    pub(crate) fn embedded_gate() -> &'static Self {
        static RULES: OnceLock<RuleSet> = OnceLock::new();
        RULES.get_or_init(|| {
            Self::parse(include_bytes!("../../assets/gate-practice-26.3.json"))
                .expect("checked gated Atomic practice rules")
        })
    }

    /// Historical 26.3 comparator; ordinary mining dispatches to the 26.4 program.
    #[cfg(test)]
    pub(crate) fn embedded_normal_survival() -> &'static Self {
        static RULES: OnceLock<RuleSet> = OnceLock::new();
        RULES.get_or_init(|| {
            Self::parse(include_bytes!(
                "../../assets/normal-survival-slabs-26.3.json"
            ))
            .expect("checked ordinary Survival recipes and slab loot")
        })
    }

    /// One shared transactional engine; the 26.3 teaching rule files stay version-gated.
    pub fn recipes264() -> &'static Self {
        static RULES: OnceLock<RuleSet> = OnceLock::new();
        RULES.get_or_init(|| Self::parse_target(include_bytes!("../../assets/recipe-rules-26.4.json"), "26.4")
            .expect("pinned cross-checked 26.4 recipes"))
    }
    pub(crate) fn embedded_minerals() -> &'static Self {
        static RULES: OnceLock<RuleSet> = OnceLock::new();
        RULES.get_or_init(|| {
            Self::parse(include_bytes!("../../assets/mineral-cubes-26.3.json"))
                .expect("checked Atomic mineral cube drop rules")
        })
    }

    pub(crate) fn embedded_storage() -> &'static Self {
        static RULES: OnceLock<RuleSet> = OnceLock::new();
        RULES.get_or_init(|| {
            Self::parse(include_bytes!("../../assets/storage-practice-26.3.json"))
                .expect("checked Atomic storage rules")
        })
    }

    pub(crate) fn embedded_processing() -> &'static Self {
        static RULES: OnceLock<RuleSet> = OnceLock::new();
        RULES.get_or_init(|| {
            Self::parse(include_bytes!("../../assets/processing-practice-26.3.json"))
                .expect("checked Atomic processing rules")
        })
    }

    pub fn counts(&self) -> (usize, usize) {
        (self.recipes.len(), self.loot.len())
    }
    pub fn check_practice(&self) -> Check<()> {
        require(
            self.recipes
                .get("minecraft:stone_pickaxe")
                .is_some_and(|r| {
                    r.kind == RecipeKind::Shaped
                        && r.result.item == "minecraft:stone_pickaxe"
                        && r.result.count == 1
                        && r.remainders.as_ref().is_some_and(|x| x.is_empty())
                }),
            || "missing supported stone-pickaxe recipe".into(),
        )?;
        for (block, id) in [("coal_ore", "coal"), ("iron_ore", "raw_iron")] {
            let k = format!("minecraft:{block}");
            let table = format!("minecraft:blocks/{block}");
            let expected = format!("minecraft:{id}");
            for seed in 0..16 {
                let items = self.roll(&table, &LootContext::block(&k), seed)?;
                require(
                    items.len() == 1 && items[0].item == expected && items[0].count == 1,
                    || format!("local table {table} does not match the scenario"),
                )?;
            }
        }
        Ok(())
    }
    fn validate(&self, target: &str) -> Check<()> {
        require(self.target == target && self.schema == 1, || {
            "unsupported rule schema or target version".into()
        })?;
        require(
            !self.provenance.is_empty() && self.provenance.len() <= 256,
            || "missing rule provenance".into(),
        )?;
        let known: BTreeSet<_> = self.items.iter().map(String::as_str).collect();
        require(
            !known.is_empty() && known.len() == self.items.len() && known.iter().all(|k| key(k)),
            || "duplicate or malformed item".into(),
        )?;
        for (k, v) in &self.item_tags {
            require(
                key(k) && v.iter().all(|i| known.contains(i.as_str())),
                || format!("invalid item tag {k}"),
            )?;
        }
        for (k, v) in &self.enchantment_tags {
            require(key(k) && v.iter().all(|i| key(i)), || {
                format!("invalid enchantment tag {k}")
            })?;
        }
        require(
            fixed_enchant::valid_limits(&self.enchantment_limits),
            || "invalid declared fixed enchantment limits".into(),
        )?;
        require(
            choose_instrument::valid_declared(&self.instrument_ids),
            || "invalid declared instrument IDs".into(),
        )?;
        for (n, r) in &self.recipes {
            let valid = match r.kind {
                RecipeKind::Shaped => {
                    r.grid_allowed(true)
                        && r.shape.as_ref().is_some_and(|s| {
                            !s.is_empty()
                                && s.len() <= 3
                                && !s[0].is_empty()
                                && s[0].len() <= 3
                                && s.iter().all(|q| q.len() == s[0].len())
                        })
                        && r.mirror.is_some()
                        && r.ingredients.is_none()
                        && r.ingredient.is_none()
                }
                RecipeKind::Shapeless => {
                    r.grid_allowed(true)
                        && r.ingredients.as_ref().is_some_and(|s| s.len() <= 9)
                        && r.shape.is_none()
                        && r.ingredient.is_none()
                        && r.mirror.is_none()
                }
                RecipeKind::Processing => {
                    !r.grid_allowed(true)
                        && r.ingredient.is_some()
                        && r.ingredients.is_none()
                        && r.shape.is_none()
                        && r.mirror.is_none()
                }
            };
            require(
                key(n)
                    && valid
                    && known.contains(r.result.item.as_str())
                    && (1..=99).contains(&r.result.count),
                || format!("invalid recipe {n}"),
            )?;
            require(
                r.experience.is_none_or(|value| value >= 0.)
                    && r.ticks.is_none_or(|value| value > 0)
                    && r.category.as_ref().is_none_or(|s| s.len() <= 64)
                    && r.group.as_ref().is_none_or(|s| s.len() <= 128)
                    && (r.show_notification.is_none() || r.kind == RecipeKind::Shaped),
                || format!("invalid recipe metadata {n}"),
            )?;
            if r.kind == RecipeKind::Processing {
                if r.station == Station::Stonecutting {
                    require(r.ticks.is_none() && r.experience.is_none(), || {
                        format!("untimed recipe has cooking values {n}")
                    })?;
                } else {
                    require(
                        r.ticks.is_some_and(|t| (1..=65535).contains(&t))
                            && r.experience.is_some_and(|v| (0.0..=65535.0).contains(&v)),
                        || format!("invalid or missing cooking values {n}"),
                    )?;
                }
            }
            let parts = r.parts();
            require(!parts.is_empty(), || format!("no ingredients {n}"))?;
            for p in parts {
                self.item_refs(p, &known)?;
            }
            if let Some(remainders) = &r.remainders {
                for (k, v) in remainders {
                    require(
                        known.contains(k.as_str())
                            && known.contains(v.item.as_str())
                            && (1..=99).contains(&v.count),
                        || format!("invalid recipe remainder {k}"),
                    )?;
                }
            }
        }
        let mut done = BTreeSet::new();
        for n in self.loot.keys() {
            self.visit(n, &known, &mut BTreeSet::new(), &mut done)?;
        }
        Ok(())
    }
    fn item_refs(&self, p: &Choices, known: &BTreeSet<&str>) -> Check<()> {
        require(
            !p.is_empty()
                && p.len() <= 2048
                && p.iter().all(|n| {
                    n.strip_prefix('#').map_or_else(
                        || known.contains(n.as_str()),
                        |tag| self.item_tags.contains_key(tag),
                    )
                }),
            || format!("unknown item or item tag in {p:?}"),
        )
    }
    fn actor_role(role: &str) -> Check<()> {
        require(
            matches!(
                role,
                "this" | "attacker" | "direct_attacker" | "attacking_player"
            ),
            || format!("unsupported actor role {role}"),
        )
    }
    fn item_test_refs(&self, p: &ToolTest, known: &BTreeSet<&str>) -> Check<()> {
        if let Some(items) = &p.items {
            self.item_refs(items, known)?;
        }
        if let Some(enchantments) = &p.enchantments {
            for q in enchantments {
                require(
                    q.levels.ok()
                        && !q.names.is_empty()
                        && q.names.iter().all(|n| {
                            n.strip_prefix('#')
                                .map_or_else(|| key(n), |t| self.enchantment_tags.contains_key(t))
                        }),
                    || "unknown enchantment or tag".into(),
                )?;
            }
        }
        require(p.count.as_ref().is_none_or(Bounds::ok), || {
            "inverted tool count".into()
        })
    }
    fn check_conditions(
        &self,
        when: &[Condition],
        known: &BTreeSet<&str>,
        depth: usize,
    ) -> Check<()> {
        require(depth < MAX_DEPTH && when.len() <= 128, || {
            "condition too large".into()
        })?;
        for c in when {
            match c {
                Condition::AllOf { terms } | Condition::AnyOf { terms } => {
                    self.check_conditions(terms, known, depth + 1)?
                }
                Condition::Inverted { term } => {
                    self.check_conditions(std::slice::from_ref(term.as_ref()), known, depth + 1)?
                }
                Condition::MatchTool { test } | Condition::Mainhand { test, .. } => {
                    self.item_test_refs(test, known)?
                }
                Condition::RandomChance { chance } => {
                    let (a, b) = chance.bounds(0)?;
                    require(a >= 0. && b <= 1., || "chance outside 0..1".into())?;
                }
                Condition::TableBonus { chances, .. } => require(
                    !chances.is_empty() && chances.iter().all(|v| (0. ..=1.).contains(v)),
                    || "empty or invalid chance list".into(),
                )?,
                Condition::VehicleType { role, types } => {
                    Self::actor_role(role)?;
                    require(
                        !types.is_empty()
                            && types.len() <= 256
                            && types
                                .iter()
                                .all(|id| key(id.strip_prefix('#').unwrap_or(id))),
                        || "invalid vehicle type or tag reference".into(),
                    )?;
                }
                Condition::KnownBaby { role, .. }
                | Condition::RaidCaptain { role, .. }
                | Condition::SheepState { role, .. } => Self::actor_role(role)?,
                Condition::CubeSize { role, bounds } => {
                    Self::actor_role(role)?;
                    require(
                        bounds.ok()
                            && (bounds.min.is_some() || bounds.max.is_some())
                            && [bounds.min, bounds.max]
                                .into_iter()
                                .flatten()
                                .all(|v| (1. ..=65535.).contains(&v) && v.fract() == 0.),
                        || "invalid cube size interval".into(),
                    )?;
                }
                Condition::DamageSource {
                    tags,
                    direct,
                    source,
                } => {
                    require(
                        (!tags.is_empty() || direct.is_some() || source.is_some())
                            && tags.len() <= 128
                            && tags.keys().all(|k| key(k)),
                        || "invalid damage source conditions".into(),
                    )?;
                    for role in [direct, source].into_iter().flatten() {
                        require(
                            !role.types.is_empty()
                                && role.types.len() <= 256
                                && role
                                    .types
                                    .iter()
                                    .all(|id| key(id.strip_prefix('#').unwrap_or(id)))
                                && (role.frog_variant.is_none()
                                    || role.types.as_slice() == ["minecraft:frog"]),
                            || "invalid damage actor predicate".into(),
                        )?;
                    }
                }
                Condition::ObservedActorExists { role } => {
                    require(role == "this", || "unsupported existence role".into())?
                }
                Condition::VerticalPlantHalf {
                    offset,
                    block,
                    half,
                } => require(
                    matches!(
                        (*offset, *half),
                        (1, PlantHalf::Upper) | (-1, PlantHalf::Lower)
                    ) && matches!(
                        block.as_str(),
                        "minecraft:tall_grass" | "minecraft:large_fern"
                    ),
                    || "location condition outside audited plant half".into(),
                )?,
                _ => {}
            }
        }
        Ok(())
    }
    fn check_actions(
        &self,
        a: &[Action],
        known: &BTreeSet<&str>,
        context: ContextKind,
    ) -> Check<()> {
        require(a.len() <= 64, || "too many functions".into())?;
        for f in a {
            self.check_conditions(f.when(), known, 0)?;
            match f {
                Action::SetCount { count, .. } | Action::EnchantedCountIncrease { count, .. } => {
                    count.bounds(0)?;
                }
                Action::LimitCount { bounds, .. } => {
                    require(bounds.ok(), || "invalid count limits".into())?
                }
                Action::SetFixedEnchantments { levels, .. } => {
                    require(
                        fixed_enchant::valid_patch(levels, &self.enchantment_limits),
                        || {
                            "fixed enchantment is absent from the declared range or has an invalid level".into()
                        },
                    )?;
                }
                Action::SelectInstrument { options, .. } => require(
                    context == ContextKind::Container
                        && known.contains("minecraft:goat_horn")
                        && choose_instrument::valid_selection(options, &self.instrument_ids),
                    || "unknown instrument choice, unavailable host, or unsupported context".into(),
                )?,
                Action::SetDamage { damage, .. } => {
                    let (a, b) = damage.bounds(0)?;
                    require(a >= 0. && b <= 1., || "damage fraction out of range".into())?;
                }
                Action::ApplyBonus {
                    formula,
                    multiplier,
                    extra,
                    probability,
                    ..
                } => {
                    let valid = match formula {
                        Bonus::OreDrops => {
                            multiplier.is_none() && extra.is_none() && probability.is_none()
                        }
                        Bonus::UniformBonusCount => {
                            multiplier.is_some_and(|x| x <= 128)
                                && extra.is_none()
                                && probability.is_none()
                        }
                        Bonus::BinomialWithBonusCount => {
                            multiplier.is_none()
                                && extra.is_some_and(|x| x <= 128)
                                && probability.is_some_and(|p| (0. ..=1.).contains(&p))
                        }
                    };
                    require(valid, || "missing or invalid bonus parameters".into())?;
                }
                Action::SetOminousBottleAmplifier { amplifier, .. } => {
                    let (lo, hi) = amplifier.bounds(0)?;
                    require(
                        lo >= 0. && hi <= 4. && amplifier.literal_or_uniform_integer(),
                        || "bottle amplifier must have a proven integer 0..4 range".into(),
                    )?;
                }
                Action::CopyStatuePose { block, .. } => {
                    require(statue_key(block), || {
                        "pose copy must name an audited copper statue".into()
                    })?;
                }
                Action::CopyHoneyLevel { block, .. } => require(
                    matches!(block.as_str(), "minecraft:beehive" | "minecraft:bee_nest"),
                    || "honey level must come from an audited hive".into(),
                )?,
                Action::SetPotion { potion, .. } => {
                    require(key(potion), || "invalid potion key".into())?
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn visit<'a>(
        &'a self,
        n: &'a str,
        known: &BTreeSet<&str>,
        active: &mut BTreeSet<&'a str>,
        done: &mut BTreeSet<&'a str>,
    ) -> Check<()> {
        require(
            key(n) && active.len() < MAX_DEPTH && !active.contains(n),
            || format!("loot cycle, invalid key or excess depth: {n}"),
        )?;
        if done.contains(n) {
            return Ok(());
        }
        let t = self
            .loot
            .get(n)
            .ok_or_else(|| format!("missing table {n}"))?;
        require(
            t.random_sequence.as_ref().is_none_or(|s| key(s)) && t.pools.len() <= 128,
            || format!("table data invalid {n}"),
        )?;
        active.insert(n);
        self.check_actions(&t.functions, known, t.context)?;
        for p in &t.pools {
            let rolls = p.rolls.bounds(0)?;
            let bonus = p.bonus_rolls.bounds(0)?;
            require(
                rolls.0 >= 0.
                    && rolls.1 <= 512.
                    && bonus.0 >= 0.
                    && bonus.1 <= 64.
                    && p.entries.len() <= 256,
                || format!("pool out of bounds {n}"),
            )?;
            self.check_conditions(&p.conditions, known, 0)?;
            self.check_actions(&p.functions, known, t.context)?;
            let mut work = p
                .entries
                .iter()
                .enumerate()
                .map(|(_, e)| (0_usize, e))
                .collect::<Vec<_>>();
            while let Some((depth, e)) = work.pop() {
                require(depth < MAX_DEPTH, || "entry tree too deep".into())?;
                self.check_conditions(&e.conditions, known, 0)?;
                self.check_actions(&e.functions, known, t.context)?;
                let composite = matches!(
                    e.kind,
                    EntryKind::Alternatives | EntryKind::Group | EntryKind::Sequence
                );
                require(
                    if composite {
                        e.weight.is_none()
                            && e.quality.is_none()
                            && e.children
                                .as_ref()
                                .is_some_and(|a| !a.is_empty() && a.len() <= 256)
                            && e.functions.is_empty()
                    } else {
                        e.children.is_none()
                            && e.weight.is_some_and(|x| (1..=1_000_000).contains(&x))
                            && e.quality.is_some_and(|x| (-1000..=1000).contains(&x))
                    },
                    || format!("invalid loot entry in {n}"),
                )?;
                if e.kind == EntryKind::Sherds {
                    require(
                        n == "minecraft:blocks/decorated_pot" && t.context == ContextKind::Block,
                        || "dynamic sherds outside the decorated pot block table".into(),
                    )?;
                }
                let expects_item = e.kind == EntryKind::Item;
                let expects_table = e.kind == EntryKind::Table;
                let expects_tag = e.kind == EntryKind::Tag;
                require(
                    e.item.is_some() == expects_item
                        && e.table.is_some() == expects_table
                        && e.tag.is_some() == expects_tag
                        && e.expand.is_some() == expects_tag,
                    || format!("inconsistent loot fields in {n}"),
                )?;
                if let Some(i) = &e.item {
                    require(known.contains(i.as_str()), || {
                        format!("missing loot item {i}")
                    })?;
                }
                if let Some(tag) = &e.tag {
                    require(self.item_tags.contains_key(tag), || {
                        format!("missing loot tag {tag}")
                    })?;
                }
                if let Some(nested) = &e.table {
                    let child = self
                        .loot
                        .get(nested)
                        .ok_or_else(|| format!("missing table {nested}"))?;
                    require(
                        child.context == t.context || shared_static_fish(t.context, nested, child),
                        || format!("context conflict {n} → {nested}"),
                    )?;
                    self.visit(nested, known, active, done)?;
                }
                if let Some(kids) = &e.children {
                    work.extend(kids.iter().map(|x| (depth + 1, x)));
                }
            }
        }
        active.remove(n);
        done.insert(n);
        Ok(())
    }
    fn in_options(&self, item: &str, p: &Choices) -> bool {
        p.iter().any(|k| {
            k.strip_prefix('#').map_or_else(
                || k == item,
                |tag| {
                    self.item_tags
                        .get(tag)
                        .is_some_and(|v| v.iter().any(|n| n == item))
                },
            )
        })
    }
    /// Read a checked processing plan. Merely loading it cannot craft anything.
    pub fn processing<'rules>(
        &'rules self,
        id: &str,
        station: ProcessingStation,
        item: &str,
    ) -> Check<Option<ProcessingPlan<'rules>>> {
        let r = self
            .recipes
            .get(id)
            .ok_or_else(|| format!("unknown recipe {id}"))?;
        if r.kind != RecipeKind::Processing
            || r.station != Station::from(station)
            || !r
                .ingredient
                .as_ref()
                .is_some_and(|c| self.in_options(item, c))
        {
            return Ok(None);
        }
        let remainder = match r.remainders.as_ref() {
            None => ProcessingRemainder::Unknown,
            Some(map) => map
                .get(item)
                .map_or(ProcessingRemainder::None, ProcessingRemainder::Item),
        };
        Ok(Some(ProcessingPlan {
            output: &r.result,
            recipe_ticks: r.ticks,
            experience: r.experience,
            remainder,
        }))
    }

    pub fn matches<'a>(
        &'a self,
        id: &str,
        bench: bool,
        grid: &[[Option<&str>; 3]; 3],
    ) -> Check<Option<&'a Product>> {
        let r = self
            .recipes
            .get(id)
            .ok_or_else(|| format!("unknown recipe {id}"))?;
        if !r.grid_allowed(bench) {
            return Ok(None);
        }
        let side = if bench { 3 } else { 2 };
        if grid.iter().enumerate().any(|(y, row)| {
            row.iter()
                .enumerate()
                .any(|(x, item)| (x >= side || y >= side) && item.is_some())
        }) {
            return Ok(None);
        }
        if let Some(shape) = &r.shape {
            let (h, w) = (shape.len(), shape[0].len());
            if h > side || w > side {
                return Ok(None);
            }
            for dy in 0..=side - h {
                for dx in 0..=side - w {
                    for mirror in [false, true] {
                        if mirror && !r.mirror.unwrap_or(false) {
                            continue;
                        }
                        let ok = grid.iter().enumerate().all(|(y, row)| {
                            row.iter().enumerate().all(|(x, actual)| {
                                let expected = (x >= dx && x < dx + w && y >= dy && y < dy + h)
                                    .then(|| {
                                        let i = if mirror { w - 1 - (x - dx) } else { x - dx };
                                        shape[y - dy][i].as_ref()
                                    })
                                    .flatten();
                                match (expected, actual) {
                                    (None, None) => true,
                                    (Some(c), Some(i)) => self.in_options(i, c),
                                    _ => false,
                                }
                            })
                        });
                        if ok {
                            return Ok(Some(&r.result));
                        }
                    }
                }
            }
        } else if let Some(parts) = &r.ingredients {
            let items = grid
                .iter()
                .flatten()
                .flatten()
                .map(|i| (i.to_string(), 1))
                .collect::<Vec<_>>();
            if items.len() == parts.len() && self.plan(id, bench, &items)?.is_some() {
                return Ok(Some(&r.result));
            }
        }
        Ok(None)
    }
    pub fn remainders(&self, id: &str, used: &[String]) -> Check<Vec<Product>> {
        let r = self
            .recipes
            .get(id)
            .ok_or_else(|| format!("unknown recipe {id}"))?;
        let rem = r
            .remainders
            .as_ref()
            .ok_or("recipe remainders are not available in the reference")?;
        Ok(used.iter().filter_map(|k| rem.get(k).cloned()).collect())
    }
    pub fn plan<'a>(
        &'a self,
        id: &str,
        bench: bool,
        inventory: &[(String, u16)],
    ) -> Check<Option<(&'a Product, Vec<String>)>> {
        let r = self
            .recipes
            .get(id)
            .ok_or_else(|| format!("unknown recipe {id}"))?;
        if !r.grid_allowed(bench) {
            return Ok(None);
        }
        let parts = r.parts();
        let mut counts = BTreeMap::new();
        for (i, n) in inventory {
            let count = counts.entry(i.as_str()).or_insert(0_u16);
            *count = count.saturating_add(*n);
        }
        let candidates = parts
            .iter()
            .map(|p| {
                counts
                    .keys()
                    .copied()
                    .filter(|i| self.in_options(i, p))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let mut budget = 10000;
        fn assign<'a>(
            c: &[Vec<&'a str>],
            counts: &mut BTreeMap<&'a str, u16>,
            out: &mut Vec<String>,
            budget: &mut u32,
        ) -> bool {
            if c.is_empty() {
                return true;
            }
            if *budget == 0 {
                return false;
            }
            *budget -= 1;
            for name in &c[0] {
                let n = counts[name];
                if n == 0 {
                    continue;
                }
                counts.insert(name, n - 1);
                out.push((*name).into());
                if assign(&c[1..], counts, out, budget) {
                    return true;
                }
                out.pop();
                counts.insert(name, n);
            }
            false
        }
        let mut consumed = Vec::new();
        let ok = assign(&candidates, &mut counts, &mut consumed, &mut budget);
        require(budget > 0 || ok, || {
            "ingredient planning limit reached".into()
        })?;
        Ok(ok.then_some((&r.result, consumed)))
    }
}

/// Stable test/replay seed for Atomic, not a promise of Java RNG compatibility.
struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        let limit = u64::MAX - u64::MAX % n;
        loop {
            let v = self.next();
            if v < limit {
                return v % n;
            }
        }
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1_u64 << 53) as f64
    }
}

#[cfg(test)]
mod instrument_rule_tests;

#[cfg(test)]
mod recipes264_tests;
