//! New single-player seeded Survival, fixed false keep-inventory, normal non-hardcore.
//! Slot taking, bounded to actual contents, is adapted from VoxelCraft's MIT drain_all.
//! Death is a committed transition; quitting or loading the dead screen cannot run it twice.
use super::{Cell, Item, Stack, Survival, Vitals, catalog};
use crate::{World, movement::Player};
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

use super::GROUND_ITEM_LIFETIME as EXPIRY;
const STACK_DELAY: u16 = 40;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Life {
    spawn: Cell,
    dead: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sites: Vec<Site>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Site {
    cell: Cell,
    stacks: Vec<Stack>,
    xp: u8,
    age: u16,
}

impl Life {
    pub(super) fn new(world: &World) -> Self {
        Self {
            spawn: Player::spawn(world)
                .position()
                .floor()
                .as_ivec3()
                .to_array(),
            dead: false,
            sites: Vec::new(),
        }
    }
    pub(super) fn valid(&self, dead: bool, terrain_version:u8) -> bool {
        // This format stores the fixed initial spawn. No bed/spawn-changing mechanic
        // writes it. Only death sites travel with a V2 player to distant columns.
        crate::exploration264::within(self.spawn)
            && self.dead == dead
            && self.sites.iter().all(|site| {
                crate::exploration264::within_version(terrain_version,site.cell)
                    && site.age < EXPIRY
                    && site.xp <= 100
                    && (site.xp > 0 || !site.stacks.is_empty())
                    && site.stacks.len() <= 50
                    && site.stacks.iter().all(|s| {
                        let it = catalog().item(s.item);
                        s.count > 0
                            && s.count <= it.stack_limit
                            && s.wear < it.durability.max(1)
                            && !s.item.is_compacted()
                            && s.item != Item::OakFenceGate
                    })
            })
    }
}

fn xp_dropped(total: u64) -> u8 {
    // Once level 15 is reached the 100-point cap always applies, even to
    // Atomic u64 totals above the signed Java range. Use the HUD's real XP curve.
    let (level, _, _) = crate::hud_hybrid264::xp_view(total.min(315)).unwrap();
    (level * 7).min(100) as u8
}

pub(crate) struct RespawnCheckpoint(Option<Vitals>, Option<crate::exploration264::SavedPose>, Option<super::Air>);

impl Survival {
    pub(crate) fn has_death_lifecycle(&self) -> bool {
        self.life.is_some()
    }
    pub(crate) fn awaiting_respawn(&self) -> bool {
        self.life.as_ref().is_some_and(|l| l.dead)
    }
    // `loose` contains owned grid/cursor stacks from any open editor, never a recipe preview.
    pub(crate) fn record_death(&mut self, feet: Vec3, mut loose: Vec<Stack>) -> bool {
        if !self.vitals_dead() {
            return false;
        }
        let Some(l) = self.life.as_mut().filter(|l| !l.dead) else {
            return false;
        };
        let cell = feet.floor().as_ivec3().to_array();
        // The bounded terrain's last vertical cell can be stood ON.
        let cell = [
            cell[0],
            cell[1].clamp(
                -atomic_voxelgen::SEA_LEVEL,
                atomic_voxelgen::WORLD_HEIGHT - atomic_voxelgen::SEA_LEVEL - 1,
            ),
            cell[2],
        ];
        // Adapted from jtbirdsell/voxelcraft gameplay/item.rs drain_all.
        loose.extend(
            self.slots
                .iter_mut()
                .chain(self.storage.iter_mut())
                .chain(self.equipped.iter_mut())
                .filter_map(Option::take),
        );
        let xp = xp_dropped(std::mem::take(&mut self.experience_total));
        if xp != 0 || !loose.is_empty() {
            l.sites.push(Site {
                cell,
                stacks: loose,
                xp,
                age: 0,
            });
        }
        self.progress = None;
        l.dead = true;
        true
    }
    pub(crate) fn respawn_checkpoint(&self, w: &World) -> RespawnCheckpoint {
        RespawnCheckpoint(self.vitals, w.terrain.as_ref().and_then(|t| t.pose), self.air)
    }
    pub(crate) fn undo_respawn(&mut self, w: &mut World, old: RespawnCheckpoint) {
        self.vitals = old.0;
        self.air = old.2;
        if let Some(l) = &mut self.life {
            l.dead = true;
        }
        if let Some(t) = &mut w.terrain {
            // Respawn may already have loaded the saved spawn area. Restore the death area too
            // if the durable write fails; keep the inventory/death transaction retryable.
            if let Some(pose)=old.1 {
                if let Err(e)=t.recenter_for_teleport(pose.feet) { eprintln!("Atomic respawn rollback: {e}"); }
            }
            t.pose = old.1;
        }
    }
    pub(crate) fn respawn(&mut self, world: &mut World) -> Option<(Player, f32, f32)> {
        if !self.awaiting_respawn() || !self.vitals_dead() {
            return None;
        }
        let spawn = self.life.as_ref()?.spawn;
        let feet = vec3(
            spawn[0] as f32 + 0.5,
            spawn[1] as f32,
            spawn[2] as f32 + 0.5,
        );
        world.terrain.as_mut()?.recenter_for_teleport(feet.to_array()).ok()?;
        let p = Player::at_world_spawn(world, feet).unwrap_or_else(|| Player::spawn_survival(world));
        let t = world.terrain.as_mut()?;
        t.pose = None;
        let (yaw, pitch) = crate::exploration264::opening_angles(world, p.eye());
        p.remember(world, yaw, pitch);
        self.life.as_mut()?.dead = false;
        self.vitals = Some(Vitals::default());
        self.air = self.air.map(|_|Default::default());
        self.progress = None;
        Some((p, yaw, pitch))
    }
    pub(crate) fn death_drops(&self) -> impl Iterator<Item = (Cell, Item)> + '_ {
        self.life
            .iter()
            .flat_map(|l| l.sites.iter())
            .flat_map(|s| s.stacks.iter().map(|a| (s.cell, a.item)))
    }
    pub(crate) fn death_xp_sites(&self) -> impl Iterator<Item = Cell> + '_ {
        self.life
            .iter()
            .flat_map(|l| l.sites.iter())
            .filter(|s| s.xp != 0)
            .map(|s| s.cell)
    }
    pub(crate) fn tick_death_sites(&mut self, feet: Vec3, ticks: u16, pickup: bool) -> (u16, u64) {
        if self.vitals_dead() {
            return (0, 0);
        }
        let Some(l) = &mut self.life else {
            return (0, 0);
        };
        let (mut items, mut xp) = (0u16, 0u64);
        for s in &mut l.sites {
            s.age = s.age.saturating_add(ticks);
            if !pickup || s.age >= EXPIRY || ticks == 0 {
                continue;
            }
            let pos = Vec3::from_array(s.cell.map(|v| v as f32 + 0.5));
            if pos.distance_squared(feet) > 1.75 * 1.75 {
                continue;
            }
            if s.age >= 2 {
                if let Some(total) = self.experience_total.checked_add(u64::from(s.xp)) {
                    self.experience_total = total;
                    xp += u64::from(std::mem::take(&mut s.xp));
                }
            }
            if s.age >= STACK_DELAY {
                s.stacks.retain_mut(|lost| {
                    let before = lost.count;
                    let left = crate::normal_crafting::transfer(
                        *lost,
                        self.slots.iter_mut().chain(self.storage.iter_mut()),
                    );
                    lost.count = left.map_or(0, |v| v.count);
                    items = items.saturating_add(u16::from(before - lost.count));
                    lost.count != 0
                });
            }
        }
        l.sites
            .retain(|s| s.age < EXPIRY && (s.xp > 0 || !s.stacks.is_empty()));
        (items, xp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::normal_crafting::{Crafting, Mouse, Slot};
    use serde_json::{Value, json};

    // Focused transaction tests, not a claim about how quickly a player acquires XP or tools.
    fn fatal(s: &mut Survival) {
        let mut json = serde_json::to_value(s.vitals.unwrap()).unwrap();
        json["health"] = 0.into();
        s.vitals = Some(serde_json::from_value(json).unwrap());
    }
    fn stack(item: Item, count: u8, wear: u16) -> Stack {
        Stack { item, count, wear }
    }
    #[test]
    fn death_conserves_owned_stacks_wear_and_xp_once_across_reopens() {
        let (mut w, mut s) = Survival::for_exploration(42).unwrap();
        let p = Player::spawn(&w);
        let pos = p.position();
        p.remember(&mut w, 0., 0.);
        s.storage[22] = Some(stack(Item::WoodenPickaxe, 1, 19));
        s.slots[0] = Some(stack(Item::Planks, 9, 0));
        // Left click => cursor owns the entire stack; right-click splits one unit to a real grid cell.
        let mut editor = Crafting::new(&s, crate::catalog::Station::Hands);
        editor.click(Slot::Hot(0), Mouse::Left).unwrap();
        editor.click(Slot::Ingredient(0), Mouse::Right).unwrap();
        s.experience_total = 1395;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("world.json");
        s.save(&w, &path).unwrap();
        fatal(&mut s);
        let loose = editor.surrender(&mut s);
        assert!(s.record_death(pos, loose));
        assert!(!s.record_death(pos, vec![]));
        assert_eq!(s.experience_total, 0);
        assert_eq!(s.slots.iter().chain(&s.storage).flatten().count(), 0);
        assert_eq!(s.death_drops().count(), 3);
        assert_eq!(s.death_xp_sites().count(), 1);
        assert_eq!(s.tick_death_sites(pos, 6000, true), (0, 0));
        s.save(&w, &path).unwrap();
        let dead = std::fs::read(&path).unwrap();
        let (mut w, mut s) = Survival::open(&path).unwrap();
        assert!(s.awaiting_respawn());
        assert!(!s.record_death(pos, vec![]));
        s.save(&w, &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), dead);
        let (new, yaw, pitch) = s.respawn(&mut w).unwrap();
        assert_eq!(new.position(), pos);
        assert!(yaw.is_finite() && pitch.is_finite());
        assert!(s.respawn(&mut w).is_none());
        let v = s.vitals().unwrap();
        assert_eq!(
            (v.health, v.food, v.saturation, v.exhaustion),
            (20., 20, 5., 0.)
        );
        s.save(&w, &path).unwrap();
        let (w, mut s) = Survival::open(&path).unwrap();
        assert!(!s.awaiting_respawn());
        assert_eq!(Player::for_opened_world(&w).position(), pos);
        assert_eq!(s.tick_death_sites(pos + Vec3::X * 4., 39, true), (0, 0));
        assert_eq!(s.tick_death_sites(pos, 1, true), (10, 100));
        assert_eq!(s.count(Item::Planks), 9);
        assert!(
            s.slots
                .iter()
                .flatten()
                .any(|s| s.item == Item::WoodenPickaxe && s.wear == 19)
        );
        assert_eq!(s.experience_total, 100);
        assert_eq!(s.tick_death_sites(pos, 300, true), (0, 0));
        s.save(&w, &path).unwrap();
        assert_eq!(Survival::open(&path).unwrap().1.experience_total, 100);
    }
    #[test]
    fn saved_death_rejects_contradictory_state_keeps_historical_profiles_untouched() {
        let (w, s) = Survival::for_exploration(2).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("world.json");
        s.save(&w, &path).unwrap();
        let doc: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let mut old = doc.clone();
        old.as_object_mut().unwrap().remove("life");
        std::fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
        let (oldw, legacy) = Survival::open(&path).unwrap();
        assert!(!legacy.has_death_lifecycle());
        legacy.save(&oldw, &path).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).unwrap(),
            old
        );
        assert!(s.save(&w, &path).is_err());
        for corrupt in [
            {
                let mut d = doc.clone();
                d["life"]["dead"] = true.into();
                d
            },
            {
                let mut d = doc.clone();
                d["vitals"]["health"] = 0.into();
                d
            },
            {
                let mut d = doc.clone();
                d["life"]["spawn"] = json!([70, 10, 0]);
                d
            },
            {
                let mut d = doc.clone();
                d["life"]["sites"] = json!([{"cell":[0,0,0],"stacks":[],"xp":101,"age":0}]);
                d
            },
            {
                let mut d = doc.clone();
                d["vitals"]["health"] = 0.into();
                d["life"]["dead"] = true.into();
                d["experience_total"] = 7.into();
                d
            },
        ] {
            std::fs::write(&path, serde_json::to_vec(&corrupt).unwrap()).unwrap();
            assert!(Survival::open(&path).is_err());
        }
    }
    #[test]
    fn death_settles_worn_editor_gear_once_and_restores_breath_only_after_durable_respawn() {
        // Controlled transaction, NOT a claim that an external window mined this armor.
        let (mut world, mut s) = Survival::for_exploration(42).unwrap();
        let pos=Player::spawn(&world).position();
        let boots=catalog().item_from_java("minecraft:copper_boots").unwrap();
        s.slots[0]=Some(stack(boots,1,13));
        let mut e=Crafting::new(&s,crate::catalog::Station::Hands);
        e.quick_move(Slot::Hot(0)).unwrap();
        assert_eq!(crate::armor264::points(&e.equipped),1);
        s.air=Some(serde_json::from_value(json!(-17)).unwrap());
        fatal(&mut s);
        let loose=e.surrender(&mut s);
        assert!(s.record_death(pos,loose));
        assert!(crate::armor264::empty(&s.equipped));
        assert_eq!(s.count(boots),0);
        let first=s.life.as_ref().unwrap().sites[0].stacks.clone();
        assert_eq!(first,[stack(boots,1,13)]);
        let dir=tempfile::tempdir().unwrap();let p=dir.path().join("world.json");
        s.save(&world,&p).unwrap();
        let (_,dead)=Survival::open(&p).unwrap();
        assert_eq!(dead.air_supply(),Some(-17));
        let snap=s.respawn_checkpoint(&world);
        assert!(s.respawn(&mut world).is_some());
        assert_eq!(s.air_supply(),Some(300));
        s.undo_respawn(&mut world,snap);
        assert!(s.awaiting_respawn());assert_eq!(s.air_supply(),Some(-17));
        assert!(!s.record_death(pos,vec![]));assert_eq!(s.life.as_ref().unwrap().sites[0].stacks,first);
        assert!(s.respawn(&mut world).is_some());s.save(&world,&p).unwrap();
        let (_,mut re)=Survival::open(&p).unwrap();
        assert_eq!(re.air_supply(),Some(300));
        assert_eq!(re.tick_death_sites(pos,40,true),(1,0));
        assert!(re.slots.iter().flatten().any(|g|*g==stack(boots,1,13)));
        assert!(crate::armor264::empty(&re.equipped));
        assert_eq!(re.tick_death_sites(pos,50,true),(0,0));
    }
    #[test]
    fn xp_boundaries_partial_pickup_and_expiry_do_not_mutate_old_drops() {
        for (total, xp) in [
            (0, 0),
            (6, 0),
            (7, 7),
            (16, 14),
            (280, 98),
            (314, 98),
            (315, 100),
            (u64::MAX, 100),
        ] {
            assert_eq!(xp_dropped(total), xp);
        }
        let (w, mut s) = Survival::for_exploration(2).unwrap();
        let at = Player::spawn(&w).position();
        s.slots[1] = Some(stack(Item::Planks, 9, 0));
        fatal(&mut s);
        assert!(s.record_death(at, vec![]));
        let mut w = w;
        s.respawn(&mut w).unwrap();
        s.slots.fill(Some(stack(Item::Planks, 64, 0)));
        s.storage.fill(Some(stack(Item::Planks, 64, 0)));
        s.slots[0].as_mut().unwrap().count = 60;
        assert_eq!(s.tick_death_sites(at, 39, true), (0, 0));
        assert_eq!(s.tick_death_sites(at, 1, true), (4, 0));
        assert_eq!(s.life.as_ref().unwrap().sites[0].stacks[0].count, 5);
        assert_eq!(s.tick_death_sites(at, 5959, true), (0, 0));
        assert_eq!(s.death_drops().count(), 1);
        assert_eq!(s.tick_death_sites(at, 1, true), (0, 0));
        assert_eq!(s.death_drops().count(), 0);
    }
}
