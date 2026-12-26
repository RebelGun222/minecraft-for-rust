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
    /// Reproduce actual failed Windows and Linux retreat poses, not a
    /// synthetic pool. Both are breathing but standing in shallow WATER;
    /// the revised native script walks to the confirmed dry patch and settles.
    #[test]
    fn seed42_observed_shallows_have_reachable_stable_dry_ground(){
        let mut w=World::for_exploration(42).unwrap();
        // Every column of the bounded support patch has a top solid surface
        // at or above y=0 and no water directly above it.
        for x in -29..=-25{
            for z in 0..=3{
                let y=(-1..=12).rev().find(|&y|w.collision_boxes([x,y,z]).into_iter().any(|s|s.is_some())).unwrap();
                assert!(y>=-1 && !water(&w,[x,y+1,z]),"dry patch {x},{z}");
            }
        }
        for (platform,observed) in [
            ("Windows",Vec3::new(-26.5544,-1.0,-1.3855)),
            ("Linux",Vec3::new(-24.7236,-1.0,-0.6141)),
        ]{
            assert!(water(&w,observed.floor().as_ivec3().to_array()),"{platform}");
            w.terrain.as_mut().unwrap().pose=Some(crate::exploration264::SavedPose{
                feet:observed.to_array(),yaw:5.09639,pitch:-0.00360,flying:false
            });
            let mut p=Player::for_opened_world(&w);
            assert!(!submerged(&w,&p),"{platform}");
            let dst=Vec3::new(-26.5,0.,1.5);
            let direction=(dst-Vec3::new(observed.x,0.,observed.z)).normalize();
            for t in 0..60{
                p.tick_ordinary(&w,direction,t%9==0,0.05);
                let q=p.position();
                if (-28.5..=-24.5).contains(&q.x)&&(0.45..=3.30).contains(&q.z)&&q.y>=-0.05{break}
            }
            for _ in 0..40{p.tick_ordinary(&w,Vec3::ZERO,false,0.05);}
            let q=p.position();
            eprintln!("{platform} shallow retry, actual seed42 support: {q:?}");
            assert!((-28.65..=-24.35).contains(&q.x)&&(0.35..=3.6).contains(&q.z)&&q.y>=-0.045,"{platform} {q:?}");
            assert!(!water(&w,q.floor().as_ivec3().to_array()) && !submerged(&w,&p));
            assert!(crate::survival_app::dry_grounded(&p,&w));
            for _ in 0..20{p.tick_ordinary(&w,Vec3::ZERO,false,0.05);}
            assert_eq!(q,p.position());
        }
    }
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
