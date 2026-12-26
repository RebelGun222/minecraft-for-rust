//! Presentation-only, adapted under MIT from the exact Rustcraft hand stack
//! and VoxelCraft classic biped. See docs/motion-evidence/sources.md.
//! No Java, skins, models, networks or data packs are read.
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};
const PX: f32 = 0.9375 / 16.;
fn t(x:f32,y:f32,z:f32)->Mat4 {Mat4::from_translation(vec3(x,y,z))}
fn rx(a:f32)->Mat4 {Mat4::from_rotation_x(a)}
fn ry(a:f32)->Mat4 {Mat4::from_rotation_y(a)}
fn rz(a:f32)->Mat4 {Mat4::from_rotation_z(a)}
/// Rustcraft hand.rs full_arm(right, lower, swing) + push_hand_arm's local
/// right-arm box and default right-arm Z rotation. Local box units are metres.
/// Keep effect as one transform; its translation alone is NOT the wrist.
pub(super) fn bare(swing:f32, lower:f32)->Mat4 {
    let s=swing.sqrt();
    let arc=(s*PI).sin();
    t(-0.3*arc+0.64,0.4*(2.*PI*s).sin()-0.6-0.6*lower,-0.4*(swing*PI).sin()-0.72)
        * ry(45f32.to_radians()) * ry((70.*arc).to_radians())
        * rz((-20.*(swing*swing*PI).sin()).to_radians())
        * t(-1.,3.6,3.5)*rz(120f32.to_radians())*rx(200f32.to_radians())
        * ry((-135f32).to_radians())*t(5.6,0.,0.)
        * t(-5./16.,2./16.,0.)*rz(0.1)*t(-1./16.,4./16.,0.)
        * Mat4::from_scale(vec3(1.,-1.,1.))
}
/// Classic biped only: no swim, elytra, sneak, hurt, offhand or armor.
#[derive(Clone,Copy)]
pub(super) struct Biped { pub pose:[Mat4;6] }
pub(super) const SIZES:[Vec3;6]=[
    Vec3::splat(8.*PX),vec3(8.*PX,12.*PX,4.*PX),vec3(4.*PX,12.*PX,4.*PX),
    vec3(4.*PX,12.*PX,4.*PX),vec3(4.*PX,12.*PX,4.*PX),vec3(4.*PX,12.*PX,4.*PX),
];
pub(super) fn biped(feet:Vec3,yaw:f32,head:f32,pitch:f32,phase:f32,amount:f32,age:f32,swing:f32,carry:bool)->Biped {
    // Donor uses +Z forward, -X for the right arm. Atomic faces -Z:
    // conjugate each limb by a half turn about +Y, keeping skin UV orientation.
    let root=Mat4::from_translation(feet)*ry(-yaw);
    let hand_turn=(swing.sqrt()*TAU).sin()*0.2;
    let ease=1.-(1.-swing).powi(4);
    let hit=(ease*PI).sin()*1.2+(swing*PI).sin()*(pitch+0.7)*0.75;
    let r=(phase*0.6662+PI).cos()*amount;
    let l=(phase*0.6662).cos()*amount;
    let right=if carry {r*0.5-PI/10.} else {r};
    let idle_x=(age*0.067).sin()*0.05;
    let idle_z=(age*0.09).cos()*0.05+0.05;
    let rotleg=|side:f32,rot:f32| rx(-rot)*ry(side*0.005)*rz(-side*0.005);
    let limb=|p:Vec3,r:Mat4,c:Vec3| root*Mat4::from_translation(p*PX)*r*Mat4::from_translation(c*PX);
    Biped {pose:[
        limb(vec3(0.,24.,0.),ry(-head)*rx(pitch),vec3(0.,4.,0.)),
        limb(vec3(0.,24.,0.),ry(hand_turn),vec3(0.,-6.,0.)),
        limb(vec3(5.*hand_turn.cos(),22.,5.*hand_turn.sin()),ry(hand_turn*3.)*rx(-(right-hit+idle_x))*rz((swing*PI).sin()*0.4-idle_z),vec3(1.,-4.,0.)),
        limb(vec3(-5.*hand_turn.cos(),22.,-5.*hand_turn.sin()),ry(hand_turn)*rx(-(l+hand_turn-idle_x))*rz(idle_z),vec3(-1.,-4.,0.)),
        limb(vec3(1.9,12.,0.),rotleg(1.,l*1.4),vec3(0.,-6.,0.)),
        limb(vec3(-1.9,12.,0.),rotleg(-1.,r*1.4),vec3(0.,-6.,0.)),
    ]}
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn classic_rest_dimensions_and_pivots() {
    let b=biped(Vec3::ZERO,0.,0.,0.,0.,0.,0.,0.,false);
    assert_eq!(SIZES[0],Vec3::splat(0.46875));
    assert_eq!(SIZES[1],vec3(0.46875,0.703125,0.234375));
    assert!((b.pose[0].w_axis.y+SIZES[0].y*0.5-1.875).abs()<1e-5);
    assert!((b.pose[1].w_axis.y-18.*PX).abs()<1e-6);
    assert!((b.pose[4].w_axis.y-SIZES[4].y*0.5).abs()<0.0001);
 }
 #[test] fn arm_has_distinct_peak_and_returns_after_one_complete_cycle(){
    let anchor=|s|bare(s,0.).transform_point3(vec3(0.,-0.37,0.));
    let p0=anchor(0.); let p1=anchor(0.25); let p2=anchor(1.);
    assert!(p0.abs_diff_eq(p2,2e-6)); assert!(p1.distance(p0)>0.2);
    assert!((bare(0.,1.).w_axis.y-bare(0.,0.).w_axis.y+0.6).abs()<1e-5);
 }
}
