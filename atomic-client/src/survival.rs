use crate::{
    Cell, Failure, Material, World, WorldDoc, allowed,
    catalog::{Item, catalog},
    preserve_before_v3, read_existing_save, write_save,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub(crate) use crate::catalog::Station;
const SLOT_COUNT: usize = 9;
const PICKUP_DELAY: u16 = 10;
const PICKUP_RADIUS: f32 = 3.25; // Training scenario; not a measured Java distance.
const MAX_DROPS: usize = 8192;
const SAVE_LIMIT: u64 = 4 * 1024 * 1024;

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
    age: u16,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Mining {
    Idle,
    Progress(u16, u16),
    Broken,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct TargetWork {
    cell: Cell,
    block: Material,
    slot: usize,
    held: Option<Item>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    version: u8,
    world: WorldDoc,
    slots: [Option<Stack>; SLOT_COUNT],
    drops: Vec<Drop>,
}

pub(crate) struct Survival {
    pub slots: [Option<Stack>; SLOT_COUNT],
    pub drops: Vec<Drop>,
    progress: Option<(TargetWork, u16)>,
}

impl Survival {
    pub fn new() -> Self {
        Self {
            slots: [None; SLOT_COUNT],
            drops: vec![],
            progress: None,
        }
    }

    pub fn starter_world() -> World {
        let mut world = World::starter();
        let stone = [0, 0, 2];
        world.set(stone, false);
        assert!(world.place(stone, Material::Stone));
        for cell in [[0, 2, 4], [0, 1, 3], [0, 1, 2]] {
            assert!(world.place(cell, Material::Wood));
        }
        world
    }

    #[cfg(test)]
    pub fn add(&mut self, item: Item, count: u8) -> u8 {
        Self::insert(&mut self.slots, item, count)
    }

    fn insert(slots: &mut [Option<Stack>; SLOT_COUNT], item: Item, mut count: u8) -> u8 {
        let limit = catalog().item(item).stack_limit;
        for stack in slots
            .iter_mut()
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
        for slot in slots.iter_mut().filter(|s| s.is_none()) {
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

    pub fn craft(&mut self, recipe: usize, station: Station) -> Result<(), &'static str> {
        let r = catalog().recipes.get(recipe).ok_or("Unknown recipe")?;
        if r.station == Station::Workbench && station != Station::Workbench {
            return Err("Place a crafting table and aim at it");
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

    pub fn place_against(
        &mut self,
        world: &mut World,
        cell: Cell,
        against: Cell,
        selected: usize,
    ) -> bool {
        let Some(slot) = self.slots.get_mut(selected) else {
            return false;
        };
        let Some(s) = slot.as_mut() else {
            return false;
        };
        let Some(kind) = catalog().item(s.item).place else {
            return false;
        };
        if !world.place_against(cell, against, kind) {
            return false;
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
        let Some((cell, block)) = target
            .filter(|_| held)
            .and_then(|cell| world.material(cell).map(|kind| (cell, kind)))
        else {
            self.progress = None;
            return Mining::Idle;
        };
        let item = self.slots.get(slot).copied().flatten().map(|s| s.item);
        let work = TargetWork {
            cell,
            block,
            slot,
            held: item,
        };
        let def = catalog()
            .state(block.catalog_id(), world.state_id(cell))
            .expect("registered world material");
        let pick = item == Some(Item::WoodenPickaxe);
        let required = if pick { def.pick_ticks } else { def.hand_ticks };
        let previous = self
            .progress
            .filter(|(last, _)| *last == work)
            .map_or(0, |(_, n)| n);
        let now = previous.saturating_add(ticks).min(required);
        self.progress = Some((work, now));
        let drop = def.drop.filter(|_| !def.needs_pick || pick);
        if now < required || drop.is_some() && self.drops.len() >= MAX_DROPS {
            return Mining::Progress(now, required);
        }
        self.progress = None;
        if !world.set(cell, false) {
            return Mining::Idle;
        }
        if let Some(item) = drop {
            self.drops.push(Drop { cell, item, age: 0 });
        }
        if pick && def.needs_pick {
            let s = self.slots[slot].as_mut().expect("selected tool");
            s.wear += 1;
            if s.wear >= catalog().item(s.item).durability {
                self.slots[slot] = None;
            }
        }
        Mining::Broken
    }

    pub fn pickup(&mut self, pos: [f32; 3], ticks: u16) -> u16 {
        let mut taken = 0;
        self.drops.retain_mut(|d| {
            d.age = d.age.saturating_add(ticks).min(PICKUP_DELAY);
            let d2 = d
                .cell
                .into_iter()
                .zip(pos)
                .map(|(x, p)| (x as f32 + 0.5 - p).powi(2))
                .sum::<f32>();
            if d.age >= PICKUP_DELAY
                && d2 <= PICKUP_RADIUS.powi(2)
                && Self::insert(&mut self.slots, d.item, 1) == 0
            {
                taken += 1;
                false
            } else {
                true
            }
        });
        taken
    }

    pub fn save(&self, world: &World, path: &Path) -> Result<(), Failure> {
        let mut next = Save {
            version: 1,
            world: world.document(),
            slots: self.slots,
            drops: self.drops.clone(),
        };
        if let Some(bytes) = read_existing_save(path, SAVE_LIMIT)? {
            let previous: Save = serde_json::from_slice(&bytes)?;
            let version = previous.world.version;
            Self::decode(previous)?;
            preserve_before_v3(path, &bytes, version, &mut next.world)?;
        }
        write_save(path, &next)
    }

    pub fn open(path: &Path) -> Result<(World, Self), Failure> {
        match read_existing_save(path, SAVE_LIMIT)? {
            Some(data) => Self::decode(serde_json::from_slice(&data)?),
            None => Ok((Self::starter_world(), Self::new())),
        }
    }

    fn decode(d: Save) -> Result<(World, Self), Failure> {
        if d.version != 1
            || d.slots.iter().flatten().any(|s| {
                let i = catalog().item(s.item);
                s.count == 0
                    || s.count > i.stack_limit
                    || (i.durability == 0 && s.wear != 0
                        || i.durability > 0 && s.wear >= i.durability)
            })
            || d.drops.len() > MAX_DROPS
            || d.drops
                .iter()
                .any(|d| !allowed(d.cell) || d.age > PICKUP_DELAY)
        {
            return Err("Unsupported survival save version or inventory".into());
        }
        Ok((
            World::from_document(d.world)?,
            Self {
                slots: d.slots,
                drops: d.drops,
                progress: None,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hit;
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
