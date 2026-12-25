//! Thermal transactions adapted from VoxelCraft (MIT, Brendan Hallas).
//! See third_party/voxel-furnace/{README.md,LICENSE-MIT} for source and scope.
use crate::{
    registry264::registry,
    rules::{ProcessingRemainder, ProcessingStation, RuleSet},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Station {
    Furnace,
    BlastFurnace,
    Smoker,
}
impl Station {
    const ALL: [Self; 3] = [Self::Furnace, Self::BlastFurnace, Self::Smoker];
    fn kind(self) -> &'static str {
        match self {
            Self::Furnace => "smelting",
            Self::BlastFurnace => "blasting",
            Self::Smoker => "smoking",
        }
    }
    fn rule(self) -> ProcessingStation {
        match self {
            Self::Furnace => ProcessingStation::Furnace,
            Self::BlastFurnace => ProcessingStation::BlastFurnace,
            Self::Smoker => ProcessingStation::Smoker,
        }
    }
    fn fast(self) -> usize {
        usize::from(self != Self::Furnace)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Input,
    Fuel,
    Output,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stack {
    pub item: String,
    pub count: u16,
    pub wear: u16,
}
impl Stack {
    fn plain(item: &str, count: u16) -> Self {
        Self {
            item: item.into(),
            count,
            wear: 0,
        }
    }
    fn same(&self, other: &Self) -> bool {
        self.item == other.item && self.wear == other.wear
    }
    fn limit(&self) -> Result<u16, String> {
        let item = registry()
            .item(&self.item)
            .ok_or_else(|| format!("unknown item {}", self.item))?;
        if self.item == "minecraft:air"
            || (item.max_damage == 0 && self.wear != 0)
            || (item.max_damage > 0 && self.wear >= item.max_damage)
        {
            return Err(format!("invalid stack {}", self.item));
        }
        Ok(u16::from(item.stack_size))
    }
    fn valid(&self) -> bool {
        self.limit()
            .is_ok_and(|n| self.count > 0 && self.count <= n)
    }
}

#[derive(Deserialize)]
struct FuelTable {
    version: String,
    fuels: BTreeMap<String, [u32; 4]>,
}
fn fuels() -> &'static BTreeMap<String, [u32; 4]> {
    static DATA: OnceLock<FuelTable> = OnceLock::new();
    &DATA
        .get_or_init(|| {
            let t: FuelTable = serde_json::from_slice(include_bytes!("../assets/fuels-26.4.json"))
                .expect("pinned fuel facts");
            assert_eq!((t.version.as_str(), t.fuels.len()), ("26.4", 347));
            assert!(t.fuels.iter().all(|(k, f)| registry().item(k).is_some()
                && f[0] > 0
                && f[1] > 0
                && f[2..] == [1, 2]));
            t
        })
        .fuels
}
/// Base burn duration and speed in the actual station context.
pub fn fuel(station: Station, key: &str) -> Option<(u32, u32)> {
    let a = fuels().get(key)?;
    let i = station.fast();
    Some((a[i], a[i + 2]))
}

#[derive(Clone, Debug)]
struct Plan {
    id: String,
    output: Stack,
    ticks: u32,
}
#[derive(Deserialize)]
struct Index {
    version: String,
    all: BTreeMap<String, String>,
}
struct Plans {
    by_input: BTreeMap<Station, BTreeMap<String, Plan>>,
    xp: BTreeMap<(Station, String), f32>,
}
fn plans() -> &'static Plans {
    static DATA: OnceLock<Plans> = OnceLock::new();
    DATA.get_or_init(|| {
        // The coverage/index only enumerates IDs; all actual plans are resolved using RuleSet.
        let index: Index =
            serde_json::from_slice(include_bytes!("../assets/recipe-index-26.4.json"))
                .expect("pinned index");
        assert_eq!(index.version, "26.4");
        let mut data = Plans {
            by_input: BTreeMap::new(),
            xp: BTreeMap::new(),
        };
        for (station, expected) in Station::ALL.into_iter().zip([73, 25, 9]) {
            let mut ids = 0;
            for (id, kind) in &index.all {
                if kind != station.kind() {
                    continue;
                }
                let mut matches = 0;
                for item in registry().item_keys() {
                    let Some(p) = RuleSet::recipes264()
                        .processing(id, station.rule(), item)
                        .expect("checked recipe ID")
                    else {
                        continue;
                    };
                    let result = Stack::plain(&p.output.item, p.output.count);
                    assert!(p.output.is_plain() && result.valid());
                    assert!(
                        matches!(
                            p.remainder,
                            ProcessingRemainder::Unknown | ProcessingRemainder::None
                        ) && registry().item(item).unwrap().crafting_remainder.is_none()
                    );
                    let ticks = p.recipe_ticks.expect("thermal time");
                    let xp = p.experience.expect("thermal XP") as f32;
                    assert!(ticks > 0 && xp.is_finite() && xp >= 0.);
                    let plan = Plan {
                        id: id.clone(),
                        output: result,
                        ticks,
                    };
                    assert!(
                        data.by_input
                            .entry(station)
                            .or_default()
                            .insert(item.to_owned(), plan)
                            .is_none(),
                        "ambiguous thermal recipe"
                    );
                    matches += 1;
                    data.xp.insert((station, id.clone()), xp);
                }
                assert!(matches > 0, "no thermal inputs for {id}");
                ids += 1;
            }
            assert_eq!(ids, expected);
        }
        data
    })
}
fn plan(station: Station, key: &str) -> Option<&'static Plan> {
    plans().by_input.get(&station)?.get(key)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Used {
    recipe: String,
    count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thermal {
    version: String,
    station: Station,
    input: Option<Stack>,
    fuel: Option<Stack>,
    output: Option<Stack>,
    lit: u32,
    lit_total: u32,
    speed: u32,
    cook: u32,
    cook_total: u32,
    used: Vec<Used>,
}
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub produced: u16,
    pub dropped: Option<Stack>,
}
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Extraction {
    pub stack: Option<Stack>,
    pub xp_awards: Vec<u32>,
}
impl Thermal {
    pub fn new(station: Station) -> Self {
        Self {
            version: "26.4".into(),
            station,
            input: None,
            fuel: None,
            output: None,
            lit: 0,
            lit_total: 0,
            speed: 1,
            cook: 0,
            cook_total: 200,
            used: vec![],
        }
    }
    pub const fn station(&self) -> Station {
        self.station
    }
    pub const fn burn(&self) -> u32 {
        self.lit
    }
    pub const fn burn_total(&self) -> u32 {
        self.lit_total
    }
    pub const fn cooking(&self) -> u32 {
        self.cook
    }
    pub const fn cooking_total(&self) -> u32 {
        self.cook_total
    }
    pub const fn has_items(&self) -> bool {
        self.input.is_some() || self.fuel.is_some() || self.output.is_some()
    }
    pub fn stack(&self, slot: Slot) -> Option<&Stack> {
        match slot {
            Slot::Input => &self.input,
            Slot::Fuel => &self.fuel,
            Slot::Output => &self.output,
        }
        .as_ref()
    }
    fn stack_mut(&mut self, slot: Slot) -> &mut Option<Stack> {
        match slot {
            Slot::Input => &mut self.input,
            Slot::Fuel => &mut self.fuel,
            Slot::Output => &mut self.output,
        }
    }
    fn current(&self) -> Option<&'static Plan> {
        plan(self.station, &self.input.as_ref()?.item)
    }
    fn duration(&self, p: &Plan) -> u32 {
        p.ticks.div_ceil(self.speed).max(1)
    }
    pub fn can_input(&self, s: &Stack) -> bool {
        s.valid() && plan(self.station, &s.item).is_some()
    }
    pub fn can_fuel(&self, s: &Stack) -> bool {
        s.valid() && (fuel(self.station, &s.item).is_some() || s.item == "minecraft:bucket")
    }
    fn slot_limit(&self, slot: Slot, s: &Stack) -> Result<u16, String> {
        Ok(if slot == Slot::Fuel && s.item == "minecraft:bucket" {
            1
        } else {
            s.limit()?
        })
    }
    /// Reject invalid snapshots, rather than resetting or discarding unknown item/recipe IDs.
    pub fn valid(&self) -> Result<(), String> {
        if self.version != "26.4"
            || self.lit > self.lit_total
            || self.lit_total > 20000
            || self.lit_total > 0
                && !fuels().values().any(|f| {
                    f[self.station.fast()] == self.lit_total
                        && f[self.station.fast() + 2] == self.speed
                })
            || !matches!(self.speed, 1 | 2)
            || self.station == Station::Furnace && self.speed != 1
            || self.cook_total == 0
            || self.cook_total > 200
            || self.cook >= self.cook_total
        {
            return Err("invalid thermal version or timers".into());
        }
        if self.input.as_ref().is_some_and(|s| !self.can_input(s))
            || self.fuel.as_ref().is_some_and(|s| {
                (!self.can_fuel(s) && s.item != "minecraft:water_bucket")
                    || !s.valid()
                    || s.item == "minecraft:bucket" && s.count > 1
            })
            || self.output.as_ref().is_some_and(|s| {
                !s.valid()
                    || s.wear != 0
                    || !plans()
                        .by_input
                        .get(&self.station)
                        .is_some_and(|inputs| inputs.values().any(|p| p.output.same(s)))
            })
        {
            return Err("invalid thermal slot".into());
        }
        if let Some(p) = self.current() {
            if self.cook_total != self.duration(p) {
                return Err("invalid recipe duration".into());
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        if self.used.iter().any(|u| {
            u.count == 0
                || !seen.insert(&u.recipe)
                || !plans().xp.contains_key(&(self.station, u.recipe.clone()))
        }) {
            return Err("unknown or duplicate thermal recipe tally".into());
        }
        Ok(())
    }
    pub fn restore(json: &str) -> Result<Self, String> {
        let s: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        s.valid()?;
        Ok(s)
    }
    /// Return the number left in the caller's stack. No changes on rejection.
    pub fn insert(&mut self, slot: Slot, s: Stack) -> Result<u16, String> {
        if !s.valid() {
            return Err("invalid inserted stack".into());
        }
        let allowed = match slot {
            Slot::Input => self.can_input(&s),
            Slot::Fuel => self.can_fuel(&s),
            Slot::Output => false,
        };
        if !allowed {
            return Ok(s.count);
        }
        if self.stack(slot).is_some_and(|old| !old.same(&s)) {
            return Ok(s.count);
        }
        let space = self
            .slot_limit(slot, &s)?
            .saturating_sub(self.stack(slot).map_or(0, |x| x.count));
        let moved = space.min(s.count);
        if moved == 0 {
            return Ok(s.count);
        }
        let refill = slot == Slot::Input && self.input.is_none();
        let target = self.stack_mut(slot);
        if let Some(old) = target {
            old.count += moved
        } else {
            *target = Some(Stack {
                count: moved,
                ..s.clone()
            })
        }
        if refill {
            self.cook = 0;
            self.cook_total = self.current().map_or(200, |p| self.duration(p));
        }
        Ok(s.count - moved)
    }
    fn remove(&mut self, slot: Slot, count: u16) -> Option<Stack> {
        let target = self.stack_mut(slot);
        let s = target.as_mut()?;
        let moved = s.count.min(count);
        if moved == 0 {
            return None;
        }
        let out = Stack {
            count: moved,
            ..s.clone()
        };
        s.count -= moved;
        if s.count == 0 {
            *target = None
        }
        Some(out)
    }
    pub fn take_automation(&mut self, slot: Slot, count: u16) -> Result<Option<Stack>, String> {
        Ok(self.remove(slot, count))
    }
    /// Read and validate all content before a direct ordinary block removal.
    /// No state is mutated; the owner commits removal only after reserving
    /// the world drop and experience capacity.
    pub(crate) fn destruction_contents(&self) -> Result<Vec<Stack>, String> {
        self.valid()?;
        Ok([&self.input, &self.fuel, &self.output]
            .into_iter()
            .filter_map(|s| s.clone())
            .collect())
    }

    /// The same per-recipe rounding used by output extraction, but available
    /// even if automation already removed the output. A block removal pays
    /// the accrued tally by removing the entire owning station, not by
    /// fabricating an output extraction.
    pub(crate) fn destruction_xp(&self, mut roll: impl FnMut() -> f32) -> Result<Vec<u32>, String> {
        let mut awards = vec![];
        for u in &self.used {
            let xp = *plans()
                .xp
                .get(&(self.station, u.recipe.clone()))
                .ok_or("unknown XP recipe")?;
            let total = u.count as f32 * xp;
            let frac = total.fract();
            let n = total.floor() as u32;
            let add = if frac == 0. {
                0
            } else {
                let r = roll();
                if !r.is_finite() || !(0.0..1.0).contains(&r) {
                    return Err("invalid XP roll".into());
                }
                u32::from(r < frac)
            };
            awards.push(n.saturating_add(add));
        }
        Ok(awards)
    }

    /// A positive player extraction of output pays every accrued recipe, once.
    pub fn take(
        &mut self,
        slot: Slot,
        count: u16,
        roll: impl FnMut() -> f32,
    ) -> Result<Extraction, String> {
        let mut xp_awards = vec![];
        if slot == Slot::Output && count > 0 && self.output.is_some() {
            xp_awards = self.destruction_xp(roll)?;
            self.used.clear();
        }
        Ok(Extraction {
            stack: self.remove(slot, count),
            xp_awards,
        })
    }
    fn fits(&self, p: &Plan) -> bool {
        self.output.as_ref().map_or(true, |old| {
            old.same(&p.output) && old.count + p.output.count <= old.limit().unwrap_or(0)
        })
    }
    fn consume_fuel(&mut self) -> Option<Stack> {
        let consumed = self.remove(Slot::Fuel, 1)?;
        let remainder = registry()
            .item(&consumed.item)?
            .crafting_remainder
            .map(|k| Stack::plain(k, 1));
        if self.fuel.is_none() {
            self.fuel = remainder;
            None
        } else {
            remainder
        }
    }
    /// One authoritative world tick (20/s). No time is inferred from wall clock.
    /// The caller must spawn any returned fuel remainder in the world.
    pub fn step(&mut self) -> Result<Step, String> {
        if self.used.iter().any(|u| u.count == u32::MAX) {
            return Err("thermal tally overflow; extract accrued output XP first".into());
        }
        let mut event = Step::default();
        self.lit = self.lit.saturating_sub(1);
        let mut lit = self.lit > 0;
        if lit || self.fuel.is_some() && self.input.is_some() {
            if let Some(p) = self.current() {
                if !self.fits(p) {
                    self.cook = 0;
                    return Ok(event);
                }
                if !lit {
                    let (burn, speed) = self
                        .fuel
                        .as_ref()
                        .and_then(|f| fuel(self.station, &f.item))
                        .unwrap_or((0, 1));
                    self.lit = burn;
                    self.lit_total = burn;
                    self.speed = speed;
                    let old = self.cook_total;
                    let duration = self.duration(p);
                    if old > 0 {
                        self.cook = (u64::from(self.cook) * u64::from(duration))
                            .div_ceil(u64::from(old)) as u32;
                    }
                    self.cook_total = duration;
                    if burn > 0 {
                        event.dropped = self.consume_fuel();
                        lit = true;
                    }
                }
                if lit {
                    self.cook += 1;
                    if self.cook >= self.cook_total {
                        self.cook = 0;
                        if let Some(o) = &mut self.output {
                            o.count += p.output.count
                        } else {
                            self.output = Some(p.output.clone())
                        }
                        let input = self.remove(Slot::Input, 1).expect("matched recipe input");
                        if input.item == "minecraft:wet_sponge"
                            && self
                                .fuel
                                .as_ref()
                                .is_some_and(|f| f.item == "minecraft:bucket")
                        {
                            self.fuel = Some(Stack::plain("minecraft:water_bucket", 1));
                        }
                        if let Some(u) = self.used.iter_mut().find(|u| u.recipe == p.id) {
                            u.count = u.count.checked_add(1).ok_or("thermal tally overflow")?
                        } else {
                            self.used.push(Used {
                                recipe: p.id.clone(),
                                count: 1,
                            });
                        }
                        self.cook_total = self.duration(p);
                        event.produced = p.output.count;
                    }
                } else {
                    self.cook = 0
                }
            } else if self.input.is_none() {
                self.cook = 0
            }
        } else {
            self.cook = self.cook.saturating_sub(2).min(self.cook_total)
        }
        Ok(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(key: &str, n: u16) -> Stack {
        Stack::plain(&format!("minecraft:{key}"), n)
    }
    fn insert(f: &mut Thermal, slot: Slot, key: &str, n: u16) {
        assert_eq!(f.insert(slot, s(key, n)).unwrap(), 0)
    }
    fn ticks(f: &mut Thermal, n: u32) -> u32 {
        (0..n)
            .map(|_| {
                let result = f.step().unwrap();
                assert!(result.dropped.is_none());
                u32::from(result.produced)
            })
            .sum()
    }
    #[test]
    fn exact_pinned_fuel_contexts() {
        for (key, n, fast) in [
            ("coal", 1600, 800),
            ("dried_kelp_block", 4001, 2000),
            ("white_carpet", 67, 33),
            ("lava_bucket", 20000, 10000),
            ("bamboo", 50, 25),
            ("blaze_rod", 2400, 1200),
        ] {
            let key = format!("minecraft:{key}");
            assert_eq!(fuel(Station::Furnace, &key), Some((n, 1)));
            assert_eq!(fuel(Station::BlastFurnace, &key), Some((fast, 2)));
            assert_eq!(fuel(Station::Smoker, &key), Some((fast, 2)));
        }
        assert_eq!(fuels().len(), 347);
        assert!(fuel(Station::Furnace, "minecraft:crimson_planks").is_none());
    }
    #[test]
    fn every_actual_recipe_and_input_runs_at_exact_station_time() {
        let data = plans();
        let unique = |station| data.xp.keys().filter(|(s, _)| *s == station).count();
        assert_eq!(
            [
                unique(Station::Furnace),
                unique(Station::BlastFurnace),
                unique(Station::Smoker)
            ],
            [73, 25, 9]
        );
        for (station, input, p) in data
            .by_input
            .iter()
            .flat_map(|(station, m)| m.iter().map(move |(key, plan)| (station, key, plan)))
        {
            let mut f = Thermal::new(*station);
            assert_eq!(f.insert(Slot::Input, Stack::plain(input, 1)).unwrap(), 0);
            insert(&mut f, Slot::Fuel, "coal", 1);
            let duration = if *station == Station::Furnace {
                200
            } else {
                100
            };
            assert_eq!(p.ticks, 200);
            assert_eq!(ticks(&mut f, duration - 1), 0, "{} {input}", p.id);
            assert_eq!(
                ticks(&mut f, 1),
                u32::from(p.output.count),
                "{} {input}",
                p.id
            );
            assert_eq!(f.stack(Slot::Output), Some(&p.output));
            assert_eq!(f.used[0].recipe, p.id);
            assert!(f.valid().is_ok());
        }
    }
    #[test]
    fn invalid_station_input_and_stacks_do_not_mutate() {
        let mut f = Thermal::new(Station::Smoker);
        let before = f.clone();
        assert_eq!(f.insert(Slot::Input, s("raw_iron", 1)), Ok(1));
        assert_eq!(f.insert(Slot::Fuel, s("crimson_planks", 1)), Ok(1));
        assert!(f.insert(Slot::Fuel, s("lava_bucket", 2)).is_err());
        assert_eq!(f.insert(Slot::Output, s("cooked_beef", 1)), Ok(1));
        assert!(f.insert(Slot::Fuel, s("unknown", 1)).is_err());
        assert_eq!(f, before);
        let bucket = s("bucket", 2);
        assert_eq!(f.insert(Slot::Fuel, bucket).unwrap(), 1);
        assert_eq!(f.stack(Slot::Fuel), Some(&s("bucket", 1)));
    }
    #[test]
    fn fuel_remainder_sponge_and_real_extract_only() {
        let mut f = Thermal::new(Station::Furnace);
        insert(&mut f, Slot::Input, "wet_sponge", 1);
        insert(&mut f, Slot::Fuel, "lava_bucket", 1);
        assert_eq!(ticks(&mut f, 1), 0);
        assert_eq!(f.burn(), 20000);
        assert_eq!(f.stack(Slot::Fuel), Some(&s("bucket", 1)));
        assert_eq!(ticks(&mut f, 199), 1);
        assert_eq!(f.stack(Slot::Fuel), Some(&s("water_bucket", 1)));
        assert_eq!(f.stack(Slot::Output), Some(&s("sponge", 1)));
        assert_eq!(
            f.take(Slot::Output, 0, || panic!("no XP")).unwrap(),
            Extraction::default()
        );
        assert_eq!(
            f.take(Slot::Fuel, 1, || panic!("no XP")).unwrap().stack,
            Some(s("water_bucket", 1))
        );
        assert_eq!(f.take(Slot::Output, 1, || 0.1).unwrap().xp_awards, vec![1]);
        assert_eq!(
            f.take(Slot::Output, 1, || panic!("no XP")).unwrap(),
            Extraction::default()
        );
    }
    #[test]
    fn output_blocking_and_exact_cold_edge() {
        let mut f = Thermal::new(Station::Furnace);
        insert(&mut f, Slot::Input, "raw_iron", 64);
        insert(&mut f, Slot::Fuel, "coal_block", 1);
        assert_eq!(ticks(&mut f, 12800), 64);
        assert_eq!(f.stack(Slot::Output), Some(&s("iron_ingot", 64)));
        insert(&mut f, Slot::Input, "raw_iron", 1);
        let burn = f.burn();
        assert_eq!(ticks(&mut f, 10), 0);
        assert_eq!(f.burn(), burn - 10);
        assert_eq!(f.cooking(), 0);
        assert_eq!(
            f.take_automation(Slot::Output, 1).unwrap(),
            Some(s("iron_ingot", 1))
        );
        assert_eq!(ticks(&mut f, 200), 1);

        let mut g = Thermal::new(Station::BlastFurnace);
        insert(&mut g, Slot::Input, "raw_iron", 1);
        insert(&mut g, Slot::Fuel, "white_carpet", 1);
        assert_eq!(ticks(&mut g, 33), 0);
        assert_eq!((g.burn(), g.cooking(), g.cooking_total()), (1, 33, 100));
        assert_eq!(ticks(&mut g, 1), 0);
        assert_eq!((g.burn(), g.cooking()), (0, 31));
        // Speed stays 2 during cooling, and resuming with fast fuel retains progress.
        insert(&mut g, Slot::Fuel, "coal", 1);
        assert_eq!(ticks(&mut g, 68), 0);
        assert_eq!(ticks(&mut g, 1), 1);
    }
    #[test]
    fn per_recipe_xp_roundtrip_and_hopper_retention() {
        let mut f = Thermal::new(Station::Furnace);
        insert(&mut f, Slot::Input, "raw_iron", 1);
        insert(&mut f, Slot::Fuel, "coal", 1);
        assert_eq!(ticks(&mut f, 200), 1);
        insert(&mut f, Slot::Input, "iron_ore", 1);
        assert_eq!(ticks(&mut f, 200), 1);
        assert_eq!(
            f.take_automation(Slot::Output, 1).unwrap(),
            Some(s("iron_ingot", 1))
        );
        let snapshot = serde_json::to_string(&f).unwrap();
        let old = f.clone();
        assert_eq!(Thermal::restore(&snapshot).unwrap(), f);
        assert!(
            Thermal::restore(&snapshot.replace(
                "minecraft:iron_ingot_from_smelting_raw_iron",
                "minecraft:missing"
            ))
            .is_err()
        );
        assert!(
            Thermal::restore(&snapshot.replace("minecraft:iron_ingot", "minecraft:unknown"))
                .is_err()
        );
        assert_eq!(f, old);
        assert!(f.take(Slot::Output, 1, || 1.).is_err());
        assert_eq!(f, old);
        let mut rolls = vec![0.9f32, 0.6].into_iter();
        let e = f.take(Slot::Output, 1, || rolls.next().unwrap()).unwrap();
        assert_eq!(e.xp_awards, vec![0, 1]);
        assert_eq!(e.stack, Some(s("iron_ingot", 1)));
        assert!(f.used.is_empty());
    }
}
