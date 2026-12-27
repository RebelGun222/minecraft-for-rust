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

// The frame clock and the existing ordinary sweep both use f32 seconds.
// Do not split an exact f32 50/100ms frame at the different f64 literal
// 0.05: the apparent nanosecond remainder is not another physical step.
const V2_PHYSICAL_STEP:f32=0.05;
fn v2_physical_slices(physical:f32)->(usize,f32){
    let total=f64::from(physical);let quantum=f64::from(V2_PHYSICAL_STEP);
    // A multiple can round just above OR below its exact f64 product.
    // If that product rounds back to the actual f32 input, keep precisely
    // that many full existing 50ms sweeps. Otherwise preserve the genuine
    // fractional duration (not a global epsilon or shortened time cap).
    let nearest=(total/quantum).round() as usize;
    if (nearest as f64*quantum) as f32==physical{return (nearest,0.)}
    let full=(total/quantum).floor() as usize;
    (full,(total-full as f64*quantum) as f32)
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
    pub(super) fn advance_player_actions(&mut self,player:&mut Player,world:&World,dir:Vec3,jump:crate::controls264::ActionSample,dt:f32){
        if !world.is_streaming(){self.advance_player(player,world,dir,jump.pressed,dt);return;}
        if !dt.is_finite()||!(0. ..=2.).contains(&dt){player.suspend_v2_input();return;}
        let physical=if jump.pressed||jump.down||player.v2_jump_in_progress(){dt}else{dt.min(0.1)};
        if dt>physical{player.advance_v2_idle_clock(dt-physical);}
        let (full,tail)=v2_physical_slices(physical);let mut starts=0u8;
        if physical==0. {player.tick_survival_actions(world,dir,jump,0.);}
        let trace=std::env::var_os("ATOMIC_TEST_FALL_SLICES").is_some()&&!jump.pressed&&!jump.down&&!player.v2_jump_in_progress();
        for (index,slice) in std::iter::repeat_n(V2_PHYSICAL_STEP,full).chain((tail>0.).then_some(tail)).enumerate(){
            let before=player.position();
            let witness=trace.then(||(player.vertical_speed(),dry_grounded(player,world)));
            let jumped=player.tick_survival_actions(world,dir,if index==0{jump}else{jump.without_edge()},slice);
            starts=starts.saturating_add(jumped);
            self.observe_player_motion(player,world,before,jumped);
            if let Some((velocity_in,grounded_before))=witness{
                let after=player.position();let velocity_out=player.vertical_speed();
                if before.y!=after.y||velocity_in!=0.||velocity_out!=0.{
                    eprintln!("Atomic stream fall slice: {}",serde_json::json!({
                        "frame_dt":dt,"physical_dt":physical,"slice_index":index,"slice_dt":slice,
                        "before":before.to_array(),"after":after.to_array(),"velocity_in":velocity_in,"velocity_out":velocity_out,
                        "grounded_before":grounded_before,"grounded_after":dry_grounded(player,world),"health":self.health
                    }));
                }
            }
        }
        player.set_v2_frame_jump_receipt(starts>0);
    }
    fn advance_slice(&mut self,player:&mut Player,world:&World,dir:Vec3,jump:bool,dt:f32) {
        let before=player.position();
        let ground=dry_grounded(player,world);
        player.tick_ordinary(world, dir,jump,dt);
        let delta=player.position()-before;
        let jumped=jump && ground && delta.y>0.001;
        #[cfg(feature="candidate-dry-jump264")]
        let jumped=player.dry_candidate_jump_started().unwrap_or(jumped);
        self.observe_player_motion(player,world,before,u8::from(jumped));
    }
    fn observe_player_motion(&mut self,player:&Player,world:&World,before:Vec3,jumps:u8){
        let after=player.position();let delta=after-before;
        // The current movement has no fluid physics. Exclude water/lava
        // overlap and recovery flight rather than claiming wet fall parity.
        if player.flying || liquid(world,before) || liquid(world,after)
            || delta.length()>3.0 {
            self.fall_distance=0.;return;
        }
        for _ in 0..jumps {self.exhaust(0.05);}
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

#[cfg(test)]
#[test]
fn v2_physical_slice_count_preserves_rounded_full_ticks_and_real_remainders(){
    let q=f64::from(V2_PHYSICAL_STEP);
    for n in 0..=40 {
        let input=(f64::from(n)*q) as f32;
        assert_eq!(v2_physical_slices(input),(n as usize,0.),"rounded tick {n}, input {input}");
    }
    for input in [0.016,0.033,0.075,0.099,0.123,1.999,f32::from_bits(V2_PHYSICAL_STEP.to_bits()+1)]{
        let (full,tail)=v2_physical_slices(input);
        assert!(tail>0.&&tail<V2_PHYSICAL_STEP,"genuine positive remainder {input} -> {full}, {tail}");
        assert_eq!((full as f64*q+f64::from(tail)) as f32,input);
    }
}
