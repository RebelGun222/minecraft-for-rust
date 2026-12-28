//! Strict seed-42 QA route geometry. Damage alone or hitting the reed standing
//! above the sand does NOT prove the support face was reachable by the camera.
use super::Survival;
use crate::{controls264::ActionSample, movement::Player, survival_app::{dry_grounded,ordinary_target}};
use macroquad::prelude::{Vec3,vec3};

#[test]
fn seed42_visible_dry_support_with_real_outline_and_ground_sweep() {
    let (world, mut state)=Survival::for_exploration(42).unwrap();
    let fresh=state.vitals;
    let reed=[-3,1,0]; let sand=[-3,0,0];
    assert!(matches!(world.block_at(reed),Some(crate::BlockAt::Native(atomic_voxelgen::block::SUGAR_CANE,_))));
    assert!(world.collision_boxes(reed).into_iter().all(|q|q.is_none()) && world.shape(reed).is_some());
    assert!(world.collision_boxes(sand).into_iter().any(|q|q.is_some()));
    let negative=ordinary_target(&world,[-2.5,2.62,0.55],[0.,-1.,0.]).unwrap();
    assert_eq!(negative.cell,reed,"a visible cane must not be re-labelled as sand");
    let schedules:&[&[f32]]=&[&[0.01667],&[0.049],&[0.05],&[0.051],&[0.07],&[0.1],&[0.18],&[0.32],
        &[0.01667,0.25,0.075,0.052],&[0.32,0.28,0.01667,0.1],&[0.017,0.018,0.3,0.1,0.125]];
    for (i,schedule) in schedules.iter().enumerate() {for phase in 0..schedule.len() {
      for deviation in [-0.022_f32,0.,0.022] {for delay in [0,1] {
        state.vitals=fresh;let mut p=Player::spawn_survival(&world);let mut n=phase;
        let heading=vec3(deviation.sin(),0.,-deviation.cos());
        let mut advance=|state:&mut Survival,p:&mut Player,dir:Vec3| {
            let frame=schedule[n % schedule.len()];n+=1;
            state.advance_vitals_player_actions(p,&world,dir,ActionSample::default(),frame);
        };
        for _ in 0..500 {if p.position().z<=1.65 {break;}advance(&mut state,&mut p,heading);}
        for _ in 0..delay {advance(&mut state,&mut p,heading);}
        for _ in 0..1000 {advance(&mut state,&mut p,Vec3::ZERO);if dry_grounded(&p,&world){break;}}
        let pos=p.position();let hp=state.vitals().unwrap().health;
        assert!(dry_grounded(&p,&world) && hp>0. && hp<=14. && !p.flying && !super::air264::submerged(&world,&p),
                "schedule={i} phase={phase} delay={delay} feet={pos:?} hp={hp}");
        let cell=[-3,2,1];
        assert!((pos.y-3.).abs()<0.002 && (pos.x-(-2.5)).abs()<0.25 &&
                (pos.z+0.3).min(2.)-(pos.z-0.3).max(1.)>0.001,"body does not touch the required grass shelf {pos:?}");
        let x=pos.x as f64;let z=pos.z as f64;
        let target_x=((x-0.3).max(-3.)+(x+0.3).min(-2.))*0.5;
        let target_z=((z-0.3).max(1.)+(z+0.3).min(2.))*0.5;
        let eye=p.eye().to_array().map(f64::from);
        let dx=target_x-eye[0];let dz=target_z-eye[2];
        let pitch=(2.55-eye[1]).atan2(dx.hypot(dz)).max(-1.53);
        let yaw=dx.atan2(-dz);
        let actual=ordinary_target(&world,eye,[yaw.sin()*pitch.cos(),pitch.sin(),-yaw.cos()*pitch.cos()]).unwrap();
        assert_eq!(actual.cell,cell,"occluded schedule {i} phase={phase} delay={delay} position={pos:?}");
        assert!(actual.hit.distance<4.5);
      }}
    }}
}
