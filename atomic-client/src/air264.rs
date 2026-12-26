//! Ordinary seeded Survival air; no swimming, oxygen bonuses, lava or effects.
use serde::{Deserialize, Serialize};
use macroquad::prelude::Vec3;
use crate::{BlockAt,World,movement::Player};
#[path="../../third_party/horizon-vitals/breathing.rs"]
mod donor;
use donor::Breath;
pub(super) const MAX_AIR:i32=300;
pub(crate) const DROWN_DAMAGE:f32=2.;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(transparent)]
pub(super) struct Air(i32);
impl Default for Air {fn default()->Self{Self(MAX_AIR)}}
impl Air{
    pub(super) fn valid(self)->bool{(-19..=MAX_AIR).contains(&self.0)}
    pub(super) fn supply(self)->i32{self.0}
    pub(super) fn tick(&mut self,underwater:bool)->bool{
        let (next,drown)=donor::apply(self.0,MAX_AIR,Breath{
            can_breathe:!underwater,consume:1,refill:if underwater{0}else{4}
        });
        self.0=next;drown
    }
}
fn water(world:&World,cell:[i32;3])->bool{
    matches!(world.block_at(cell),Some(BlockAt::Native(atomic_voxelgen::block::WATER,_)))
}
/// Sense the eye, never the lower body or camera (F5 does not change breathing).
/// Match the existing visible native water surface at +0.9; a water cell with
/// water above it contains a full water column. This is fixed generated water,
/// not a claim about fluid heights, flow, respiration or bubble columns in Java.
fn eye_in_water(world:&World,eye:Vec3)->bool{
    let [x,y,z]=eye.floor().as_ivec3().to_array();
    water(world,[x,y,z]) && (water(world,[x,y+1,z]) || eye.y < y as f32+0.9)
}
pub(super) fn submerged(world:&World,player:&Player)->bool{
    world.terrain.is_some()&&!player.flying&&eye_in_water(world,player.eye())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn donor_exact_air_cadence_and_recovery(){
        let mut a=Air::default();
        for _ in 0..300{assert!(!a.tick(true));}
        assert_eq!(a.supply(),0);
        for _ in 0..19{assert!(!a.tick(true));}
        assert_eq!(a.supply(),-19);assert!(a.tick(true));assert_eq!(a.supply(),0);
        for _ in 0..19{assert!(!a.tick(true));}
        assert!(a.tick(true));
        for _ in 0..75{assert!(!a.tick(false));}
        assert_eq!(a.supply(),300);assert!(!a.tick(false));
        for n in -19..=300{
            for wet in [false,true]{
                let mut a=Air(n);let death=a.tick(wet);
                assert_eq!((a.supply(),death),if wet {
                    if n-1<=-20{(0,true)}else{(n-1,false)}
                }else{(300.min(n+4),false)});
            }
        }
        assert!(!Air(-20).valid());assert!(!Air(301).valid());
    }
}
