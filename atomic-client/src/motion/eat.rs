//! Right-main-hand Eat pose from the pre-relicense MIT Horizon
//! crates/horizon-client/src/first_person.rs::item_pose (Eat branch).
//! Commit 59dff1a36bb3a2308f120480e57a2e01c4ba1aae,
//! blob 1dd53e52de19fb88ad1f6b5919b1037218a98b29; same Eat branch
//! at Horizon 26.4 fdbb47cf967baeb810516332a19c79716f27cc39.
//! No game assets, attack changes or secondary-hand behaviour.
use macroquad::prelude::{Mat4,Vec3};
use std::f32::consts::PI;

// Horizon-core geometry/trig.rs cos() (pre-MIT blob
// 16e57ac1cd4201bd5cfaf3ddd7cc7505204b8486): obtain the same single
// quantized f32 table entry on demand rather than allocate the unused table.
fn quantized_cos(angle:f32)->f32 {
    const SCALE:f64=10430.378350470453;
    let index=((f64::from(angle)*SCALE+16384.0) as i64 & 65535) as f64;
    (index/SCALE).sin() as f32
}

pub(super) fn grip(remaining:i32,duration:i32,partial:f32,lower:f32)->Mat4 {
    let time=remaining as f32-partial+1.0;
    let fraction=time/duration as f32;
    let mut eat=Mat4::IDENTITY;
    if fraction<0.8 {
        eat*=Mat4::from_translation(Vec3::new(0.0,(quantized_cos(time/4.0*PI)*0.1).abs(),0.0));
    }
    // The bounded positive finite power is Horizon jmath::pow's x86-64
    // branch. Other platform last-bit variation is not claimed equivalent.
    let jiggle=1.0-f64::from(fraction).powf(27.0) as f32;
    eat*=Mat4::from_translation(Vec3::new(jiggle*0.6,jiggle*-0.5,0.0));
    eat*=Mat4::from_rotation_y((jiggle*90.0).to_radians());
    eat*=Mat4::from_rotation_x((jiggle*10.0).to_radians());
    eat*=Mat4::from_rotation_z((jiggle*30.0).to_radians());
    eat*super::rustcraft::arm_offset(lower)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{Action, FoodPose, Held, Input, Motion, Track};
    use crate::catalog::Item;
    #[test]
    fn source_pose_returns_finite_visible_approach_and_bobs_after_threshold() {
        let rest=super::super::rustcraft::arm_offset(0.);
        // Donor pre-threshold first elapsed tick: time / duration == 1.
        assert_eq!(grip(31,32,0.,0.),rest);
        for total in [16,32] {
            for remaining in 1..total {
                for partial in [0.,0.25,0.5,0.75] {
                    let transform=grip(remaining,total,partial,0.);
                    assert!(transform.is_finite());
                    // Existing carry model's pivot remains in front of the
                    // camera (the renderer's existing model/display is unchanged).
                    let center=transform.transform_point3(Vec3::new(-0.105,0.305,-0.13));
                    assert!(center.z< -0.05 && center.z> -4.0);
                }
            }
        }
        let mid=grip(15,32,0.,0.);
        assert!(!mid.abs_diff_eq(rest,1e-3));
        assert!(!mid.abs_diff_eq(grip(13,32,0.,0.),1e-3));
    }
    #[test]
    fn actual_food_pose_gates_by_owned_visible_identity_and_restores_legacy_grip() {
        let stew=Item::Named("minecraft:mushroom_stew");
        let bowl=Item::Named("minecraft:bowl");
        let mut m=Motion::new(Vec3::ZERO,0.,0.,Some(Held::Stack(stew)));
        let mut n=Motion::new(Vec3::ZERO,0.,0.,Some(Held::Stack(stew)));
        m.track=Track::Donor;n.track=Track::Donor;
        let mut f=Input{feet:Vec3::ZERO,yaw:0.,pitch:0.,flying:false,grounded:true,active:true,
            held:Some(Held::Stack(stew)),action:Action::Idle,ticks:1,alpha:0.};
        let food=FoodPose{item:stew,remaining:15,total:32};
        let idle=n.advance(f);
        let active=m.advance_using(f,Some(food));
        assert_ne!(active.grip,idle.grip);
        assert_eq!(active.food,Some(food));
        // A cancelled/completed FoodUse sends None; no persistent cosmetic clock.
        let cancelled=m.advance_using(f,None);let baseline=n.advance(f);
        assert_eq!(cancelled.grip,baseline.grip);
        assert_eq!(cancelled.food,None);
        // A use result for a different slot/item cannot animate the old item.
        f.held=Some(Held::Stack(bowl));
        let wrong=m.advance_using(f,Some(food));
        assert_eq!(wrong.food,None);
        assert_eq!(wrong.grip,n.advance(f).grip);
        m.reset(Vec3::ZERO,0.,0.,Some(Held::Stack(stew)));
        f.held=Some(Held::Stack(stew));f.active=false;
        assert_eq!(m.advance_using(f,Some(food)).food,None);
        // No changes to historical A/C presenter behavior even if a use
        // sample is accidentally supplied by diagnostics.
        for track in [Track::Integration,Track::Authored]{
            let mut m=Motion::new(Vec3::ZERO,0.,0.,Some(Held::Stack(stew)));
            let mut n=Motion::new(Vec3::ZERO,0.,0.,Some(Held::Stack(stew)));
            m.track=track;n.track=track;f.active=true;
            assert_eq!(m.advance_using(f,Some(food)).grip,n.advance(f).grip);
        }
    }
}
