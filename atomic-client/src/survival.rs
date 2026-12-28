use crate::rules::{LootContext, RuleSet};
use crate::{
    Cell, Failure, Material, World, WorldDoc, allowed,
    catalog::{Item, PickTier, catalog},
    crafting_grid::{GRID_RECIPES, GridSource},
    furnace::{Furnace, FurnaceRule, FurnaceSlot},
    geometry::{Aabb, SlabKind},
    preserve_before_state_upgrade, preserve_save_copy, read_existing_save,
    slab_practice::{self, Selected},
    thermal264::{Station as ThermalStation, Thermal},
    write_save,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path, sync::Arc};

#[path = "ordinary_iron264.rs"]
mod ordinary_iron264;
#[path = "death264.rs"]
mod death264;
#[path = "vitals264.rs"]
mod vitals264;
pub(crate) use vitals264::VitalsView;
use vitals264::Vitals;
#[path = "air264.rs"]
mod air264;
use air264::Air;
#[path = "food264.rs"]
mod food264;
pub(crate) use food264::{FoodUse,FoodUseResult};

pub(crate) use crate::catalog::Station;
pub(crate) const SLOT_COUNT: usize = 9;
pub(crate) const STORAGE_COUNT: usize = 27;
fn empty_storage(slots: &[Option<Stack>; STORAGE_COUNT]) -> bool {
    slots.iter().all(Option::is_none)
}
const PICKUP_DELAY: u16 = 10;
const GROUND_ITEM_LIFETIME: u16 = 6_000;
const PICKUP_RADIUS: f32 = 3.25; // Training scenario; not a measured Java distance.
const MAX_DROPS: usize = 8192;
const SAVE_LIMIT: u64 = 4 * 1024 * 1024;
const MAX_FURNACES: usize = 64;
const MAX_SLAB_RECORDS: usize = 8192;
const SLAB_PICKUP_RADIUS: f32 = 1.0; // Atomic comparator, not yet measured against Java 26.3.
const SLAB_HARDNESS: f32 = 2.; // pinned 26.3 block facts.
const SLAB_JAVA: &str = "minecraft:cobblestone_slab";

fn is_zero(x: &u64) -> bool {
    *x == 0
}

fn one() -> u8 {
    1
}
fn is_one(x: &u8) -> bool {
    *x == 1
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stack {
    pub item: Item,
    pub count: u8,
    pub wear: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Drop {
    pub cell: Cell,
    pub item: Item,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub count: u8,
    age: u16,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Mining {
    Idle,
    Progress(u16, u16),
    Broken,
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct TargetWork {
    cell: Cell,
    block: &'static str,
    slot: usize,
    held: Option<Item>,
    slab: Option<SlabKind>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    version: u8,
    world: WorldDoc,
    slots: [Option<Stack>; SLOT_COUNT],
    #[serde(default, skip_serializing_if="Option::is_none", deserialize_with="crate::hotbar_save264::nonnull_optional")]
    selected_hotbar:Option<u8>,
    #[serde(default, skip_serializing_if = "empty_storage")]
    storage: [Option<Stack>; STORAGE_COUNT],
    #[serde(default, skip_serializing_if = "crate::armor264::empty")]
    equipped: crate::armor264::ArmorSlots,
    drops: Vec<Drop>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    furnaces: Vec<(Cell, Furnace)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    thermal: Vec<(Cell, Thermal)>,
    #[serde(default, skip_serializing_if = "is_zero")]
    experience_total: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    slabs: Vec<(Cell, SlabKind)>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    stochastic_ore_rng:Option<crate::ore_rng264::OreRng>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vitals: Option<Vitals>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    air: Option<Air>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    life: Option<death264::Life>,
}

// Transient, never serialized. Both ordinary block paths use this clock.
#[derive(Clone, Copy)]
struct MiningProgress {
    target: TargetWork,
    units: u32,
    had_air_time: bool,
}

pub(crate) struct Survival {
    pub slots: [Option<Stack>; SLOT_COUNT],
    selected_hotbar:Option<u8>,
    pub(crate) storage: [Option<Stack>; STORAGE_COUNT],
    pub(crate) equipped: crate::armor264::ArmorSlots,
    pub drops: Vec<Drop>,
    progress: Option<MiningProgress>,
    practice: bool,
    rules: Option<Arc<RuleSet>>,
    furnaces: BTreeMap<Cell, Furnace>,
    pub(crate) thermal: BTreeMap<Cell, Thermal>,
    thermal_format: bool,
    iron_format: bool,
    stations_format: bool,
    shared_format: bool,
    shared_extended_format: bool,
    stochastic_ore_rng: Option<crate::ore_rng264::OreRng>,
    vitals: Option<Vitals>,
    air: Option<Air>,
    life: Option<death264::Life>,
    pub(crate) experience_total: u64,
    processing_format: bool,
    gate_format: bool,
    storage_format: bool,
    mineral_format: bool,
    slab_format: bool,
    registry_format: bool,
}

impl Survival {
    pub(crate) fn selected_slot(&self)->usize {usize::from(self.selected_hotbar.unwrap_or(0))}
    pub(crate) fn has_saved_selected(&self)->bool {self.selected_hotbar.is_some()}
    pub(crate) fn remember_selected(&mut self,world:&World,selected:usize) {
        assert!(selected<SLOT_COUNT);
        if world.is_streaming() && !self.practice && (selected!=0 || self.selected_hotbar.is_some()) {
            self.selected_hotbar=Some(selected as u8);
        }
    }
    pub fn new() -> Self {
        Self {
            slots: [None; SLOT_COUNT],
            selected_hotbar:None,
            storage: [None; STORAGE_COUNT],
            equipped: [None; 4],
            drops: vec![],
            progress: None,
            practice: false,
            rules: None,
            furnaces: BTreeMap::new(),
            thermal: BTreeMap::new(),
            thermal_format: false,
            iron_format: false,
            stations_format: false,
            shared_format: false,
            shared_extended_format: false,
            stochastic_ore_rng: None,
            vitals: None,
            air: None,
            life: None,
            experience_total: 0,
            processing_format: false,
            gate_format: false,
            storage_format: false,
            mineral_format: false,
            slab_format: false,
            registry_format: false,
        }
    }

    pub fn starter_world() -> World {
        let mut world = Self::terrain_base();
        // Supply three reachable blocks in newly created Atomic starter worlds.
        // Do not retrofit existing save cells or change the old Mine template.
        for x in [-1, 1] {
            let stone = [x, 0, 2];
            world.set(stone, false);
            assert!(world.place(stone, Material::Stone));
        }
        for x in 3..=4 {
            for z in 2..=4 {
                if [x, z] == [4, 4] {
                    continue;
                }
                let cell = [x, 0, z];
                world.set(cell, false);
                assert!(world.place(cell, Material::Stone));
            }
        }
        assert!(world.place([4, 1, 1], Material::Wood));
        world
    }

    /// Atomic starter template only; not a claim of Java terrain generation.
    /// No existing world is retrofitted with this resource layout.
    pub(crate) fn new_ordinary_legacy() -> (World, Self) {
        let mut world = Self::starter_world();
        for z in 2..=4 {
            let at = [5, 0, z];
            assert!(world.set(at, false));
            assert!(world.place(at, Material::Stone));
        }
        // One contiguous subsurface stone leaves four after the furnace cost.
        // Existing saves are opened verbatim and never receive this cell.
        assert!(world.place([4, -1, 3], Material::Stone));
        // Five ore units allow two deliberately incorrect tool breaks and
        // still leave three raw iron for the actual furnace-to-pick route.
        for z in 1..=5 {
            assert!(world.place([6, 1, z], Material::IronOre));
        }
        assert!(world.place([5, 1, 1], Material::Wood));
        (
            world,
            Self {
                iron_format: true,
                ..Self::new()
            },
        )
    }

    pub(crate) fn new_ordinary_v14() -> Result<(World, Self), Failure> {
        let (mut world,mut state)=Self::new_ordinary_legacy();
        crate::ordinary_geology264::populate(&mut world)?;
        state.shared_format=true;
        state.shared_extended_format=true;
        Ok((world,state))
    }

    pub(crate) fn for_exploration(seed:i64)->Result<(World,Self),Failure>{
        let mut w=World::for_exploration(seed)?;w.deep_geology=true;w.ore_geology=true;w.stochastic_ore_geology=true;
        let mut s=Self::new();s.iron_format=true;s.stations_format=true;s.shared_format=true;s.shared_extended_format=true;
        s.stochastic_ore_rng=Some(crate::ore_rng264::OreRng::fresh(seed as u64));
        s.air=Some(Air::default());
        s.life=Some(death264::Life::new(&w));
        s.vitals=Some(Vitals::default());Ok((w,s))
    }
    /// A nullable breath state distinguishes new seeded from older v17 saves.
    /// Values are hidden on land (including the replenishment interval) and
    /// disabled in flight/legacy modes; only actual head submersion displays it.
    pub(crate) fn air_meter(&self,world:&World,player:&crate::movement::Player)->Option<i32>{
        self.air.filter(|_|!self.vitals_dead() && air264::submerged(world,player)).map(Air::supply)
    }
    pub(crate) fn air_supply(&self)->Option<i32>{self.air.map(Air::supply)}
    pub(crate) fn tick_air(&mut self,world:&World,player:&crate::movement::Player,ticks:u16){
        if self.vitals_dead()||world.terrain.is_none()||player.flying{return}
        let (Some(air),Some(vitals))=(&mut self.air,&mut self.vitals)else{return};
        let wet=air264::submerged(world,player);
        for _ in 0..ticks {
            if air.tick(wet){vitals.hurt_drowning(air264::DROWN_DAMAGE);}
            if vitals.view().health<=0.{break}
        }
    }
    pub(crate) fn vitals(&self) -> Option<VitalsView> { self.vitals.map(Vitals::view) }
    pub(crate) fn tick_vitals(&mut self,ticks:u16) {
        if !self.vitals_dead() && let Some(v)=&mut self.vitals { v.tick(ticks); }
    }
    pub(crate) fn advance_vitals_player(&mut self,player:&mut crate::movement::Player,world:&World,dir:macroquad::prelude::Vec3,jump:bool,dt:f32) {
        if self.vitals_dead() { return; }
        if let Some(v)=&mut self.vitals { v.advance_player(player,world,dir,jump,dt); }
        else { player.tick_ordinary(world,dir,jump,dt); }
    }
    pub(crate) fn advance_vitals_player_actions(&mut self,player:&mut crate::movement::Player,world:&World,dir:macroquad::prelude::Vec3,jump:crate::controls264::ActionSample,dt:f32){
        if self.vitals_dead(){return;}
        if !world.is_streaming(){self.advance_vitals_player(player,world,dir,jump.pressed,dt);return;}
        if let Some(v)=&mut self.vitals{v.advance_player_actions(player,world,dir,jump,dt);}else{player.tick_survival_actions(world,dir,jump,dt);}
    }
    pub(crate) fn vitals_dead(&self)->bool {
        self.vitals().is_some_and(|v|v.health<=0.)
    }
    pub(crate) fn new_ordinary_v15()->Result<(World,Self),Failure>{
        let (mut world,state)=Self::new_ordinary_v14()?;
        crate::ore_geology264::populate(&mut world)?;
        Ok((world,state))
    }
    // The following branch is activated only after the parent release gate
    // switches the new profile's default and verifies its native entry path.
    pub(crate) fn new_ordinary()->Result<(World,Self),Failure>{Self::new_ordinary_v16()}
    pub(crate) fn new_ordinary_v16()->Result<(World,Self),Failure>{
        let (mut world,mut state)=Self::new_ordinary_v14()?;
        crate::ore_geology264::populate_stochastic(&mut world)?;
        state.stochastic_ore_rng=Some(crate::ore_rng264::OreRng::fresh(crate::ordinary_geology264::SEED));
        Ok((world,state))
    }
    fn terrain_base() -> World {
        let mut world = World::starter();
        let stone = [0, 0, 2];
        world.set(stone, false);
        assert!(world.place(stone, Material::Stone));
        for cell in [[0, 2, 4], [0, 1, 3], [0, 1, 2]] {
            assert!(world.place(cell, Material::Wood));
        }
        world
    }

    pub fn practice_world() -> World {
        let mut world = Self::terrain_base();
        for x in -5..=5 {
            for (z, kind) in [
                (2, Material::Stone),
                (
                    1,
                    if x <= 0 {
                        Material::CoalOre
                    } else {
                        Material::IronOre
                    },
                ),
            ] {
                world.set([x, 0, z], false);
                assert!(world.place([x, 0, z], kind));
            }
        }
        world
    }

    #[cfg(test)]
    fn open_practice(path: &Path) -> Result<(World, Self), Failure> {
        Self::open_mode(path, true, None)
    }

    fn rules(&self) -> &RuleSet {
        match &self.rules {
            Some(r) => r.as_ref(),
            None => RuleSet::embedded(),
        }
    }
    pub(crate) fn has_positional_grid(&self) -> bool {
        self.practice
    }

    pub fn recipe_visible(&self, index: usize) -> bool {
        catalog()
            .recipes
            .get(index)
            .is_some_and(|r| r.rule.is_none() || self.practice)
    }

    #[cfg(test)]
    pub fn add(&mut self, item: Item, count: u8) -> u8 {
        Self::insert(&mut self.slots, item, count)
    }

    fn insert(slots: &mut [Option<Stack>], item: Item, count: u8) -> u8 {
        Self::insert_across(slots, &mut [], item, count)
    }

    fn insert_across(
        slots: &mut [Option<Stack>],
        storage: &mut [Option<Stack>],
        item: Item,
        mut count: u8,
    ) -> u8 {
        let limit = catalog().item(item).stack_limit;
        for stack in slots
            .iter_mut()
            .chain(storage.iter_mut())
            .flatten()
            .filter(|s| s.item == item && s.wear == 0)
        {
            let n = count.min(limit.saturating_sub(stack.count));
            stack.count += n;
            count -= n;
            if count == 0 {
                return 0;
            }
        }
        for slot in slots.iter_mut().chain(storage.iter_mut()).filter(|s| s.is_none()) {
            if count == 0 {
                break;
            }
            let n = count.min(limit);
            *slot = Some(Stack {
                item,
                count: n,
                wear: 0,
            });
            count -= n;
        }
        count
    }

    pub fn count(&self, item: Item) -> u16 {
        self.slots
            .iter()
            .chain(self.storage.iter())
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| u16::from(s.count))
            .sum()
    }

    fn remove(slots: &mut [Option<Stack>; SLOT_COUNT], item: Item, mut count: u8) -> u8 {
        for slot in slots.iter_mut() {
            if count == 0 {
                break;
            }
            if let Some(s) = slot.as_mut().filter(|s| s.item == item) {
                let n = count.min(s.count);
                count -= n;
                s.count -= n;
                if s.count == 0 {
                    *slot = None;
                }
            }
        }
        count
    }

    fn processing_item(item: Item) -> bool {
        matches!(item, Item::Furnace | Item::IronIngot)
    }

    const fn furnace_item(slot: FurnaceSlot) -> Item {
        match slot {
            FurnaceSlot::RawIron => Item::RawIron,
            FurnaceSlot::Coal => Item::Coal,
            FurnaceSlot::Ingot => Item::IronIngot,
        }
    }

    pub fn furnace(&self, cell: Cell) -> Option<&Furnace> {
        self.furnaces.get(&cell)
    }

    pub fn furnace_transfer(
        &mut self,
        cell: Cell,
        slot: FurnaceSlot,
        into: bool,
    ) -> Result<(), &'static str> {
        let active = self
            .furnaces
            .get_mut(&cell)
            .ok_or("No Atomic furnace here")?;
        let mut f = *active;
        let mut bag = self.slots;
        let item = Self::furnace_item(slot);
        if into {
            if slot == FurnaceSlot::Ingot {
                return Err("The furnace output cannot accept items");
            }
            if Self::remove(&mut bag, item, 1) != 0 {
                return Err("Not in the hotbar");
            }
            if f.add(slot, 1) != 0 {
                return Err("Furnace slot is full");
            }
        } else {
            if f.take(slot, 1) != 1 {
                return Err("Furnace slot is empty");
            }
            if Self::insert(&mut bag, item, 1) != 0 {
                return Err("Hotbar is full");
            }
        }
        *active = f;
        self.slots = bag;
        Ok(())
    }

    pub fn tick_furnaces(&mut self, ticks: u16) -> usize {
        if self.furnaces.is_empty() || ticks == 0 {
            return 0;
        }
        let rule = FurnaceRule::practice();
        self.furnaces
            .values_mut()
            .map(|f| usize::from(f.tick(rule, ticks)))
            .sum()
    }

    pub fn tick_thermal(&mut self, ticks: u16) -> usize {
        let mut produced = 0;
        for (&cell, furnace) in &mut self.thermal {
            for _ in 0..ticks {
                let mut staged = furnace.clone();
                let Ok(step) = staged.step() else {
                    break;
                };
                if let Some(remainder) = step.dropped {
                    let Some(item) = catalog().item_from_java(&remainder.item) else {
                        break;
                    };
                    if remainder.wear != 0 || remainder.count != 1 || self.drops.len() >= MAX_DROPS
                    {
                        break;
                    }
                    self.drops.push(Drop {
                        cell,
                        item,
                        count: 1,
                        age: 0,
                    });
                }
                produced += usize::from(step.produced);
                *furnace = staged;
            }
        }
        produced
    }

    pub fn craft(&mut self, recipe: usize, station: Station) -> Result<(), &'static str> {
        let r = catalog().recipes.get(recipe).ok_or("Unknown recipe")?;
        if r.station == Station::Workbench && station != Station::Workbench {
            return Err("Place a crafting table and aim at it");
        }
        if let Some(id) = r.rule.as_deref() {
            if !self.practice {
                return Err("Available in Ore practice");
            }
            let mut inv = Vec::new();
            for s in self.slots.iter().flatten() {
                inv.push((catalog().item(s.item).java_key.clone(), u16::from(s.count)));
            }
            let rules = if r.output == Item::Furnace {
                RuleSet::embedded_processing()
            } else {
                self.rules()
            };
            let (out, used) = rules
                .plan(id, true, &inv)
                .map_err(|_| "Imported recipe is not compatible")?
                .ok_or("Not enough ingredients")?;
            if catalog().item(r.output).java_key != out.item || out.count != u16::from(r.amount) {
                return Err("Imported recipe output differs");
            }
            let remainders = rules
                .remainders(id, &used)
                .map_err(|_| "Imported recipe remainders are unknown")?;
            let mut candidate = self.slots;
            for i in used {
                let item = catalog()
                    .item_from_java(&i)
                    .ok_or("Unknown local ingredient")?;
                if Self::remove(&mut candidate, item, 1) != 0 {
                    return Err("Not enough ingredients");
                }
            }
            if Self::insert(&mut candidate, r.output, r.amount) != 0 {
                return Err("No room for crafted item");
            }
            for rem in remainders {
                if catalog()
                    .item_from_java(&rem.item)
                    .is_none_or(|i| Self::insert(&mut candidate, i, rem.count as u8) != 0)
                {
                    return Err("No room for recipe remainder");
                }
            }
            self.slots = candidate;
            self.processing_format |= r.output == Item::Furnace;
            return Ok(());
        }
        let mut candidate = self.slots;
        for &(item, n) in &r.input {
            if Self::remove(&mut candidate, item, n) != 0 {
                return Err("Not enough ingredients");
            }
        }
        if Self::insert(&mut candidate, r.output, r.amount) != 0 {
            return Err("No room for crafted item");
        }
        self.slots = candidate;
        Ok(())
    }

    /// Commit a temporary one-unit-per-cell grid. Reservations don't hold
    /// ownership until this checks the actual hotbar and fits all results.
    pub fn craft_reserved_shape(
        &mut self,
        shape: [[Option<Item>; 3]; 3],
        station: Station,
        output: Item,
    ) -> Result<(), &'static str> {
        if !self.practice {
            return Err("The positional recipes are available in Ore practice");
        }
        let recipe = GRID_RECIPES
            .into_iter()
            .find(|r| r.output == output && r.available_at(station))
            .ok_or("This recipe is not available at this station")?;
        let rules = match recipe.source {
            GridSource::Practice => self.rules(),
            GridSource::Processing => RuleSet::embedded_processing(),
            GridSource::Gate => RuleSet::embedded_gate(),
            GridSource::Storage => RuleSet::embedded_storage(),
        };
        let grid = shape.map(|row| {
            row.map(|maybe| {
                maybe.map(|item| crate::rules::GridStack {
                    item: catalog().item(item).java_key.clone(),
                    count: 1,
                })
            })
        });
        let outcome = rules
            .grid_transaction(recipe.rule, station == Station::Workbench, &grid, |key| {
                catalog()
                    .item_from_java(key)
                    .map(|item| u16::from(catalog().item(item).stack_limit))
            })
            .map_err(|_| "The recipe requires an unverified ingredient or remainder")?
            .ok_or("The pattern does not match the selected recipe")?;
        if catalog().item(output).java_key != outcome.output.item
            || outcome.output.count != recipe.count
        {
            return Err("The selected recipe output changed");
        }
        let mut candidate = self.slots;
        for item in shape.into_iter().flatten().flatten() {
            if Self::remove(&mut candidate, item, 1) != 0 {
                return Err("Not enough owned ingredients");
            }
        }
        for stack in outcome
            .remaining
            .into_iter()
            .flatten()
            .flatten()
            .chain(outcome.overflow)
            .chain(std::iter::once(outcome.output))
        {
            let item = catalog()
                .item_from_java(&stack.item)
                .ok_or("Unavailable output item")?;
            let count = u8::try_from(stack.count).map_err(|_| "Unsupported output count")?;
            if Self::insert(&mut candidate, item, count) != 0 {
                return Err("No room for all output and remainder items");
            }
        }
        self.slots = candidate;
        self.processing_format |= output == Item::Furnace;
        self.gate_format |= output == Item::OakFenceGate;
        Ok(())
    }

    pub(crate) fn place_gate(
        &mut self,
        world: &mut World,
        cell: Cell,
        anchor: Cell,
        selected: usize,
        look: [f32; 3],
        actor: Option<crate::geometry::Aabb>,
    ) -> bool {
        if !self.practice || !world.solid(anchor) || crate::Axis::from_hit(anchor, cell).is_none() {
            return false;
        }
        let Some(gate) = crate::gate::Gate::from_look(look) else {
            return false;
        };
        let Some(slot) = self.slots.get_mut(selected) else {
            return false;
        };
        let Some(s) = slot.as_mut() else {
            return false;
        };
        if s.item != Item::OakFenceGate
            || s.count == 0
            || actor.is_some_and(|body| {
                gate.shape()
                    .boxes(crate::geometry::thin::Channel::Collision)
                    .any(|b| body.overlaps(b.at(cell)))
            })
            || !world.put_gate(cell, gate)
        {
            return false;
        }
        s.count -= 1;
        if s.count == 0 {
            *slot = None;
        }
        self.gate_format = true;
        true
    }

    pub(crate) fn place_slab(
        &mut self,
        world: &mut World,
        target: Selected,
        selected: usize,
        actor: Option<Aabb>,
    ) -> bool {
        if self.practice
            || !self
                .slots
                .get(selected)
                .copied()
                .flatten()
                .is_some_and(|s| s.item == Item::CobblestoneSlab && s.count > 0)
        {
            return false;
        }
        let Some((cell, shape)) = slab_practice::plan(world, target) else {
            return false;
        };
        if world.slab(cell).is_none() && world.slabs.len() >= MAX_SLAB_RECORDS
            || actor.is_some_and(|body| body.overlaps(shape.shape().at(cell)))
            || !world.put_cobblestone_slab(cell, shape)
        {
            return false;
        }
        let slot = &mut self.slots[selected];
        let stack = slot.as_mut().expect("validated slab slot");
        stack.count -= 1;
        if stack.count == 0 {
            *slot = None;
        }
        self.slab_format = true;
        true
    }

    pub fn place_against(
        &mut self,
        world: &mut World,
        cell: Cell,
        against: Cell,
        selected: usize,
    ) -> bool {
        if !world.resident_action_cell(cell) || !world.resident_action_cell(against) { return false; }
        let Some(slot) = self.slots.get_mut(selected) else {
            return false;
        };
        let Some(s) = slot.as_mut() else {
            return false;
        };
        let key = catalog().item(s.item).java_key.as_str();
        // Stone returned from ordinary smelting is a registered Named item.
        // Its placement cannot open new teaching/practice actions.
        if key == "minecraft:dirt"
            && (!crate::ordinary_surface264::enabled(world, Material::Dirt, self.practice)
                || s.count == 0 || s.count > catalog().item(s.item).stack_limit || s.wear != 0)
        {
            return false;
        }
        if self.practice && key == "minecraft:stone" {
            return false;
        }
        if let Some(ore) = match key {
            "minecraft:coal_ore" => Some(Material::CoalOre),
            "minecraft:iron_ore" => Some(Material::IronOre),
            _ => None,
        } {
            // No plain mining route gives the block item. A legitimately
            // represented ore-block inventory item may be placed only in v15.
            if self.practice || !world.ore_geology || !crate::ordinary_ores264::admitted(key)
                || s.count == 0 || s.count > catalog().item(s.item).stack_limit || s.wear != 0
                || !world.place_against(cell, against, ore) {
                return false;
            }
            s.count -= 1;
            if s.count == 0 { *slot = None; }
            return true;
        }
        if let Some(cube) = crate::ordinary_shared264::cube(key).or_else(|| {
            world.ore_geology.then(||crate::ordinary_ores264::cube(key)).flatten().or_else(||world.stochastic_ore_geology.then(||crate::ordinary_stochastic_ore264::cube(key)).flatten())
        }) {
            if self.practice || s.count == 0 || s.count > catalog().item(s.item).stack_limit || s.wear != 0
                || !world.place_shared_against(cell, against, cube)
            {
                return false;
            }
            self.shared_format = true;
            self.shared_extended_format |= !crate::ordinary_shared264::legacy(key);
            s.count -= 1;
            if s.count == 0 {
                *slot = None;
            }
            return true;
        }
        let Some(kind) = catalog().item(s.item).place else {
            return false;
        };
        if kind.is_mineral_cube() && !self.practice {
            return false;
        }
        let station = crate::ordinary_stations264::station(kind);
        if kind.fast_station() && self.practice {
            return false;
        }
        if station.is_some()
            && (self.furnaces.len() + self.thermal.len() >= MAX_FURNACES
                || self.furnaces.contains_key(&cell)
                || self.thermal.contains_key(&cell))
        {
            return false;
        }
        let placed = if kind.is_mineral_cube() {
            world.place_mineral_against(cell, against, kind)
        } else if kind.fast_station() {
            world.place_station_against(cell, against, kind)
        } else {
            world.place_against(cell, against, kind)
        };
        if !placed {
            return false;
        }
        if let Some(station) = station {
            if self.practice {
                self.furnaces.insert(cell, Furnace::default());
                self.processing_format = true;
            } else {
                self.thermal.insert(cell, Thermal::new(station));
                self.thermal_format = true;
                self.stations_format |= kind.fast_station();
            }
        }
        s.count -= 1;
        if s.count == 0 {
            *slot = None;
        }
        true
    }

    pub fn mine(
        &mut self,
        world: &mut World,
        target: Option<Cell>,
        held: bool,
        slot: usize,
        ticks: u16,
    ) -> Mining {
        // Existing headless callers provide the normal dry-grounded context;
        // the live application supplies its actual collision contact below.
        self.mine_with_grounded(world, target, held, slot, ticks, true)
    }

    fn advance_work(
        &mut self,
        target: TargetWork,
        ticks: u16,
        grounded: bool,
        required: u16,
        plan: Option<&crate::harvest264::HarvestPlan>,
    ) -> (u16, u16) {
        let mut work = self.progress.filter(|p| p.target == target).unwrap_or(MiningProgress {
            target,
            units: 0,
            had_air_time: false,
        });
        // Only validated dry plans support air time. Keep the legacy
        // training clock and the grounded HUD in whole ticks.
        let air = !grounded && plan.is_some();
        let limit = plan.map_or(u32::from(required) * 5, |p| p.airborne_ticks);
        work.had_air_time |= air && ticks != 0;
        work.units = (work.units + u32::from(ticks) * if air { 1 } else { 5 }).min(limit);
        self.progress = Some(work);
        if work.units == limit {
            return (required, required);
        }
        if work.had_air_time && let Ok(total) = u16::try_from(limit) {
            return (work.units as u16, total);
        }
        ((work.units / 5) as u16, required)
    }

    pub(crate) fn mine_with_grounded(
        &mut self,
        world: &mut World,
        target: Option<Cell>,
        held: bool,
        slot: usize,
        ticks: u16,
        grounded: bool,
    ) -> Mining {
        if self.vitals_dead() { return Mining::Idle; }
        let result=self.mine_inner(world,target,held,slot,ticks,grounded);
        if result==Mining::Broken && let Some(v)=&mut self.vitals { v.exhaust(0.005); }
        result
    }

    fn mine_inner(
        &mut self,world:&mut World,target:Option<Cell>,held:bool,
        slot:usize,ticks:u16,grounded:bool,
    )->Mining {
        let target=target.filter(|&cell|world.resident_action_cell(cell));
        if held && target.is_some() && slot >= SLOT_COUNT {
            self.progress = None;
            return Mining::Failed("Invalid mining slot".into());
        }
        if let Some(cell) = target.filter(|_| held) {
            if world.block_at(cell).and_then(food264::mushroom_key).is_some() && self.vitals.is_some() {
                self.progress=None;
                let drop=match food264::harvest_mushroom(world,cell,self.slots[slot]) {
                    Ok(x)=>x,Err(e)=>return Mining::Failed(e),
                };
                if drop.is_some() && self.drops.len()>=MAX_DROPS {return Mining::Idle;}
                if !world.set(cell,false){return Mining::Idle;}
                if let Some((item,count))=drop {self.drops.push(Drop{cell,item,count,age:0});}
                return Mining::Broken;
            }
            if let Some(crate::BlockAt::Shared(cube)) = world.block_at(cell) {
                return self.mine_shared(world, cell, cube, slot, ticks, grounded);
            }
        }
        let Some((cell, block)) = target
            .filter(|_| held)
            .and_then(|cell| world.material(cell).map(|kind| (cell, kind)))
        else {
            self.progress = None;
            return Mining::Idle;
        };
        let station = crate::ordinary_stations264::station(block);
        let ordinary_station = station.is_some() && !self.practice;
        if (block.fast_station() && self.practice)
            || (ordinary_station
                && self
                    .thermal
                    .get(&cell)
                    .is_none_or(|f| Some(f.station()) != station))
        {
            self.progress = None;
            return Mining::Failed("Invalid thermal station companion".into());
        }
        // The legacy teaching furnace is intentionally not migrated here.
        if station.is_some() && self.furnace(cell).is_some_and(|f| f.has_items()) {
            self.progress = None;
            return Mining::Failed("Take the contents out before breaking the furnace".into());
        }
        let item = self.slots.get(slot).copied().flatten().map(|s| s.item);
        let work = TargetWork {
            cell,
            block: block.catalog_id(),
            slot,
            held: item,
            slab: world.slab(cell).filter(|_| !self.practice),
        };
        let def = catalog()
            .state(block.catalog_id(), world.state_id(cell))
            .expect("registered world material");
        let stack = self.slots.get(slot).copied().flatten();
        let ordinary_plain = !ordinary_iron264::ore(block)
            && crate::ordinary_loot264::admitted(world, cell, self.practice);
        let verified = if ordinary_plain {
            // Same admitted route and canonical ID as the loot resolver.
            // Legacy ordinary blocks, dry slabs, and v15 surface share the
            // exact 26.4 tool/hardness/speed/wear plan; no catalog fallback.
            let key = if work.slab.is_some() { SLAB_JAVA } else { def.java_key.as_str() };
            match crate::ordinary_loot264::plain_harvest_plan(key, stack) {
                Ok(plan) => Some(plan),
                Err(message) => {
                    self.progress = None;
                    return Mining::Failed(message);
                }
            }
        } else if !self.practice
            && (ordinary_iron264::ore(block)
                || ordinary_station
                || ordinary_iron264::named_pick(item))
        {
            if block == Material::CoalOre && !world.ore_geology {
                self.progress = None;
                return Mining::Failed("Coal ore requires an ordinary v15 world".into());
            }
            if ordinary_iron264::ore(block) && !self.iron_format {
                return Mining::Failed("Ore requires an ordinary verified world".into());
            }
            let plan = if ordinary_iron264::ore(block) {
                crate::ordinary_ores264::plan(def.java_key.as_str(),stack)
            } else { crate::ordinary_loot264::tier_harvest_plan(
                if work.slab.is_some() {
                    SLAB_JAVA
                } else {
                    def.java_key.as_str()
                },
                stack,
            ) };
            match plan {
                Ok(plan) => Some(plan),
                Err(message) => {
                    self.progress = None;
                    return Mining::Failed(message);
                }
            }
        } else {
            None
        };
        let tier = item.and_then(|i| catalog().item(i).pick_tier);
        let needs_pick = work.slab.is_some() || def.needs_pick;
        let minimum = if work.slab.is_some() {
            PickTier::Wood
        } else {
            def.min_pick_tier.unwrap_or(PickTier::Wood)
        };
        let can_harvest = verified.as_ref().map_or_else(
            || !needs_pick || tier.is_some_and(|tier| tier >= minimum),
            |p| p.can_harvest,
        );
        let required = if let Some(plan) = verified.as_ref() {
            match u16::try_from(plan.ticks) {
                Ok(ticks) if ticks > 0 => ticks,
                _ => return Mining::Failed("Unverified mining duration".into()),
            }
        } else if work.slab.is_some() {
            // Dry normal mining comparator (no effects); exact Java timing is not claimed.
            let speed = item
                .and_then(|i| catalog().item(i).mining_speed_reference)
                .unwrap_or(1.0);
            (SLAB_HARDNESS * if can_harvest { 30.0 } else { 100.0 } / speed)
                .ceil()
                .max(1.0) as u16
        } else {
            match tier {
                None => def.hand_ticks,
                Some(PickTier::Wood) => def.pick_ticks,
                Some(PickTier::Stone) => def.stone_pick_ticks.unwrap_or(def.pick_ticks),
            }
        };
        let prior_progress = self.progress;
        let (now, required) = self.advance_work(work, ticks, grounded, required, verified.as_ref());
        if now < required {
            return Mining::Progress(now, required);
        }
        let eligibility = if can_harvest {
            crate::loot264::HarvestEligibility::ConfirmedEligible
        } else {
            crate::loot264::HarvestEligibility::ConfirmedIneligible
        };
        let mut loot_receipt = None;
        let drop = if !self.practice && ordinary_iron264::ore(block) {
            match crate::ordinary_ores264::drop(def.java_key.as_str(), verified.as_ref().expect("verified ore plan"), stack, &mut loot_receipt) {
                Ok(drop) => drop,
                Err(message) => {
                    self.progress = prior_progress;
                    return Mining::Failed(message);
                }
            }
        } else if let Some(result) = crate::ordinary_loot264::ordinary_block(
            world,
            cell,
            self.practice,
            stack,
            eligibility,
            &mut loot_receipt,
        ) {
            match result {
                Ok(drop) => drop,
                Err(message) => {
                    self.progress = prior_progress;
                    return Mining::Failed(message);
                }
            }
        } else if ordinary_station {
            // Validate the actual component host even on an ineligible break.
            // Contents/XP remain separate, staged below exactly as before.
            match crate::ordinary_stations264::plain_station_drop(
                block,self.thermal.get(&cell),stack,eligibility,&mut loot_receipt,
            ) {
                Ok(drop) => drop,
                Err(message) => {
                    self.progress=prior_progress;
                    return Mining::Failed(message);
                }
            }
        } else if !can_harvest {
            None
        } else if let Some(table) = &def.loot_table {
            if !self.practice {
                return Mining::Failed("Ores can only be harvested in Ore practice".into());
            }
            let mut ctx = LootContext::block(&def.java_key);
            ctx.tool = item.map(|i| catalog().item(i).java_key.clone());
            let seed = cell
                .iter()
                .fold(0_u64, |s, v| s.rotate_left(21) ^ u64::from(*v as u32));
            let rules = if block == Material::OakFenceGate {
                RuleSet::embedded_gate()
            } else if block.is_mineral_cube() {
                RuleSet::embedded_minerals()
            } else {
                self.rules()
            };
            match rules.roll(table, &ctx, seed) {
                Ok(ref q) if q.is_empty() => None,
                Ok(ref q) if q.len() == 1 && q[0].count == 1 && q[0].is_plain() => {
                    match catalog().item_from_java(&q[0].item) {
                        Some(i) => Some((i, 1)),
                        None => {
                            return Mining::Failed("Imported loot item is not available".into());
                        }
                    }
                }
                Ok(_) => {
                    return Mining::Failed("Imported loot needs unsupported stack features".into());
                }
                Err(e) => return Mining::Failed(e),
            }
        } else {
            def.drop.map(|i| (i, 1))
        };
        // The station item's harvest eligibility is not the eligibility of
        // its inventory or accrued experience. Stage all ordinary station
        // side effects, independent of whether the block itself drops.
        let mut contents = Vec::new();
        let mut experience = self.experience_total;
        if ordinary_station {
            let f = self.thermal.get(&cell).expect("checked thermal companion");
            let stored = match f.destruction_contents() {
                Ok(v) => v,
                Err(message) => return Mining::Failed(message),
            };
            for stack in stored {
                let Some(item) = catalog().item_from_java(&stack.item) else {
                    return Mining::Failed("Unknown station content".into());
                };
                let def = catalog().item(item);
                // Current ordinary save/drop format cannot retain wear,
                // or compacted minerals / practice-only gate items. Refuse
                // instead of repairing, discarding or corrupting a save.
                if stack.wear != 0
                    || item.is_compacted()
                    || item == Item::OakFenceGate
                    || def.java_key != stack.item
                    || stack.count == 0
                    || stack.count > u16::from(def.stack_limit)
                {
                    return Mining::Failed(
                        "Take unsupported station content out before breaking".into(),
                    );
                }
                // Unit records preserve the existing ordinary save decoder.
                for _ in 0..stack.count {
                    contents.push(Drop {
                        cell,
                        item,
                        count: 1,
                        age: 0,
                    });
                }
            }
        }
        let needed = contents.len() + usize::from(drop.is_some());
        if self.drops.len().saturating_add(needed) > MAX_DROPS {
            return Mining::Progress(now, required);
        }
        if ordinary_station {
            let f = self.thermal.get(&cell).expect("checked thermal companion");
            // Preflight worst-case fractional rounding before drawing any RNG.
            let worst = f.destruction_xp(|| 0.);
            let checked_total = |awards: Result<Vec<u32>, String>| -> Result<u64, String> {
                awards?
                    .into_iter()
                    .try_fold(self.experience_total, |total, xp| {
                        total
                            .checked_add(u64::from(xp))
                            .ok_or_else(|| "XP counter overflow".into())
                    })
            };
            if let Err(message) = checked_total(worst) {
                return Mining::Failed(message);
            }
            experience = match checked_total(
                f.destruction_xp(|| (macroquad::rand::rand() >> 8) as f32 / 16_777_216.0),
            ) {
                Ok(total) => total,
                Err(message) => return Mining::Failed(message),
            };
        }
        self.progress = None;
        if !world.set(cell, false) {
            return Mining::Idle;
        }
        if station.is_some() {
            self.furnaces.remove(&cell);
            self.thermal.remove(&cell);
        }
        self.drops.extend(contents);
        self.experience_total = experience;
        if let Some((item, count)) = drop {
            self.drops.push(Drop {
                cell,
                item,
                count,
                age: 0,
            });
        }
        if let Some(plan) = verified {
            if plan.wear != 0 {
                let s = self.slots[slot].as_mut().expect("validated equipped tool");
                s.wear += plan.wear;
                if s.wear >= plan.max_damage {
                    self.slots[slot] = None;
                }
            }
            // Report the authoritative committed plan only in the existing
            // native debug probe. Wall-clock frame scheduling is not a
            // mining timing oracle, especially on software-rendered CI.
            if ordinary_plain && std::env::var("ATOMIC_GUI_PROBE").as_deref() == Ok("1") {
                let key = if work.slab.is_some() { SLAB_JAVA } else { def.java_key.as_str() };
                let tool = stack.map_or("bare", |s| catalog().item(s.item).java_key.as_str());
                eprintln!("Atomic GUI ordinary harvest: {key} ticks={required} wear={} tool={tool}", plan.wear);
            }
            if ordinary_iron264::ore(block)
                || block.fast_station()
                || ordinary_iron264::named_pick(item)
            {
                self.iron_format = true;
            }
        } else if tier.is_some() && needs_pick {
            let s = self.slots[slot].as_mut().expect("selected tool");
            s.wear += 1;
            if s.wear >= catalog().item(s.item).durability {
                self.slots[slot] = None;
            }
        }
        if let Some(receipt) = loot_receipt {
            eprintln!("{receipt}");
        }
        Mining::Broken
    }

    fn mine_shared(
        &mut self,
        world: &mut World,
        cell: Cell,
        cube: &'static crate::shared_cubes::CubeEntry,
        slot: usize,
        ticks: u16,
        grounded: bool,
    ) -> Mining {
        use crate::ordinary_shared264;
        if self.practice || !self.shared_format
            || (!ordinary_shared264::legacy(cube.java_key()) && !self.shared_extended_format)
        {
            self.progress = None;
            return Mining::Failed("Unsupported ordinary shared cube context".into());
        }
        let stack = self.slots[slot];
        if matches!(crate::ordinary_loot264::plain_tool(stack),crate::loot_program264::PlainTool::Unknown) {
            self.progress=None;
            return Mining::Failed("Invalid ordinary shared tool stack".into());
        }
        let key = stack.map(|x| catalog().item(x.item).java_key.as_str());
        let ore=crate::ordinary_ores264::cube(cube.java_key()).is_some();
        let stochastic=crate::ordinary_stochastic_ore264::admitted(cube.java_key());
        if stochastic && (!world.stochastic_ore_geology||!self.stochastic_ore_rng.is_some_and(|rng|rng.valid())){
            self.progress=None;
            return Mining::Failed("Stochastic ore requires valid ordinary v16 world/RNG".into());
        }
        if ore && !world.ore_geology {
            self.progress=None;
            return Mining::Failed("Ordinary ore requires v15 world".into());
        }
        let verified_plan=if stochastic {crate::ordinary_stochastic_ore264::plan(cube.java_key(),stack)} else if ore {crate::ordinary_ores264::plan(cube.java_key(),stack)} else {ordinary_shared264::plan(cube,key,stack.map_or(0,|x|x.wear))};
        let plan = match verified_plan {
            Ok(p) => p,
            Err(e) => {
                self.progress = None;
                return Mining::Failed(e);
            }
        };
        let Ok(required) = u16::try_from(plan.ticks) else {
            self.progress = None;
            return Mining::Failed("Unsupported shared cube timing".into());
        };
        let work = TargetWork {
            cell,
            block: cube.java_key(),
            slot,
            held: stack.map(|x| x.item),
            slab: None,
        };
        let prior_progress = self.progress;
        let (now, required) = self.advance_work(work, ticks, grounded, required, Some(&plan));
        if now < required {
            return Mining::Progress(now, required);
        }
        let mut loot_receipt = None;
        // A full drop queue must not advance a random draw or wear the
        // tool. Work can resume when space is available. Every stochastic
        // result remains staged until the exact block edit succeeds.
        if stochastic && plan.can_harvest && self.drops.len()>=MAX_DROPS {
            return Mining::Progress(now,required);
        }
        let mut next_rng=self.stochastic_ore_rng;
        let resolved=if stochastic {
            crate::ordinary_stochastic_ore264::staged_drop(cube.java_key(),&plan,stack,
                self.stochastic_ore_rng.expect("validated stream"),&mut loot_receipt)
                .map(|(drop,rng)|{next_rng=Some(rng);drop})
        }else if ore {crate::ordinary_ores264::drop(cube.java_key(),&plan,stack,&mut loot_receipt)}else{ordinary_shared264::drop(cube,&plan,stack,&mut loot_receipt)};
        let drop = match resolved {
            Ok(x) => x,
            Err(e) => { self.progress=prior_progress; return Mining::Failed(e); }
        };
        if drop.is_some() && self.drops.len() >= MAX_DROPS {
            return Mining::Progress(now, required);
        }
        // Exact drop eligibility, capacity and wear have all been checked.
        if !world.set(cell, false) {
            self.progress = None;
            return Mining::Idle;
        }
        self.progress = None;
        if let Some((item, count)) = drop {
            self.drops.push(Drop {
                cell,
                item,
                count,
                age: 0,
            });
        }
        self.stochastic_ore_rng=next_rng;
        if plan.wear != 0 {
            let tool = self.slots[slot].as_mut().expect("verified held tool");
            tool.wear += plan.wear;
            if tool.wear >= plan.max_damage {
                self.slots[slot] = None;
            }
        }
        if let Some(receipt) = loot_receipt {
            eprintln!("{receipt}");
        }
        Mining::Broken
    }

    pub fn pickup(&mut self, pos: [f32; 3], ticks: u16) -> u16 {
        self.pickup_existing(pos, ticks, self.drops.len())
    }

    // Frame ticks elapsed before the edit. New drops are appended and must
    // wait a full pickup delay, even if the frame consumed multiple ticks.
    pub(crate) fn pickup_existing(&mut self, pos: [f32; 3], ticks: u16, existing: usize) -> u16 {
        self.advance_ground_drops(pos, ticks, existing, true)
    }

    /// A world tick still elapses while a container is open. Do not transfer
    /// items into the inventory under an editor's pending slot transaction.
    pub(crate) fn advance_ground_drops(&mut self, pos: [f32; 3], ticks: u16, mut existing: usize, collect: bool) -> u16 {
        let lifetime = self.has_death_lifecycle();
        if !collect && !lifetime { return 0; }
        let mut taken = 0;
        self.drops.retain_mut(|d| {
            if existing == 0 {
                return true;
            }
            existing -= 1;
            let previous_age = d.age;
            d.age = d.age.saturating_add(ticks).min(if lifetime { GROUND_ITEM_LIFETIME } else { PICKUP_DELAY });
            // At a constant frame position a multi-tick call is equivalent
            // to stepping each tick. Tick 5999 is live; 6000 cannot transfer.
            let eligible = if lifetime {
                ticks > 0 && previous_age < GROUND_ITEM_LIFETIME - 1 && d.age >= PICKUP_DELAY
            } else { d.age >= PICKUP_DELAY };
            let d2 = d
                .cell
                .into_iter()
                .zip(pos)
                .map(|(x, p)| (x as f32 + 0.5 - p).powi(2))
                .sum::<f32>();
            let radius = if d.item == Item::CobblestoneSlab {
                SLAB_PICKUP_RADIUS
            } else {
                PICKUP_RADIUS
            };
            if collect && eligible && d2 <= radius.powi(2) {
                // Merge across the whole accessible inventory before
                // occupying an empty slot. Practice has only the hotbar.
                let storage = if self.practice { &mut [][..] } else { &mut self.storage[..] };
                let left = Self::insert_across(&mut self.slots, storage, d.item, d.count);
                taken += u16::from(d.count - left);
                d.count = left;
            }
            if lifetime && d.age == GROUND_ITEM_LIFETIME && d.count > 0 {
                if std::env::var("ATOMIC_GUI_PROBE").as_deref() == Ok("1") {
                    eprintln!("Atomic ground drop expired: cell={:?} item={} age={GROUND_ITEM_LIFETIME}",d.cell,d.item.label());
                }
                return false;
            }
            d.count != 0
        });
        taken
    }

    pub fn save(&self, world: &World, path: &Path) -> Result<(), Failure> {
        let storage = self.storage_format
            || self
                .slots
                .iter()
                .flatten()
                .any(|slot| slot.item.is_compacted());
        let minerals = self.mineral_format
            || world.has_minerals()
            || self.drops.iter().any(|drop| drop.item.is_compacted());
        if (storage || minerals) && !self.practice {
            return Err(
                "Compact mineral items and cubes are only available in Ore practice".into(),
            );
        }
        let slabs = self.slab_format
            || !empty_storage(&self.storage)
            || !world.slabs.is_empty()
            || self
                .slots
                .iter()
                .flatten()
                .any(|stack| stack.item == Item::CobblestoneSlab)
            || self
                .drops
                .iter()
                .any(|drop| drop.item == Item::CobblestoneSlab);
        if slabs && self.practice {
            return Err("Ordinary Survival slabs must not be written into Mine".into());
        }
        let registry_items = self.registry_format
            || self
                .slots
                .iter()
                .chain(&self.storage)
                .flatten()
                .any(|s| matches!(s.item, Item::Named(_)))
            || self.drops.iter().any(|d| matches!(d.item, Item::Named(_)));
        if registry_items && self.practice {
            return Err("26.4 inventory cannot be written into an older practice world".into());
        }
        let thermal = !self.practice
            && (self.thermal_format
                || !self.thermal.is_empty()
                || self
                    .slots
                    .iter()
                    .chain(&self.storage)
                    .flatten()
                    .any(|s| s.item == Item::Furnace)
                || self.drops.iter().any(|d| d.item == Item::Furnace));
        let mut next = Save {
            version: if world.terrain.is_some()&&!self.practice{17}else if world.stochastic_ore_geology&&!self.practice{16}else if world.ore_geology&&!self.practice{15}else if world.deep_geology && !self.practice {
                14
            } else if self.shared_extended_format && !self.practice {
                13
            } else if self.shared_format && !self.practice {
                12
            } else if self.stations_format && !self.practice {
                11
            } else if self.iron_format && !self.practice {
                10
            } else if thermal {
                9
            } else if registry_items {
                8
            } else if slabs {
                7
            } else if minerals {
                6
            } else if storage {
                5
            } else if self.gate_format || world.has_gates() {
                4
            } else if self.processing_format {
                3
            } else if self.practice {
                2
            } else {
                1
            },
            world: if self.shared_format {
                world.document_shared_survival(self.shared_extended_format)
            } else {
                world.document()
            },
            slots: self.slots,
            selected_hotbar:self.selected_hotbar,
            storage: self.storage,
            drops: self.drops.clone(),
            equipped: self.equipped,
            stochastic_ore_rng:self.stochastic_ore_rng,
            vitals:self.vitals,
            air:self.air,
            life:self.life.clone(),
            slabs: world
                .slabs
                .iter()
                .map(|(&cell, &shape)| (cell, shape))
                .collect(),
            experience_total: self.experience_total,
            thermal: self.thermal.iter().map(|(c, f)| (*c, f.clone())).collect(),
            furnaces: self
                .furnaces
                .iter()
                .map(|(cell, state)| (*cell, *state))
                .collect(),
        };
        // A gameplay action must not allow the writer to create a save the
        // normal reader rejects. Validate this snapshot before reading or
        // writing a rollback, and recheck if retaining an older version
        // changes its final headers.
        Self::decode(next.clone(), self.practice, None)?;
        let checked_version = (next.version, next.world.version);
        if let Some(bytes) = read_existing_save(path, SAVE_LIMIT)? {
            let previous: Save = serde_json::from_slice(&bytes)?;
            if previous.world.terrain.as_ref().map(|t|(t.version,t.seed))!=next.world.terrain.as_ref().map(|t|(t.version,t.seed)){return Err("Cannot replace a different world identity".into())}
            if previous.life.is_some()!=next.life.is_some() {return Err("Cannot change seeded death lifecycle format".into());}
            if previous.vitals.is_some()!=next.vitals.is_some() {
                return Err("Cannot replace old or new seeded vitals format".into());
            }
            if previous.air.is_some()!=next.air.is_some(){return Err("Cannot replace old or new seeded air format".into());}
            let version = previous.world.version;
            let previous_format = previous.version;
            Self::decode(previous, self.practice, None)?;
            let upgrading_storage = previous_format < 5 && next.version == 5;
            let upgrading_minerals = previous_format < 6 && next.version == 6;
            let upgrading_slabs = previous_format < 7 && next.version == 7;
            if (previous_format>=14||next.version>=14)&&previous_format!=next.version {
                return Err("Geology worlds cannot replace or upgrade another world".into());
            }
            if matches!(previous_format,14|15|16|17) {
                next.version=previous_format;
                next.world=world.document_shared_survival(true);
            } else if previous_format == 13 {
                next.version = 13;
                next.world = world.document_shared_survival(true);
            } else if next.version == 13 {
                preserve_save_copy(path, &bytes, "pre-shared-v13")?;
            } else if previous_format == 12 {
                next.version = 12;
                next.world = world.document_shared_survival(false);
            } else if next.version == 12 {
                preserve_save_copy(path, &bytes, "pre-shared-v12")?;
            } else if previous_format == 11 {
                next.version = 11;
            } else if next.version == 11 {
                preserve_save_copy(path, &bytes, "pre-stations-v11")?;
            } else if previous_format == 10 {
                next.version = 10;
            } else if next.version == 10 {
                preserve_save_copy(path, &bytes, "pre-iron-v10")?;
            } else if previous_format == 9 {
                next.version = 9;
            } else if next.version == 9 {
                preserve_save_copy(path, &bytes, "pre-thermal-v9")?;
            } else if previous_format == 8 {
                next.version = 8;
            } else if next.version == 8 {
                preserve_save_copy(path, &bytes, "pre-registry-v8")?;
            } else if previous_format == 7 {
                next.version = 7;
            } else if upgrading_slabs {
                preserve_save_copy(path, &bytes, "pre-slab-v7")?;
            } else if previous_format == 6 {
                next.version = 6;
            } else if upgrading_minerals {
                preserve_save_copy(path, &bytes, "pre-minerals-v6")?;
            } else if previous_format == 5 {
                next.version = 5;
            } else if upgrading_storage {
                preserve_save_copy(path, &bytes, "pre-storage-v5")?;
            } else if previous_format == 4 {
                next.version = 4;
            } else if next.version == 4 {
                preserve_save_copy(path, &bytes, "pre-gates-v4")?;
            } else if previous_format == 3 {
                next.version = 3;
            } else if next.version == 3 {
                preserve_save_copy(path, &bytes, "pre-furnace-v3")?;
            }
            // The checked outer v4 migration owns the gate rollback copy.
            // Do not save an already v4 inventory under a rollback filename
            // when the first placed gate later upgrades only the inner world.
            if matches!(previous_format, 10 | 11)
                && next.version == previous_format
                && version < 3
                && next.world.version == 3
            {
                // A v10 starter can later gain its first horizontal log.
                // Keep the older exact inner-format rollback contract too;
                // the outer pre-iron copy is only for a real outer upgrade.
                preserve_before_state_upgrade(path, &bytes, version, &mut next.world)?;
            } else if matches!(next.version, 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17)
                || upgrading_slabs
                || previous_format == 7
                || upgrading_storage
                || upgrading_minerals
                || next.world.version == 5
                || version == 5
            {
                // The checked outer format owns rollback for mineral placement;
                // retain the new inner format after removing its last cube.
                next.world.version = next.world.version.max(version);
            } else if next.world.version < 4 {
                preserve_before_state_upgrade(path, &bytes, version, &mut next.world)?;
            }
        }
        if (next.version, next.world.version) != checked_version {
            Self::decode(next.clone(), self.practice, None)?;
        }
        if matches!(next.version,15|16|17) {
            let bytes=serde_json::to_vec(&next)?;
            if bytes.len() as u64>SAVE_LIMIT{return Err("Ordinary ore world exceeds save byte limit".into());}
            return crate::write_save_bytes(path,&bytes);
        }
        write_save(path, &next)
    }

    /// Same ordinary survival decoder as Play; absence, legacy and unknown
    /// identity are not silently treated as a fresh world.
    pub(super) fn verified_recreate_seed(path:&Path)->Result<i64,Failure>{
        let bytes=read_existing_save(path,SAVE_LIMIT)?.ok_or("Missing survival world")?;
        let d:Save=serde_json::from_slice(&bytes)?;
        if d.version!=17{return Err("Re-create requires a supported seeded survival save".into())}
        let (world,_)=Self::decode(d,false,None)?;
        world.terrain.as_ref().map(crate::exploration264::Terrain::seed).ok_or_else(||"Not a seeded survival save".into())
    }

    pub fn open(path: &Path) -> Result<(World, Self), Failure> {
        Self::open_mode(path, false, None)
    }

    pub fn open_mode(
        path: &Path,
        practice: bool,
        rules: Option<Arc<RuleSet>>,
    ) -> Result<(World, Self), Failure> {
        match read_existing_save(path, SAVE_LIMIT)? {
            Some(data) => Self::decode(serde_json::from_slice(&data)?, practice, rules),
            None if !practice => Self::new_ordinary(),
            None => Ok((
                Self::practice_world(),
                Self {
                    practice,
                    rules,
                    ..Self::new()
                },
            )),
        }
    }

    fn decode(
        d: Save,
        practice: bool,
        rules: Option<Arc<RuleSet>>,
    ) -> Result<(World, Self), Failure> {
        let valid_version = if practice {
            matches!(d.version, 2..=6)
        } else {
            matches!(d.version, 1 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17)
        };
        let processing = d.version >= 3 && practice;
        let gate_format = d.version >= 4 && practice;
        let storage_format = d.version >= 5 && practice;
        let mineral_format = d.version == 6 && practice;
        let registry_format = matches!(d.version, 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17) && !practice;
        let slab_format = matches!(d.version, 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17) && !practice;
        let thermal_format = matches!(d.version, 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17) && !practice;
        let iron_format = matches!(d.version, 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17) && !practice;
        let stations_format = matches!(d.version, 11 | 12 | 13 | 14 | 15 | 16 | 17) && !practice;
        let shared_format = matches!(d.version,12|13|14|15|16|17) && !practice;
        let shared_extended_format=matches!(d.version,13|14|15|16|17)&&!practice;
        let exploration=d.version==17&&!practice;
        let terrain_version=d.world.terrain.as_ref().map_or(0,|t|t.version);
        let drop_age_limit = if exploration && d.life.is_some() { GROUND_ITEM_LIFETIME - 1 } else { PICKUP_DELAY };
        let stochastic_ore_geology=matches!(d.version,16|17)&&!practice;
        let ore_geology=matches!(d.version,15|16)&&!practice;
        let geology=matches!(d.version,14|15|16|17)&&!practice;
        if !valid_version || (d.world.terrain.is_some()!=exploration)
            || d.selected_hotbar.is_some_and(|i|!exploration||terrain_version!=2||usize::from(i)>=SLOT_COUNT)
            || (!crate::armor264::empty(&d.equipped) && (!exploration || d.vitals.is_none() || !crate::armor264::valid(&d.equipped)))
            || d.life.as_ref().is_some_and(|l| !exploration || d.vitals.is_none_or(|v| !l.valid(v.view().health==0.,terrain_version) || v.view().health==0. && (d.experience_total!=0 || d.slots.iter().chain(&d.storage).chain(&d.equipped).any(Option::is_some))))
            || d.vitals.is_some_and(|v|!exploration || !v.valid())
            || d.air.is_some_and(|a|!exploration||d.vitals.is_none()||!a.valid())
            || (stochastic_ore_geology!=d.stochastic_ore_rng.is_some())
            || d.stochastic_ore_rng.is_some_and(|rng|!rng.valid())
            || (!slab_format && (!d.slabs.is_empty() || !empty_storage(&d.storage)))
            || d.slabs.len() > MAX_SLAB_RECORDS
            || (!gate_format && d.world.version == 4)
            || (!mineral_format && d.world.version == 5)
            || (!thermal_format && d.experience_total != 0)
            || d.thermal.len() > MAX_FURNACES
            || (!thermal_format && !d.thermal.is_empty())
            || (d.furnaces.len() > MAX_FURNACES || !processing && !d.furnaces.is_empty())
            || d.slots.iter().chain(d.storage.iter()).flatten().any(|s| {
                let i = catalog().item(s.item);
                (!registry_format && matches!(s.item, Item::Named(_)))
                    || (!practice
                        && !thermal_format
                        && matches!(s.item, Item::Coal | Item::RawIron))
                    || !processing && !thermal_format && Self::processing_item(s.item)
                    || !gate_format && s.item == Item::OakFenceGate
                    || !storage_format && s.item.is_compacted()
                    || !slab_format && s.item == Item::CobblestoneSlab
                    || s.count == 0
                    || s.count > i.stack_limit
                    || (i.durability == 0 && s.wear != 0
                        || i.durability > 0 && s.wear >= i.durability)
            })
            || d.drops.len() > MAX_DROPS
            || d.drops.iter().any(|d| {
                (!registry_format && matches!(d.item, Item::Named(_)))
                    || !(if exploration{crate::exploration264::within_version(terrain_version,d.cell)}else{World::allowed_for(d.cell,geology,ore_geology)})
                    || d.age > drop_age_limit
                    || d.count == 0
                    || if d.item == Item::CobblestoneSlab {
                        !slab_format || d.count > 2
                    } else {
                        d.count != 1 && !(stochastic_ore_geology&&crate::ordinary_stochastic_ore264::valid_count(d.item,d.count))
                    }
                    || !processing && !thermal_format && Self::processing_item(d.item)
                    || !gate_format && d.item == Item::OakFenceGate
                    || (!mineral_format && d.item.is_compacted())
                    || (!practice
                        && !thermal_format
                        && matches!(d.item, Item::Coal | Item::RawIron))
            })
            || (!practice
                && d.world.materials.iter().any(|(_, m)| {
                    (*m == Material::CoalOre&&!ore_geology) || (*m == Material::IronOre && !iron_format)
                }))
        {
            return Err("Unsupported survival save version or inventory".into());
        }
        let mut world = if practice {
            World::from_mine_document(d.world)?
        } else if exploration {
            World::decode_document(d.world,crate::WorldFormat::ExplorationSurvival)?
        } else if shared_format {
            World::from_shared_survival_document(d.world,shared_extended_format,geology,ore_geology,stochastic_ore_geology)?
        } else if stations_format {
            World::from_station_document(d.world)?
        } else {
            World::from_document(d.world)?
        };
        for (cell, shape) in d.slabs {
            if !world.allowed(cell)
                || (world.terrain.is_none() && cell[1] < 1)
                || world.material(cell) != Some(Material::Cobblestone)
                || world.slabs.insert(cell, shape).is_some()
            {
                return Err("Invalid or duplicated ordinary slab state".into());
            }
        }
        let mut furnaces = BTreeMap::new();
        if processing {
            let rule = FurnaceRule::practice();
            for (cell, state) in d.furnaces {
                if world.material(cell) != Some(Material::Furnace)
                    || !state.valid(rule)
                    || furnaces.insert(cell, state).is_some()
                {
                    return Err("Invalid furnace record; original save was not changed".into());
                }
            }
        }
        let mut thermal = BTreeMap::new();
        for (cell, state) in d.thermal {
            if world
                .material(cell)
                .and_then(crate::ordinary_stations264::station)
                != Some(state.station())
                || (!stations_format && state.station() != ThermalStation::Furnace)
                || state.valid().is_err()
                || thermal.insert(cell, state).is_some()
            {
                return Err("Invalid thermal furnace record; original save was not changed".into());
            }
        }
        if world.cells().any(|cell| {
            world
                .material(cell)
                .and_then(crate::ordinary_stations264::station)
                .is_some()
                && !furnaces.contains_key(&cell)
                && !thermal.contains_key(&cell)
        }) {
            return Err("Missing furnace state; original save was not changed".into());
        }
        Ok((
            world,
            Self {
                slots: d.slots,
                selected_hotbar:d.selected_hotbar,
                storage: d.storage,
                drops: d.drops,
                equipped: d.equipped,
                progress: None,
                practice,
                rules,
                furnaces,
                thermal,
                thermal_format,
                iron_format,
                stations_format,
                shared_format,
                shared_extended_format,
                stochastic_ore_rng:d.stochastic_ore_rng,
                vitals:d.vitals,
                air:d.air,
                life:d.life,
                experience_total: d.experience_total,
                processing_format: processing,
                gate_format,
                storage_format,
                mineral_format,
                slab_format,
                registry_format,
            },
        ))
    }
}

#[cfg(test)]
#[path = "stochastic_ore_host_tests.rs"]
mod stochastic_ore_host_tests;

#[cfg(test)]
#[path = "ground_drop_clock_tests.rs"]
mod ground_drop_clock_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::furnace::FurnaceSlot;
    use crate::hit;


    #[test]
    fn recreate_verified_survival_seed_never_clones_play_state(){
        let dir=tempfile::tempdir().unwrap();
        let original=dir.path().join("source.json");
        let copy=dir.path().join("new.json");
        let (mut w,mut s)=Survival::for_exploration(i64::MIN).unwrap();
        let cell=(1..159).rev().map(|y|[7,y,0]).find(|c|!w.solid(*c)).unwrap();
        assert!(w.place(cell,Material::Wood));
        s.add(Item::Stick,3);
        s.save(&w,&original).unwrap();let source=std::fs::read(&original).unwrap();
        let seed=crate::World::verified_recreate_seed(&original,true).unwrap();
        assert_eq!(seed,i64::MIN);
        crate::survival_app::write_exploration_world(&copy,seed).unwrap();
        let (mut cloned,state)=Survival::open(&copy).unwrap();
        assert!(!cloned.solid(cell));assert_eq!(state.count(Item::Stick),0);
        let other=(1..159).rev().map(|y|[8,y,0]).find(|c|!cloned.solid(*c)).unwrap();
        assert!(cloned.place(other,Material::Wood));state.save(&cloned,&copy).unwrap();
        assert_eq!(std::fs::read(&original).unwrap(),source);
        let (original_world,original_state)=Survival::open(&original).unwrap();
        assert!(original_world.solid(cell));assert_eq!(original_state.count(Item::Stick),3);
    }
    #[test]
    fn seeded_air_natural_walk_save_drown_and_recover(){
        use macroquad::prelude::{Vec3,vec3};
        use crate::movement::Player;
        use atomic_voxelgen::block::WATER;
        let (mut w,mut s)=Survival::for_exploration(42).unwrap();
        let mut p=Player::spawn(&w);
        let (yaw,_)=crate::exploration264::opening_angles(&w,p.eye());
        let theta=yaw+std::f32::consts::TAU/16.;
        let direction=vec3(theta.sin(),0.,-theta.cos());
        assert_eq!(s.air_supply(),Some(300));assert_eq!(s.air_meter(&w,&p),None);
        let mut entered=false;
        for t in 0..180{
            s.advance_vitals_player(&mut p,&w,direction,t%12==0,0.05);
            s.tick_air(&w,&p,1);
            if air264::submerged(&w,&p){
                eprintln!("Natural entry seed=42 yaw={theta} tick={t} feet={:?}",p.position());
                assert!(s.air_supply().unwrap()<300);entered=true;break
            }
        }
        assert!(entered,"real player did not enter natural water");
        for _ in 0..40{
            s.advance_vitals_player(&mut p,&w,Vec3::ZERO,false,0.05);
            s.tick_air(&w,&p,1);
        }
        assert!(air264::submerged(&w,&p));
        let initial=s.air_supply().unwrap();
        assert!(initial<300&&initial>0);assert_eq!(s.air_meter(&w,&p),Some(initial));
        // Recovery flight disables the mechanic and meter, without silently
        // altering the saved air level; return to ordinary walking afterwards.
        p.flying=true;s.tick_air(&w,&p,320);
        assert_eq!(s.air_meter(&w,&p),None);assert_eq!(s.air_supply(),Some(initial));
        p.flying=false;

        p.remember(&mut w,theta,0.);
        let temp=tempfile::tempdir().unwrap();let path=temp.path().join("natural-air.json");
        s.save(&w,&path).unwrap();let bytes=std::fs::read(&path).unwrap();
        let (opened,reopened)=Survival::open(&path).unwrap();
        let mut p=Player::for_opened_world(&opened);let (mut w,mut s)=(opened,reopened);
        assert_eq!(s.air_meter(&w,&p),Some(initial));
        s.save(&w,&path).unwrap();assert_eq!(bytes,std::fs::read(&path).unwrap());
        let hp=s.vitals().unwrap().health;
        eprintln!("Natural submerged seed=42 air={initial} hp={hp} feet={:?}",p.position());
        assert!(hp>2.);
        for _ in 0..initial+19 {
            s.advance_vitals_player(&mut p,&w,Vec3::ZERO,false,0.05);
            s.tick_air(&w,&p,1);
        }
        assert_eq!(s.air_supply(),Some(-19));assert_eq!(s.vitals().unwrap().health,hp);
        s.tick_air(&w,&p,1);
        assert_eq!(s.air_supply(),Some(0));assert_eq!(s.vitals().unwrap().health,hp-2.);
        // Jump and walk the reverse route onto a real dry cell. No fly or
        // manually moved player, no alteration of the terrain.
        let mut dry=false;
        for rev in 0..160{
            s.advance_vitals_player(&mut p,&w,-direction,rev%8==0,0.05);
            s.tick_air(&w,&p,1);
            let foot=p.position().floor().as_ivec3().to_array();
            if !air264::submerged(&w,&p)&&!matches!(w.block_at(foot),Some(crate::BlockAt::Native(WATER,_))){
                eprintln!("Natural exit seed=42 ticks={rev} feet={:?}",p.position());
                dry=true;break
            }
        }
        assert!(dry,"the real player could not return to air/dry land");
        for _ in 0..80 {
            s.advance_vitals_player(&mut p,&w,Vec3::ZERO,false,0.05);
            s.tick_air(&w,&p,1);
        }
        assert_eq!(s.air_meter(&w,&p),None);assert_eq!(s.air_supply(),Some(300));
        p.remember(&mut w,theta,0.);s.save(&w,&path).unwrap();
        let (_,last)=Survival::open(&path).unwrap();assert_eq!(last.air_supply(),Some(300));
    }

    #[test]
    fn seeded_air_missing_and_invalid_save_fields_preserve_v17(){
        let (w,s)=Survival::for_exploration(42).unwrap();
        let dir=tempfile::tempdir().unwrap();let path=dir.path().join("old-seeded.json");
        s.save(&w,&path).unwrap();
        let mut doc:Save=serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        doc.air=None;
        let old=serde_json::to_vec(&doc).unwrap();std::fs::write(&path,&old).unwrap();
        let (legacy_world,mut legacy)=Survival::open(&path).unwrap();
        let player=crate::movement::Player::spawn(&legacy_world);
        legacy.tick_air(&legacy_world,&player,320);
        assert_eq!(legacy.air_supply(),None);assert_eq!(legacy.air_meter(&legacy_world,&player),None);
        legacy.save(&legacy_world,&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(),old);
        assert!(s.save(&w,&path).is_err());assert_eq!(std::fs::read(&path).unwrap(),old);
        for invalid in [-20,301]{
            let mut bad=serde_json::to_value(&doc).unwrap();bad["air"]=serde_json::json!(invalid);
            std::fs::write(&path,serde_json::to_vec(&bad).unwrap()).unwrap();
            assert!(Survival::open(&path).is_err());
        }
        let (old_w,old_s)=Survival::new_ordinary_v16().unwrap();
        let old_path=dir.path().join("old16.json");old_s.save(&old_w,&old_path).unwrap();
        let mut bad:serde_json::Value=serde_json::from_slice(&std::fs::read(&old_path).unwrap()).unwrap();
        bad["air"]=serde_json::json!(300);std::fs::write(&old_path,serde_json::to_vec(&bad).unwrap()).unwrap();
        assert!(Survival::open(&old_path).is_err());
    }
    #[test]
    fn seeded_vitals_actual_dry_fall_regeneration_and_save_reopen() {
        use macroquad::prelude::Vec3;
        use crate::movement::Player;
        let (mut w,mut s)=Survival::for_exploration(42).unwrap();
        let mut player=Player::spawn(&w);
        let spawn=player.position();
        // Controlled test fixture above the real generated spawn floor;
        // movement and landing are ordinary runtime calls, not direct hurt.
        w.terrain.as_mut().unwrap().pose=Some(crate::exploration264::SavedPose{
            feet:(spawn+Vec3::Y*8.).to_array(),yaw:0.,pitch:0.,flying:false});
        player=Player::for_opened_world(&w);
        for _ in 0..100 {
            s.advance_vitals_player(&mut player,&w,Vec3::ZERO,false,0.05);
            if crate::survival_app::dry_grounded(&player,&w) { break; }
        }
        assert!(crate::survival_app::dry_grounded(&player,&w));
        let damaged=s.vitals().unwrap();
        assert_eq!(damaged.health,15.);
        for _ in 0..80 { s.tick_vitals(1); }
        let healed=s.vitals().unwrap();
        assert!(healed.health>damaged.health);
        assert!(healed.saturation<damaged.saturation);
        let old_exhaustion=healed.exhaustion;
        // A real jump accepted by the collision controller incurs exhaustion.
        s.advance_vitals_player(&mut player,&w,Vec3::ZERO,true,0.05);
        assert!(s.vitals().unwrap().exhaustion>old_exhaustion);
        for _ in 0..100 {
            s.advance_vitals_player(&mut player,&w,Vec3::ZERO,false,0.05);
            if crate::survival_app::dry_grounded(&player,&w) { break; }
        }
        player.remember(&mut w,0.,0.);
        let temp=tempfile::tempdir().unwrap();
        let path=temp.path().join("seed42.json");
        s.save(&w,&path).unwrap();
        let data=std::fs::read(&path).unwrap();
        let (opened,reopened)=Survival::open(&path).unwrap();
        assert_eq!(s.vitals.unwrap(),reopened.vitals.unwrap());
        reopened.save(&opened,&path).unwrap();
        assert_eq!(data,std::fs::read(&path).unwrap());
    }

    #[test]
    fn seeded_vitals_natural_walk_off_seed42_cliff() {
        use macroquad::prelude::{Vec3,vec3};
        let (w,mut s)=Survival::for_exploration(42).unwrap();
        let mut p=crate::movement::Player::spawn(&w);
        let (yaw,_)=crate::exploration264::opening_angles(&w,p.eye());
        let right=vec3(yaw.sin(),0.,-yaw.cos()).cross(Vec3::Y);
        for _ in 0..74 {s.advance_vitals_player(&mut p,&w,right,false,1./60.);}
        for _ in 0..100 {s.advance_vitals_player(&mut p,&w,Vec3::ZERO,false,1./60.);}
        let v=s.vitals().unwrap();
        eprintln!("Unmodified seed 42 landing: {:?}, {:?}",p.position(),v);
        assert!(crate::survival_app::dry_grounded(&p,&w));
        assert!(v.health<20. && v.health>0.);
        s.tick_vitals(80);
        let recovered=s.vitals().unwrap();
        assert!(recovered.health>v.health && recovered.saturation<v.saturation);
        s.tick_vitals(400);
        assert!(s.vitals().unwrap().food<20);
    }

    #[test]
    fn seeded_vitals_real_mine_completed_only_exhaustion() {
        let (mut w,mut s)=Survival::for_exploration(42).unwrap();
        let p=crate::movement::Player::spawn(&w);
        let mut c=p.position().floor().as_ivec3().to_array(); c[1]-=1;
        assert!(w.material(c).is_some());
        assert_eq!(s.mine_with_grounded(&mut w,Some(c),false,0,100,true),Mining::Idle);
        assert_eq!(s.vitals().unwrap().exhaustion,0.);
        assert_eq!(s.mine_with_grounded(&mut w,Some(c),true,0,300,true),Mining::Broken);
        assert_eq!(s.vitals().unwrap().exhaustion,0.005);
        assert_eq!(s.mine_with_grounded(&mut w,Some(c),true,0,300,true),Mining::Idle);
        assert_eq!(s.vitals().unwrap().exhaustion,0.005);
    }

    #[test]
    fn seeded_vitals_absent_historical_formats_and_invalid_ranges() {
        let temp=tempfile::tempdir().unwrap();
        let path=temp.path().join("seed42.json");
        let (w,s)=Survival::for_exploration(42).unwrap();
        s.save(&w,&path).unwrap();
        let mut doc:Save=serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        doc.vitals=None;
        doc.air=None;
        doc.life=None; // Historical seeded schema predates both optional systems.
        let before=serde_json::to_vec(&doc).unwrap();
        std::fs::write(&path,&before).unwrap();
        let (old,mut legacy)=Survival::open(&path).unwrap();
        assert!(legacy.vitals().is_none());
        legacy.tick_vitals(160);
        legacy.save(&old,&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(),before);
        assert!(s.save(&old,&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),before);
        let mut invalid=serde_json::to_value(&doc).unwrap();
        invalid["vitals"]=serde_json::json!({"health":21,"food":20,"saturation":5,"exhaustion":0,"timer":0,"fall_distance":0});
        std::fs::write(&path,serde_json::to_vec(&invalid).unwrap()).unwrap();
        assert!(Survival::open(&path).is_err());
        let (w16,s16)=Survival::new_ordinary_v16().unwrap();
        assert!(s16.vitals().is_none());
        let v16=temp.path().join("world16.json");
        s16.save(&w16,&v16).unwrap();
        let mut old_doc:Save=serde_json::from_slice(&std::fs::read(&v16).unwrap()).unwrap();
        old_doc.vitals=s.vitals;
        std::fs::write(&v16,serde_json::to_vec(&old_doc).unwrap()).unwrap();
        assert!(Survival::open(&v16).is_err());
    }

    #[test]
    fn practice_furnace_old_save_backup_and_resume_exact_progress() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("mine-practice.json");
        let (mut w, mut s) = Survival::open_practice(&path).unwrap();
        s.save(&w, &path).unwrap();
        let original = std::fs::read(&path).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&original).unwrap()["version"],
            2
        );

        s.add(Item::Cobblestone, 7);
        assert!(s.craft(5, Station::Workbench).is_err());
        assert_eq!(s.count(Item::Cobblestone), 7);
        s.add(Item::Cobblestone, 1);
        assert!(s.craft(5, Station::Hands).is_err());
        s.craft(5, Station::Workbench).unwrap();
        let slot = s
            .slots
            .iter()
            .position(|v| v.is_some_and(|x| x.item == Item::Furnace))
            .unwrap();
        let cell = [1, 1, 2];
        assert!(s.place_against(&mut w, cell, [1, 0, 2], slot));
        assert_eq!(w.material(cell), Some(Material::Furnace));
        assert!(
            s.furnace_transfer(cell, FurnaceSlot::RawIron, true)
                .is_err()
        );
        s.add(Item::RawIron, 1);
        s.add(Item::Coal, 1);
        s.furnace_transfer(cell, FurnaceSlot::RawIron, true)
            .unwrap();
        s.furnace_transfer(cell, FurnaceSlot::Coal, true).unwrap();
        s.tick_furnaces(199);
        assert_eq!(s.furnace(cell).unwrap().cooking(), 199);
        assert_eq!(s.furnace(cell).unwrap().count(FurnaceSlot::Ingot), 0);
        s.save(&w, &path).unwrap();
        assert_eq!(
            std::fs::read(temp.path().join("mine-practice.pre-furnace-v3.json")).unwrap(),
            original
        );

        let (mut w, mut s) = Survival::open_practice(&path).unwrap();
        assert_eq!(s.furnace(cell).unwrap().cooking(), 199);
        assert!(matches!(
            s.mine(&mut w, Some(cell), true, 0, 999),
            Mining::Failed(_)
        ));
        s.tick_furnaces(1);
        assert_eq!(s.furnace(cell).unwrap().burn(), 1400);
        assert_eq!(s.furnace(cell).unwrap().count(FurnaceSlot::Ingot), 1);
        s.furnace_transfer(cell, FurnaceSlot::Ingot, false).unwrap();
        assert_eq!(s.count(Item::IronIngot), 1);
        s.save(&w, &path).unwrap();

        let (_, s) = Survival::open_practice(&path).unwrap();
        assert_eq!(s.count(Item::IronIngot), 1);
        assert_eq!(s.furnace(cell).unwrap().burn(), 1400);
        assert_eq!(
            std::fs::read(temp.path().join("mine-practice.pre-furnace-v3.json")).unwrap(),
            original
        );
    }
    #[test]
    fn furnace_rejects_bad_state_and_a_full_hotbar_without_losing_items() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("mine-practice.json");
        let (mut w, mut s) = Survival::open_practice(&path).unwrap();
        s.add(Item::Furnace, 1);
        let cell = [1, 1, 2];
        assert!(s.place_against(&mut w, cell, [1, 0, 2], 0));
        s.add(Item::RawIron, 1);
        s.add(Item::Coal, 1);
        s.furnace_transfer(cell, FurnaceSlot::RawIron, true)
            .unwrap();
        s.furnace_transfer(cell, FurnaceSlot::Coal, true).unwrap();
        s.tick_furnaces(200);
        let untouched = *s.furnace(cell).unwrap();
        s.slots.fill(Some(Stack {
            item: Item::Cobblestone,
            count: 64,
            wear: 0,
        }));
        assert!(s.furnace_transfer(cell, FurnaceSlot::Ingot, false).is_err());
        assert_eq!(s.furnace(cell), Some(&untouched));
        s.save(&w, &path).unwrap();
        let source = std::fs::read(&path).unwrap();
        for field in ["missing", "bad_ticks", "duplicate", "future_version"] {
            let mut raw = serde_json::from_slice::<serde_json::Value>(&source).unwrap();
            match field {
                "missing" => raw["furnaces"] = serde_json::json!([]),
                "bad_ticks" => raw["furnaces"][0][1]["burn"] = serde_json::json!(9000),
                "duplicate" => {
                    raw["furnaces"] = serde_json::json!([raw["furnaces"][0], raw["furnaces"][0]])
                }
                _ => raw["version"] = serde_json::json!(255),
            }
            let changed = serde_json::to_vec(&raw).unwrap();
            std::fs::write(&path, &changed).unwrap();
            assert!(Survival::open_practice(&path).is_err(), "{field}");
            assert!(s.save(&w, &path).is_err(), "{field}");
            assert_eq!(std::fs::read(&path).unwrap(), changed);
        }
    }

    #[test]
    fn reserved_grid_wrong_shape_and_overbooking_never_change_live_hotbar() {
        let temp = tempfile::tempdir().unwrap();
        let (_, mut s) = Survival::open_practice(&temp.path().join("practice.json")).unwrap();
        s.add(Item::Cobblestone, 3);
        s.add(Item::Stick, 2);
        let c = Some(Item::Cobblestone);
        let stick = Some(Item::Stick);
        let inventory = s.slots;
        let wrong = [[c; 3], [stick, None, None], [None, stick, None]];
        assert!(
            s.craft_reserved_shape(wrong, Station::Workbench, Item::StonePickaxe)
                .is_err()
        );
        let shape = [[c; 3], [None, stick, None], [None, stick, None]];
        assert!(
            s.craft_reserved_shape(shape, Station::Hands, Item::StonePickaxe)
                .is_err()
        );
        assert_eq!(s.slots, inventory);
        s.craft_reserved_shape(shape, Station::Workbench, Item::StonePickaxe)
            .unwrap();
        assert_eq!(s.count(Item::StonePickaxe), 1);
        assert_eq!(s.count(Item::Stick), 0);
        assert_eq!(s.count(Item::Cobblestone), 0);
        let before = s.slots;
        assert!(
            s.craft_reserved_shape(shape, Station::Workbench, Item::StonePickaxe)
                .is_err()
        );
        assert_eq!(s.slots, before);
    }

    fn recipe(s: &mut Survival, recipe: usize, station: Station) {
        s.craft(recipe, station).unwrap();
    }
    fn wood_inv() -> Survival {
        let mut s = Survival::new();
        assert_eq!(s.add(Item::Log, 3), 0);
        s
    }
    #[test]
    fn log_to_stone_path_is_reachable_from_default_spawn() {
        let mut w = Survival::starter_world();
        let mut s = Survival::new();
        let origin = [0.5, 2.62, 5.5];
        let f = [0., -0.55_f32.sin(), -0.55_f32.cos()];
        let feet = [0.5, 1.0, 5.5];
        for _ in 0..3 {
            let (cell, _) = hit(&w, origin, f, 5.).unwrap();
            assert_eq!(w.material(cell), Some(Material::Wood), "{cell:?}");
            assert_eq!(s.mine(&mut w, Some(cell), true, 0, 60), Mining::Broken);
        }
        assert_eq!(s.pickup(feet, 9), 0);
        assert_eq!(s.count(Item::Log), 0);
        assert_eq!(s.pickup(feet, 1), 3);
        assert_eq!(s.count(Item::Log), 3);
        for _ in 0..3 {
            recipe(&mut s, 0, Station::Hands);
        }
        assert_eq!(s.count(Item::Planks), 12);
        recipe(&mut s, 1, Station::Hands);
        recipe(&mut s, 2, Station::Hands);
        assert!(s.craft(3, Station::Hands).is_err());
        let Some((stone, Some(table))) = hit(&w, origin, f, 5.) else {
            panic!()
        };
        assert_eq!(w.material(stone), Some(Material::Stone));
        let table_slot = s
            .slots
            .iter()
            .position(|v| v.is_some_and(|x| x.item == Item::Workbench))
            .unwrap();
        assert!(s.place_against(&mut w, table, stone, table_slot));
        assert_eq!(hit(&w, origin, f, 5.).unwrap().0, table);
        assert_eq!(w.material(table), Some(Material::CraftingTable));
        recipe(&mut s, 3, Station::Workbench);
        let pick = s
            .slots
            .iter()
            .position(|v| v.is_some_and(|x| x.item == Item::WoodenPickaxe))
            .unwrap();
        assert_eq!(s.mine(&mut w, Some(table), true, 8, 75), Mining::Broken);
        assert_eq!(s.pickup(feet, 10), 1);
        assert_eq!(s.count(Item::Workbench), 1);
        assert_eq!(
            s.mine(&mut w, Some(stone), true, pick, 22),
            Mining::Progress(22, 23)
        );
        assert_eq!(s.mine(&mut w, Some(stone), true, pick, 1), Mining::Broken);
        assert_eq!(s.slots[pick].unwrap().wear, 1);
        assert_eq!(s.pickup(feet, 10), 1);
        assert_eq!(s.count(Item::Cobblestone), 1);
    }
    #[test]
    fn hand_stone_does_not_drop_and_mining_cancels_on_target_change_or_release() {
        let mut w = World::starter();
        let mut s = Survival::new();
        let a = [0, 1, 0];
        let b = [1, 1, 0];
        assert!(w.place(a, Material::Stone));
        assert!(w.place(b, Material::Stone));
        assert_eq!(
            s.mine(&mut w, Some(a), true, 0, 149),
            Mining::Progress(149, 150)
        );
        assert_eq!(
            s.mine(&mut w, Some(b), true, 0, 1),
            Mining::Progress(1, 150)
        );
        assert_eq!(s.mine(&mut w, Some(b), false, 0, 10), Mining::Idle);
        assert_eq!(
            s.mine(&mut w, Some(b), true, 0, 1),
            Mining::Progress(1, 150)
        );
        assert_eq!(s.mine(&mut w, Some(b), true, 0, 149), Mining::Broken);
        assert!(s.drops.is_empty());
        assert!(w.solid(a));
    }
    #[test]
    fn last_tool_use_still_drops_stone_and_drop_is_not_collected_from_afar() {
        let mut w = World::starter();
        let mut s = Survival::new();
        s.slots[0] = Some(Stack {
            item: Item::WoodenPickaxe,
            count: 1,
            wear: 58,
        });
        let pos = [0, 1, 0];
        assert!(w.place(pos, Material::Stone));
        assert_eq!(s.mine(&mut w, Some(pos), true, 0, 23), Mining::Broken);
        assert_eq!(s.slots[0], None);
        assert_eq!(s.pickup([10., 10., 10.], 100), 0);
        assert_eq!(s.pickup([0.5, 1.0, 0.5], 0), 1);
        assert_eq!(s.count(Item::Cobblestone), 1);
    }
    #[test]
    fn stack_limit_and_failed_recipe_are_atomic() {
        let mut s = wood_inv();
        assert_eq!(s.add(Item::Log, 62), 0);
        assert_eq!(s.slots[0].unwrap().count, 64);
        assert_eq!(s.slots[1].unwrap().count, 1);
        let old = s.slots;
        assert!(s.craft(99, Station::Workbench).is_err());
        assert!(s.craft(3, Station::Workbench).is_err());
        assert_eq!(old, s.slots);
        let mut full = Survival::new();
        full.slots = [Some(Stack {
            item: Item::Log,
            count: 64,
            wear: 0,
        }); 9];
        assert!(full.craft(0, Station::Hands).is_err());
        assert_eq!(full.slots[0].unwrap().count, 64);
    }
    #[test]
    fn saved_survival_round_trips_and_legacy_world_does_not_change() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = wood_inv();
        let mut w = World::starter();
        assert!(w.place([0, 1, 0], Material::Stone));
        let path = tmp.path().join("survival.json");
        recipe(&mut s, 0, Station::Hands);
        s.slots[2] = Some(Stack {
            item: Item::WoodenPickaxe,
            count: 1,
            wear: 58,
        });
        s.mine(&mut w, Some([0, 1, 0]), true, 0, 150);
        s.save(&w, &path).unwrap();
        let (loaded, data) = Survival::open(&path).unwrap();
        assert_eq!(data.slots, s.slots);
        assert!(!loaded.solid([0, 1, 0]));
        let legacy = tmp.path().join("default.json");
        let p = br#"{"version":1,"blocks":[[0,0,5]]}"#;
        std::fs::write(&legacy, p).unwrap();
        assert!(World::open(&legacy).unwrap().solid([0, 0, 5]));
        assert!(Survival::open(&legacy).is_err());
        assert_eq!(std::fs::read(legacy).unwrap(), p);
        let source = std::fs::read_to_string(&path).unwrap();
        let invalid = source.replace("\"wear\":58", "\"wear\":59");
        std::fs::write(&path, &invalid).unwrap();
        assert!(Survival::open(&path).is_err());
        assert!(s.save(&w, &path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), invalid);
    }
    #[test]
    fn sideways_log_has_same_drop_and_is_saved_with_inventory_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("survival.json");
        let mut s = Survival::new();
        let mut w = World::starter();
        let cell = [-2, 1, -3];
        let anchor = [-2, 1, -2];
        assert!(w.place(anchor, Material::Stone));
        assert_eq!(s.add(Item::Log, 2), 0);
        s.save(&w, &path).unwrap();
        let base = std::fs::read(&path).unwrap();
        assert!(s.place_against(&mut w, cell, anchor, 0));
        s.save(&w, &path).unwrap();
        assert_eq!(
            std::fs::read(dir.path().join("survival.pre-v3.json")).unwrap(),
            base
        );
        let (mut w, mut s) = Survival::open(&path).unwrap();
        assert_eq!(w.wood_axis(cell), Some(crate::Axis::Z));
        assert_eq!(s.count(Item::Log), 1);
        assert_eq!(
            s.mine(&mut w, Some(cell), true, 1, 59),
            Mining::Progress(59, 60)
        );
        assert_eq!(s.mine(&mut w, Some(cell), true, 1, 1), Mining::Broken);
        assert_eq!(s.pickup([-1.5, 1.1, -2.5], 10), 1);
        assert_eq!(s.count(Item::Log), 2);
        assert!(w.solid(anchor));
        assert!(w.wood_axis(cell).is_none());
    }
    #[test]
    fn harvesting_any_log_axis_returns_the_same_stack() {
        let mut world = World::starter();
        let mut s = Survival::new();
        let anchor = [3, 1, 3];
        assert!(world.place(anchor, Material::Stone));
        for (cell, axis) in [
            ([4, 1, 3], crate::Axis::X),
            ([3, 2, 3], crate::Axis::Y),
            ([3, 1, 4], crate::Axis::Z),
        ] {
            assert!(world.place_against(cell, anchor, Material::Wood));
            assert_eq!(world.wood_axis(cell), Some(axis));
            assert_eq!(
                s.mine(&mut world, Some(cell), true, 8, 59),
                Mining::Progress(59, 60)
            );
            assert_eq!(s.mine(&mut world, Some(cell), true, 8, 1), Mining::Broken);
        }
        assert_eq!(s.pickup([3.5, 1.5, 3.5], 10), 3);
        assert_eq!(
            s.slots[0],
            Some(Stack {
                item: Item::Log,
                count: 3,
                wear: 0
            })
        );
    }
}

#[cfg(test)]
mod practice_tests {
    use super::*;

    fn item(s: &str) -> Item {
        serde_json::from_str(&format!("\"atomic:{s}\"")).expect("registered practice item")
    }
    fn block(s: &str) -> Material {
        serde_json::from_str(&format!("\"{s}\"")).expect("registered practice material")
    }
    fn practice() -> (World, Survival) {
        let root = tempfile::tempdir().unwrap();
        Survival::open_practice(&root.path().join("mine-practice.json")).unwrap()
    }
    #[test]
    fn new_practice_has_ore_and_legacy_world_has_no_ore_injection() {
        let d = tempfile::tempdir().unwrap();
        let legacy = d.path().join("survival.json");
        let w = Survival::starter_world();
        Survival::new().save(&w, &legacy).unwrap();
        let before = std::fs::read(&legacy).unwrap();
        let (_, legacy_state) = Survival::open(&legacy).unwrap();
        assert_eq!(legacy_state.count(Item::Log), 0);
        assert_eq!(w.material([0, 0, 1]), Some(Material::Grass));
        let fresh = d.path().join("mine-practice.json");
        let (w, s) = Survival::open_practice(&fresh).unwrap();
        assert_eq!(w.material([0, 0, 1]), Some(block("coal_ore")));
        assert_eq!(w.material([1, 0, 1]), Some(block("iron_ore")));
        s.save(&w, &fresh).unwrap();
        assert_eq!(std::fs::read(&legacy).unwrap(), before);
        assert!(Survival::open(&fresh).is_err());
        assert!(Survival::open_practice(&legacy).is_err());
    }
    #[test]
    fn only_a_workbench_and_enough_cobble_and_sticks_craft_stone_pickaxe() {
        let (_, mut p) = practice();
        let pick = item("stone_pickaxe");
        assert_eq!(p.add(Item::Cobblestone, 3), 0);
        assert_eq!(p.add(Item::Stick, 2), 0);
        let before = p.slots;
        assert!(p.craft(4, Station::Hands).is_err());
        assert_eq!(p.slots, before);
        p.craft(4, Station::Workbench).unwrap();
        assert_eq!(p.count(pick), 1);
        assert_eq!(p.count(Item::Stick), 0);
        assert_eq!(p.count(Item::Cobblestone), 0);
        assert!(p.craft(4, Station::Workbench).is_err());
        assert!(Survival::new().craft(4, Station::Workbench).is_err());
    }
    #[test]
    fn wooden_can_harvest_coal_but_needs_at_least_stone_for_iron() {
        let (mut w, mut p) = practice();
        assert_eq!(p.add(Item::WoodenPickaxe, 1), 0);
        let coal = [0, 0, 1];
        let iron = [1, 0, 1];
        let other_iron = [2, 0, 1];
        let hand_coal = [-1, 0, 1];
        assert_eq!(p.mine(&mut w, Some(coal), true, 0, 45), Mining::Broken);
        assert_eq!(
            p.mine(&mut w, Some(iron), true, 0, 23),
            Mining::Progress(23, 150)
        );
        assert_eq!(p.mine(&mut w, Some(iron), false, 0, 1), Mining::Idle);
        assert_eq!(
            p.mine(&mut w, Some(iron), true, 0, 1),
            Mining::Progress(1, 150)
        );
        assert_eq!(p.mine(&mut w, Some(iron), true, 0, 149), Mining::Broken);
        assert_eq!(p.drops.len(), 1);
        assert_eq!(p.drops[0].item, item("coal"));
        assert_eq!(p.slots[0].unwrap().wear, 2);
        assert_eq!(
            p.mine(&mut w, Some(hand_coal), true, 8, 300),
            Mining::Broken
        );
        assert_eq!(p.drops.len(), 1);
        p.add(item("stone_pickaxe"), 1);
        assert_eq!(
            p.mine(&mut w, Some(other_iron), true, 1, 23),
            Mining::Broken
        );
        assert_eq!(p.drops.len(), 2);
        assert_eq!(p.drops[1].item, item("raw_iron"));
        assert_eq!(p.slots[1].unwrap().wear, 1);
    }
    #[test]
    fn last_stone_pick_use_yields_drop_and_full_pack_keeps_it_on_ground() {
        let (mut w, mut p) = practice();
        let pick = item("stone_pickaxe");
        let coal = item("coal");
        p.slots.fill(Some(Stack {
            item: coal,
            count: 64,
            wear: 0,
        }));
        p.slots[0] = Some(Stack {
            item: pick,
            count: 1,
            wear: 129,
        });
        assert_eq!(p.mine(&mut w, Some([0, 0, 1]), true, 0, 23), Mining::Broken);
        assert_eq!(p.slots[0].unwrap().wear, 130);
        assert_eq!(p.pickup([0.5, 1.0, 1.5], 10), 0);
        assert_eq!(p.drops.len(), 1);
        assert_eq!(p.mine(&mut w, Some([1, 0, 1]), true, 0, 23), Mining::Broken);
        assert_eq!(p.slots[0], None);
        assert_eq!(p.drops[1].item, item("raw_iron"));
        let path = tempfile::tempdir().unwrap();
        let path = path.path().join("mine-practice.json");
        p.save(&w, &path).unwrap();
        let (w, loaded) = Survival::open_practice(&path).unwrap();
        assert!(!w.solid([1, 0, 1]));
        assert_eq!(loaded.slots, p.slots);
        assert_eq!(loaded.drops, p.drops);
    }
}

#[cfg(test)]
mod gate_progression_tests {
    use super::*;
    use crate::{gate::Gate, geometry::Aabb};

    const G: Option<Item> = Some(Item::OakFenceGate);
    const S: Option<Item> = Some(Item::Stick);
    const P: Option<Item> = Some(Item::Planks);
    const RECIPE: [[Option<Item>; 3]; 3] = [[S, P, S], [S, P, S], [None; 3]];

    fn starter() -> Survival {
        let mut s = Survival::new();
        s.practice = true;
        s.slots[0] = Some(Stack {
            item: Item::Stick,
            count: 4,
            wear: 0,
        });
        s.slots[1] = Some(Stack {
            item: Item::Planks,
            count: 2,
            wear: 0,
        });
        s
    }

    #[test]
    fn exact_gate_recipe_is_atomic_and_uses_verified_block_drop() {
        let mut s = starter();
        let initial = s.slots;
        let mut bad = RECIPE;
        bad[1].swap(1, 2);
        assert!(
            s.craft_reserved_shape(bad, Station::Workbench, Item::OakFenceGate)
                .is_err()
        );
        assert_eq!(s.slots, initial);
        assert!(
            s.craft_reserved_shape(RECIPE, Station::Hands, Item::OakFenceGate)
                .is_err()
        );
        assert_eq!(s.slots, initial);
        s.craft_reserved_shape(RECIPE, Station::Workbench, Item::OakFenceGate)
            .unwrap();
        assert_eq!(
            (
                s.count(Item::Stick),
                s.count(Item::Planks),
                s.count(Item::OakFenceGate)
            ),
            (0, 0, 1)
        );
        let index = s
            .slots
            .iter()
            .position(|v| v.map(|it| it.item) == G)
            .unwrap();
        let mut w = World::starter();
        let c = [0, 1, 1];
        let actor = Aabb::new([0.1, 2.1, 1.42], [0.8, 2.7, 1.59]).unwrap();
        assert!(!s.place_gate(&mut w, c, [0, 0, 1], index, [0., 0., -1.], Some(actor)));
        assert_eq!(s.count(Item::OakFenceGate), 1);
        assert!(s.place_gate(&mut w, c, [0, 0, 1], index, [0., 0., -1.], None));
        assert_eq!(s.count(Item::OakFenceGate), 0);
        assert_eq!(w.gate(c), Gate::from_look([0., 0., -1.]));
        assert_eq!(s.mine(&mut w, Some(c), true, index, 100), Mining::Broken);
        assert!(w.gate(c).is_none());
        assert_eq!(s.drops.len(), 1);
        assert_eq!(s.drops[0].item, Item::OakFenceGate);
        assert_eq!(s.pickup([0.5, 1.5, 1.5], u16::MAX), 1);
        assert_eq!(s.count(Item::OakFenceGate), 1);
    }

    #[test]
    fn no_room_does_not_consume_or_bump_save_format() {
        let mut s = starter();
        s.slots[0].as_mut().unwrap().count = 6;
        s.slots[1].as_mut().unwrap().count = 3;
        for slot in &mut s.slots[2..] {
            *slot = Some(Stack {
                item: Item::Cobblestone,
                count: 64,
                wear: 0,
            })
        }
        let initial = s.slots;
        assert!(
            s.craft_reserved_shape(RECIPE, Station::Workbench, Item::OakFenceGate)
                .is_err()
        );
        assert_eq!(s.slots, initial);
        assert!(!s.gate_format);
    }

    #[test]
    fn previous_mine_save_is_preserved_once_when_gate_ownership_first_requires_migration() {
        let s = starter();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mine-practice.json");
        let w = World::starter();
        s.save(&w, &path).unwrap();
        let before = std::fs::read(&path).unwrap();
        let (_, mut p) = Survival::open_mode(&path, true, None).unwrap();
        p.save(&w, &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), before);
        p.craft_reserved_shape(RECIPE, Station::Workbench, Item::OakFenceGate)
            .unwrap();
        p.save(&w, &path).unwrap();
        let decoded: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let backup = dir.path().join("mine-practice.pre-gates-v4.json");
        assert_eq!(std::fs::read(backup).unwrap(), before);
        assert_eq!(decoded["version"], 4);
        let (_, loaded) = Survival::open_mode(&path, true, None).unwrap();
        assert_eq!(loaded.count(Item::OakFenceGate), 1);
        assert!(loaded.gate_format);
        let mut bad = decoded;
        bad["version"] = serde_json::json!(3);
        let v = bad.to_string();
        std::fs::write(&path, &v).unwrap();
        assert!(Survival::open_mode(&path, true, None).is_err());
        assert!(p.save(&w, &path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), v);
    }
}

#[cfg(test)]
mod gate_single_backup_regression {
    use super::*;

    #[test]
    fn gate_craft_followed_by_first_placement_makes_one_genuine_815_rollback_copy() {
        let mut world = World::starter();
        let mut p = Survival::new();
        p.practice = true;
        p.slots[0] = Some(Stack {
            item: Item::Stick,
            count: 4,
            wear: 0,
        });
        p.slots[1] = Some(Stack {
            item: Item::Planks,
            count: 2,
            wear: 0,
        });
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mine-practice.json");
        p.save(&world, &path).unwrap();
        let expected = std::fs::read(&path).unwrap();
        let row = [Some(Item::Stick), Some(Item::Planks), Some(Item::Stick)];
        p.craft_reserved_shape(
            [row, row, [None; 3]],
            Station::Workbench,
            Item::OakFenceGate,
        )
        .unwrap();
        p.save(&world, &path).unwrap();
        assert!(p.place_gate(&mut world, [0, 1, 0], [0, 0, 0], 0, [0., 0., -1.], None));
        p.save(&world, &path).unwrap();
        assert_eq!(world.use_gate([0, 1, 0], None), Some(true));
        p.save(&world, &path).unwrap();
        let copies = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|f| {
                f.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .contains("pre-gates-v4")
            })
            .collect::<Vec<_>>();
        assert_eq!(
            copies.len(),
            1,
            "expected one backup that the prior version can open"
        );
        assert_eq!(std::fs::read(&copies[0]).unwrap(), expected);
        assert!(
            Survival::open_mode(&path, true, None)
                .unwrap()
                .0
                .gate([0, 1, 0])
                .unwrap()
                .open
        );
    }
}

#[cfg(test)]
#[path = "survival_storage_tests.rs"]
mod storage_progression_tests;

#[cfg(test)]
#[path = "survival_mineral_tests.rs"]
mod mineral_world_tests;

#[cfg(test)]
#[path = "survival_slab_tests.rs"]
mod survival_slab_tests;

#[cfg(test)]
#[path = "survival_thermal_break_tests.rs"]
mod thermal_break_tests;

#[cfg(test)]
#[path = "survival_shared_family_tests.rs"]
mod survival_shared_family_tests;

#[cfg(test)]
#[path = "survival_contact_tests.rs"]
mod contact_tests;

#[cfg(test)]
#[path = "ordinary_scope_tests.rs"]
mod ordinary_scope_tests;

// Qualification of the ordinary seed-42 native baseline dry-fall route.
#[cfg(test)]
#[test]
fn seeded_vitals_v2_north_cliff_braking_qualifies_native_dry_route() {
    use macroquad::prelude::{Vec3,vec3};
    use crate::movement::Player;
    use crate::controls264::ActionSample;
    let (w,mut s)=Survival::for_exploration(42).unwrap();
    let fresh_vitals=s.vitals;
    for angle in [-0.022f32,0.,0.022] {
      for dt in [0.01667f32,0.049,0.05,0.051,0.07,0.1,0.18,0.32] {
        for linger in [0,1] {
          s.vitals=fresh_vitals;
          let mut p=Player::spawn_survival(&w);
          let dir=vec3(angle.sin(),0.,-angle.cos());
          for _ in 0..500 {
              if p.position().z<=1.4{break;}
              s.advance_vitals_player_actions(&mut p,&w,dir,ActionSample::default(),dt);
          }
          for _ in 0..linger {s.advance_vitals_player_actions(&mut p,&w,dir,ActionSample::default(),dt);}
          let stopped=p.position();
          let mut ticks=0;
          for _ in 0..1000 {
             s.advance_vitals_player_actions(&mut p,&w,Vec3::ZERO,ActionSample::default(),dt);
             ticks+=1;
             if crate::survival_app::dry_grounded(&p,&w){break;}
          }
          let hp=s.vitals().unwrap().health;
          eprintln!("fall angle={angle} dt={dt} linger={linger} stop={stopped:?} land={:?} hp={hp} steps={ticks}",p.position());
          assert!(hp>0.&&hp<=14., "actual fall must meet old exact health threshold");
          assert!(crate::survival_app::dry_grounded(&p,&w));
          assert!((-2.75..=-2.25).contains(&p.position().x) && (0.35..=1.65).contains(&p.position().z)
              && (0.999..=4.001).contains(&p.position().y));
        }
      }
    }
}

#[cfg(test)]
#[path = "seed42_visible_support264.rs"]
mod seed42_visible_support264;
