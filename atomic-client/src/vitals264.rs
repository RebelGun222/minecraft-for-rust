//! Seeded ordinary Survival only. The licensed donor owns the hunger tick.
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use macroquad::prelude::Vec3;
use crate::{movement::Player, World, BlockAt, survival_app::dry_grounded};

#[path="../../third_party/horizon-vitals/food.rs"]
#[allow(dead_code)]
mod food;
#[path="../../third_party/horizon-vitals/combat_rules.rs"]
#[allow(dead_code)]
mod combat_rules;
use food::{Difficulty, FoodData, FoodWorld};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VitalsView {
    pub health: f32,
    pub food: i32,
    pub saturation: f32,
    pub exhaustion: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Vitals {
    health: f32,
    food: i32,
    saturation: f32,
    exhaustion: f32,
    timer: i32,
    fall_distance: f64,
}

impl Default for Vitals {
    fn default() -> Self {
        let f = FoodData::default();
        Self { health: 20., food: f.food, saturation: f.saturation, exhaustion:f.exhaustion, timer:f.timer, fall_distance:0. }
    }
}
impl Vitals {
    pub(super) fn valid(self) -> bool {
        (0. ..=20.).contains(&self.health)
            && (0..=20).contains(&self.food)
            && (0. ..=self.food as f32).contains(&self.saturation)
            && (0. ..=40.).contains(&self.exhaustion)
            && (0..80).contains(&self.timer)
            && (0. ..=256.).contains(&self.fall_distance)
    }
    pub(super) fn view(self) -> VitalsView {
        VitalsView {health:self.health,food:self.food,saturation:self.saturation,exhaustion:self.exhaustion}
    }
    fn donor_food(&self) -> FoodData {
        FoodData {food:self.food,saturation:self.saturation,exhaustion:self.exhaustion,timer:self.timer}
    }
    fn store_food(&mut self, f: FoodData) {
        self.food=f.food;self.saturation=f.saturation;self.exhaustion=f.exhaustion;self.timer=f.timer;
    }
    pub(super) fn eat(&mut self,nutrition:i32,saturation:f32) {
        let mut f=self.donor_food();
        f.eat_properties(nutrition,saturation);
        self.store_food(f);
    }
    pub(super) fn exhaust(&mut self, value:f32) {
        let mut f=self.donor_food();
        f.add_exhaustion(value);
        self.store_food(f);
    }
    pub(super) fn tick(&mut self, ticks:u16) {
        let mut f=self.donor_food();
        let mut world=HealthAdapter(&mut self.health);
        for _ in 0..ticks { f.tick(&mut world).unwrap(); }
        self.store_food(f);
    }
    /// Environmental drowning bypasses armor; no attacker or damage reward.
    pub(super) fn hurt_drowning(&mut self,damage:f32){
        self.health=(self.health-damage).max(0.);
    }
    fn hurt_dry_fall(&mut self, distance:f64) {
        // Horizon 26.4 living_fall.rs: f64 distance, safe distance 3,
        // floor after +1e-6 (26.4), no armor/enchantment or fluid modifiers.
        let damage = (distance + 1.0e-6 - 3.).floor().max(0.) as f32;
        if damage > 0. { self.health=(self.health-damage).max(0.); self.exhaust(0.1); }
    }
    pub(super) fn advance_player(&mut self, player:&mut Player, world:&World, dir:Vec3, jump:bool, dt:f32) {
        // Observe the same real ordinary collision movement in at most 50ms
        // slices. Do not change movement constants or collide independently.
        let dt=dt.clamp(0.,0.1);
        self.advance_slice(player,world,dir,jump,dt.min(0.05));
        if dt>0.05 { self.advance_slice(player,world,dir,false,dt-0.05); }
    }
    fn advance_slice(&mut self,player:&mut Player,world:&World,dir:Vec3,jump:bool,dt:f32) {
        let before=player.position();
        let ground=dry_grounded(player,world);
        player.tick_ordinary(world, dir,jump,dt);
        let after=player.position();
        let delta=after-before;
        // The current movement has no fluid physics. Exclude water/lava
        // overlap and recovery flight rather than claiming wet fall parity.
        if player.flying || liquid(world,before) || liquid(world,after)
            || delta.length()>3.0 {
            self.fall_distance=0.;return;
        }
        let jumped=jump && ground && delta.y>0.001;
        #[cfg(feature="candidate-dry-jump264")]
        let jumped=player.dry_candidate_jump_started().unwrap_or(jumped);
        if jumped { self.exhaust(0.05); }
        if delta.y<0. {self.fall_distance+=f64::from(-delta.y);}
        if dry_grounded(player,world) {
            let distance=std::mem::take(&mut self.fall_distance);
            self.hurt_dry_fall(distance);
        }
    }
}
fn liquid(world:&World, feet:Vec3)->bool {
    use atomic_voxelgen::block as b;
    let lo=(feet+Vec3::new(-0.3,0.,-0.3)).floor().as_ivec3();
    let hi=(feet+Vec3::new(0.3,1.79,0.3)).floor().as_ivec3();
    (lo.x..=hi.x).any(|x|(lo.y..=hi.y).any(|y|(lo.z..=hi.z).any(|z|
        matches!(world.block_at([x,y,z]),Some(BlockAt::Native(b::WATER|b::LAVA,_))))))
}

struct HealthAdapter<'a>(&'a mut f32);
impl FoodWorld for HealthAdapter<'_> {
    type Error=Infallible;
    type Level=();
    fn level(&mut self,_:&mut FoodData)->Result<(),Infallible>{Ok(())}
    fn difficulty(&mut self,_:(),_:&mut FoodData)->Result<Difficulty,Infallible>{Ok(Difficulty::Normal)}
    fn natural_regeneration(&mut self,_:(),_:&mut FoodData)->Result<bool,Infallible>{Ok(true)}
    fn is_hurt(&mut self,_:&mut FoodData)->Result<bool,Infallible>{Ok(*self.0>0. && *self.0<20.)}
    fn heal(&mut self,_:&mut FoodData, amount:f32)->Result<(),Infallible>{*self.0=(*self.0+amount).min(20.);Ok(())}
    fn health(&mut self,_:&mut FoodData)->Result<f32,Infallible>{Ok(*self.0)}
    fn hurt_starvation(&mut self,_:(),_:&mut FoodData,amount:f32)->Result<(),Infallible>{*self.0=(*self.0-amount).max(0.);Ok(())}
}
