//! The character is a presentation of the controller, never a second player.
//! Local forward is -Z. The model pivots at the feet, arms at the shoulders.
use super::{GpuArt, Held, Pose, carried, display_item, glove, part, rgb, stack_model};
use crate::{
    ClientView, World,
    controls264::{Action as Binding, Bindings},
    geometry::Aabb,
};
use ::image::RgbaImage;
use std::cell::{Cell,OnceCell};
use macroquad::prelude::*;
mod skin;
use skin::{Region, Skin};

#[derive(Clone, Copy)]
pub(crate) struct Body {
    pub feet: Vec3,
    pub yaw: f32,
    pub look_yaw: f32,
    pub pitch: f32,
    pub step: f32,
    pub strafe: f32,
    pub air: f32,
    pub breath: f32,
    pub reach: f32,
}

impl Body {
    pub(crate) fn hand_rest(self) -> Mat4 {
        Mat4::from_translation(vec3(
            0.014 * self.step + 0.022 * self.strafe,
            0.032 + 0.007 * self.breath + 0.027 * self.air,
            -0.035,
        )) * Mat4::from_rotation_z(0.035 * self.step + 0.07 * self.air)
    }

    fn joints(self, carrying: bool, lower: f32) -> Joints {
        let base = Mat4::from_translation(self.feet) * Mat4::from_rotation_y(-self.yaw);
        let chest = base
            * shift(0., 0.72 + 0.013 * self.step.abs() + 0.005 * self.breath, 0.)
            * Mat4::from_rotation_y(0.10 * self.step + 0.07 * self.strafe + 0.33 * self.reach)
            * Mat4::from_rotation_x(-0.075 * self.air - 0.06 * self.reach);
        let neck = chest
            * shift(0., 0.66, 0.)
            * Mat4::from_rotation_y(-self.look_yaw - 0.33 * self.reach)
            * Mat4::from_rotation_x(self.pitch.clamp(-0.85, 0.85));
        let stride = self.step * 0.81 + self.air * 0.32;
        let leg = |side: f32| {
            base * shift(side * 0.109, 0.72, 0.)
                * Mat4::from_rotation_z(side * 0.26 * self.strafe.abs() + 0.25 * self.strafe)
                * Mat4::from_rotation_x(side * stride)
        };
        let shoulder = |side: f32| {
            chest
                * shift(side * 0.317, 0.565, 0.)
                * Mat4::from_rotation_z(
                    side * (0.043
                        + 0.018 * self.breath
                        + 0.27 * self.air
                        + 0.22 * self.strafe.abs()),
                )
        };
        let raised = if carrying { 0.49 * (1. - lower) } else { 0. };
        let rest = raised - stride * (if carrying { 0.24 } else { 0.76 });
        let right = shoulder(1.)
            * Mat4::from_rotation_y(-0.14 * self.reach)
            * Mat4::from_rotation_x(
                rest + (1.54 + self.pitch.clamp(-0.83, 0.82) - rest) * self.reach,
            );
        Joints {
            chest,
            head: neck * shift(0., 0.202, 0.),
            right,
            left: shoulder(-1.) * Mat4::from_rotation_x(0.76 * stride - 0.21 * self.reach),
            legs: [leg(1.), leg(-1.)],
        }
    }
}

fn shift(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(vec3(x, y, z))
}

struct Joints {
    chest: Mat4,
    head: Mat4,
    right: Mat4,
    left: Mat4,
    legs: [Mat4; 2],
}

#[derive(Debug, Default, PartialEq, Clone, Copy)]
enum View {
    #[default]
    Eyes,
    Follow,
    Front,
}

impl View {
    fn next(self) -> Self {
        match self {
            Self::Eyes => Self::Follow,
            Self::Follow => Self::Front,
            Self::Front => Self::Eyes,
        }
    }
}

// Sweep a padded lens through the same physical boxes as the player, including
// partial blocks. Inspect the cell below the segment for tall gates.
fn clearance(world: &World, from: Vec3, offset: Vec3) -> f32 {
    let to = from + offset;
    let pad = 0.16;
    let lo = (from.min(to) - pad).floor().as_ivec3();
    let hi = (from.max(to) + pad).floor().as_ivec3();
    let mut distance = offset.length();
    for x in lo.x..=hi.x {
        for y in lo.y - i32::from(world.has_gates())..=hi.y {
            for z in lo.z..=hi.z {
                for shape in world.collision_boxes([x, y, z]).into_iter().flatten() {
                    let [min, max] = shape.endpoints();
                    let padded =
                        Aabb::new(min.map(|v| v - pad as f64), max.map(|v| v + pad as f64))
                            .unwrap();
                    if let Some(hit) = padded.clip(
                        from.to_array().map(f64::from),
                        offset.to_array().map(f64::from),
                        distance as f64,
                    ) {
                        distance = hit.distance as f32;
                    }
                }
            }
        }
    }
    distance
}

pub(crate) struct Avatar {
    view: View,
    skin: Option<Skin>,
    default_human: OnceCell<Skin>,
    reported: Cell<Option<(super::super::Track,View,bool,bool)>>,
}

impl Avatar {
    pub(crate) fn new(pixels: Option<&RgbaImage>) -> Self {
        Self {
            view: View::Eyes,
            skin: pixels.and_then(Skin::new),
            default_human: OnceCell::new(),
            reported: Cell::new(None),
        }
    }
    #[cfg(feature="motion-evidence")]
    pub(crate) fn evidence_view(&mut self, n:usize) { self.view = [View::Eyes,View::Follow,View::Front][n]; }
    pub(crate) fn controls(&mut self, binds: Bindings) {
        if binds.pressed(Binding::Perspective) {
            self.view = self.view.next();
            if std::env::var("ATOMIC_GUI_PROBE").as_deref() == Ok("1") {
                eprintln!("Atomic camera: {:?}", self.view);
            }
        }
    }

    pub(crate) fn camera(
        &self,
        world: &World,
        pose: Pose,
        view: ClientView,
        eye: Vec3,
        look: Vec3,
    ) -> (Camera3D, bool) {
        if self.view != View::Eyes && pose.visible {
            if pose.track == super::super::Track::Donor {
                // Rustcraft camera.place/app_camera::shot_from: pull back
                // a normal 4-block distance from the eyes, not the torso,
                // independent of FOV; front reverses both yaw and pitch.
                // Against our native collision shapes use the conservative
                // swept envelope, not a point ray through a thin wall.
                let facing = if self.view == View::Front {-look} else {look};
                let offset = -facing.normalize_or_zero() * 4.;
                let room = clearance(world, eye, offset);
                if room > 0.78 && offset != Vec3::ZERO {
                    return (view.camera(eye + offset.normalize()*room, facing),false);
                }
                return (pose.camera(view, eye, look), true);
            }
            let front = self.view == View::Front;
            let flat = look.with_y(0.).normalize_or_zero();
            let pivot = pose.body.feet + Vec3::Y * 0.98;
            let v = if front {
                (0.08 + 0.46 * pose.body.pitch).clamp(-0.165, 0.86)
            } else {
                (0.10 - 0.65 * pose.body.pitch).clamp(-0.58, 1.1)
            };
            let distance =
                (1.38 / (0.5 * (view.fov_degrees as f32).to_radians()).tan()).clamp(2.8, 4.9);
            let offset =
                (flat * (if front { 1. } else { -1. }) * v.cos() + Vec3::Y * v.sin()) * distance;
            let room = clearance(world, pivot, offset);
            if room > 0.78 && flat != Vec3::ZERO {
                let dir = offset.normalize();
                return (view.camera(pivot + dir * room, -dir), false);
            }
        }
        (pose.camera(view, eye, look), true)
    }

    pub(super) fn forearm(&self, grip: Mat4) {
        if let Some(skin) = &self.skin {
            // Local +Y runs from the fist back along the forearm. The
            // selected item and the hand keep the same wrist pivot.
            let fist = vec3(-0.046, 0.167, -0.083);
            let axis = vec3(0.32, -0.46, 0.63).normalize();
            let pose = grip
                * Mat4::from_translation(fist + axis * 0.334)
                * Mat4::from_quat(Quat::from_rotation_arc(Vec3::Y, axis))
                * Mat4::from_rotation_y(-0.42);
            skin.draw(Region::RightArm, pose, vec3(0.202, 0.80, 0.202));
        } else {
            glove(grip);
        }
    }

    fn donor_skin(&self) -> &Skin {
        self.skin.as_ref().unwrap_or_else(||self.default_human.get_or_init(||
            Skin::new(&skin::original_explorer()).expect("valid original 64x64 skin")))
    }

    pub(super) fn donor_bare(&self, m:Mat4) {
        // bare() contains a model-space Y reflection: the donor cube is
        // originally defined in a Y-down skin net. Its lower end (the hand)
        // must sample the uncovered hand of the Y-up Atomic skin.
        self.donor_skin().draw(Region::RightArm,m,vec3(0.25,0.75,0.25));
    }

    pub(crate) fn draw(&self, pose: Pose, art: &GpuArt, first_person: bool) {
        if !pose.visible {
            return;
        }
        if std::env::var("ATOMIC_GUI_PROBE").as_deref()==Ok("1") {
            let now=(pose.track,self.view,first_person,pose.held.is_some());
            if self.reported.get()!=Some(now) {
                self.reported.set(Some(now));
                eprintln!("Atomic avatar: {:?} {:?} first={} held={} skin={}",pose.track,self.view,
                    first_person,pose.held.is_some(),if self.skin.is_some(){"profile"}else if pose.track==super::super::Track::Donor {"original-human"} else {"old-glove"});
            }
        }
        if first_person {
            pose.draw_hand(art, self);
            return;
        }
        if let Some(b)=pose.donor_body {
            let sizes=super::super::donor_pose::SIZES;
            let regions=[Region::Head,Region::Body,Region::RightArm,Region::LeftArm,Region::RightLeg,Region::LeftLeg];
            let skin = self.donor_skin();
            for (i,r) in regions.into_iter().enumerate() { skin.draw(r,b.pose[i],sizes[i]); }
            if let Some(held)=pose.held {
                let wrist=b.pose[2]*shift(0.,-sizes[2].y*0.5,0.);
                let model=match held { Held::Stack(item) if stack_model(item).is_none() =>
                    wrist*carried(Mat4::IDENTITY,item), _=>wrist*Mat4::from_scale(Vec3::splat(0.25)) };
                display_item(model,held,art);
            }
            return;
        }
        let joints = pose.body.joints(pose.held.is_some(), pose.lower);
        if let Some(skin) = &self.skin {
            skin.draw(Region::Head, joints.head, Vec3::splat(0.448));
            skin.draw(
                Region::Body,
                joints.chest * shift(0., 0.33, 0.),
                vec3(0.43, 0.66, 0.22),
            );
            for (joint, region) in [
                (joints.right, Region::RightArm),
                (joints.left, Region::LeftArm),
            ] {
                skin.draw(
                    region,
                    joint * shift(0., -0.23, 0.),
                    vec3(0.208, 0.66, 0.21),
                );
            }
            for (joint, region) in joints
                .legs
                .into_iter()
                .zip([Region::RightLeg, Region::LeftLeg])
            {
                skin.draw(
                    region,
                    joint * shift(0., -0.36, 0.),
                    vec3(0.212, 0.72, 0.214),
                );
            }
        } else {
            suit(&joints);
        }
        if let Some(held) = pose.held {
            let hand = joints.right
                * shift(0., -0.485, -0.075)
                * Mat4::from_rotation_x(-0.60 - 0.75 * pose.body.reach);
            let model = match held {
                Held::Stack(item) if stack_model(item).is_none() => {
                    hand * shift(0.062, -0.17, 0.11) * carried(Mat4::IDENTITY, item)
                }
                _ => hand * shift(0., 0., -0.124) * Mat4::from_scale(Vec3::splat(0.25)),
            };
            display_item(model, held, art);
        }
    }
}

// Atomic surveyor. The suit uses the cuff, graphite and luminous inlay of
// the field glove. Small trims are geometry so the silhouette reads in motion.
fn suit(j: &Joints) {
    let sea = rgb(29, 123, 132);
    let deep = rgb(21, 81, 98);
    let shell = rgb(43, 55, 65);
    let joint = rgb(24, 32, 44);
    let edge = rgb(84, 106, 119);
    let orange = rgb(255, 165, 50);
    let mint = rgb(98, 243, 219);
    let section = |pose: Mat4, center: [f32; 3], size: [f32; 3], c: Color| {
        part(pose, Vec3::from_array(center), Vec3::from_array(size), c)
    };
    let t = j.chest;
    section(t, [0., 0.325, 0.], [0.427, 0.635, 0.239], sea);
    section(t, [0., 0.09, 0.], [0.451, 0.101, 0.263], joint);
    section(t, [0., 0.09, -0.141], [0.093, 0.065, 0.03], orange);
    for side in [-1., 1.] {
        section(t, [0.15 * side, 0.39, -0.13], [0.052, 0.445, 0.028], shell);
    }
    section(t, [0., 0.413, -0.15], [0.226, 0.185, 0.046], deep);
    section(t, [0., 0.43, -0.18], [0.081, 0.081, 0.018], mint);
    section(t, [0., 0.37, 0.171], [0.335, 0.436, 0.155], shell);
    section(t, [0., 0.392, 0.253], [0.267, 0.224, 0.033], edge);
    section(t, [0., 0.392, 0.273], [0.20, 0.136, 0.02], joint);
    for x in [-0.055, 0., 0.055] {
        section(t, [x, 0.39, 0.29], [0.027, 0.082, 0.018], mint);
    }
    section(t, [0., 0.647, 0.], [0.472, 0.074, 0.321], orange);
    let h = j.head;
    section(h, [0., 0., 0.], [0.441, 0.414, 0.424], shell);
    section(h, [0., 0.153, 0.], [0.464, 0.115, 0.447], deep);
    section(h, [0., 0.08, -0.224], [0.462, 0.033, 0.053], orange);
    section(h, [0., -0.014, -0.217], [0.407, 0.169, 0.061], joint);
    section(h, [0., -0.011, -0.254], [0.346, 0.066, 0.021], mint);
    section(h, [0.089, 0.008, -0.268], [0.085, 0.02, 0.012], WHITE);
    section(h, [0., -0.149, -0.21], [0.163, 0.079, 0.043], edge);
    section(h, [0., 0.015, 0.216], [0.26, 0.06, 0.015], joint);
    section(h, [0., 0.015, 0.226], [0.15, 0.025, 0.012], orange);
    for side in [-1., 1.] {
        section(h, [side * 0.228, -0.02, 0.], [0.038, 0.155, 0.135], edge);
    }
    for (arm, side) in [(j.right, 1.), (j.left, -1.)] {
        section(arm, [0., -0.151, 0.], [0.184, 0.443, 0.20], sea);
        section(arm, [0., 0.044, 0.], [0.204, 0.117, 0.219], deep);
        section(arm, [0., -0.336, 0.], [0.193, 0.13, 0.209], shell);
        section(arm, [0., -0.352, 0.], [0.207, 0.045, 0.22], orange);
        section(arm, [0., -0.477, 0.], [0.18, 0.172, 0.192], shell);
        for digit in 0..4 {
            section(
                arm,
                [-0.066 + digit as f32 * 0.044, -0.548, -0.056],
                [0.039, 0.07, 0.096],
                edge,
            );
        }
        section(
            arm,
            [-side * 0.091, -0.48, -0.04],
            [0.054, 0.087, 0.109],
            shell,
        );
        section(arm, [0., -0.47, 0.101], [0.15, 0.093, 0.02], edge);
        section(arm, [0., -0.46, 0.117], [0.084, 0.018, 0.013], mint);
    }
    for leg in j.legs {
        section(leg, [0., -0.318, 0.], [0.202, 0.628, 0.215], shell);
        section(leg, [0., -0.39, -0.109], [0.177, 0.128, 0.047], deep);
        section(leg, [0., -0.595, -0.023], [0.21, 0.25, 0.272], joint);
        section(leg, [0., -0.505, -0.022], [0.212, 0.045, 0.274], sea);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{Action, Input, Motion};
    fn pose(feet: Vec3) -> Pose {
        let mut m=Motion::new(feet, 0., 0., None);
        m.track=super::super::super::Track::Authored;
        m.advance(Input {
            feet,
            yaw: 0.,
            pitch: 0.,
            grounded: true,
            flying: false,
            active: true,
            held: None,
            action: Action::Idle,
            ticks: 1,
            alpha: 0.,
        })
    }

    #[test]
    fn camera_cycles_and_respects_walls_without_moving_the_player() {
        let mut world = World::starter();
        let start = vec3(0.5, 1., 0.5);
        let pose = pose(start);
        let eye = start + 1.62 * Vec3::Y;
        let mut actor = Avatar::new(None);
        let camera =
            |a: &Avatar, w: &World| a.camera(w, pose, ClientView::default(), eye, Vec3::NEG_Z);
        assert_eq!(camera(&actor, &world).0.position, eye);
        actor.view = actor.view.next();
        let (rear, first) = camera(&actor, &world);
        assert!(!first && rear.position.z > 3.);
        assert!(world.set([0, 2, 2], true));
        let (rear, first) = camera(&actor, &world);
        assert!(!first && (rear.position.z - 1.84).abs() < 0.001);
        assert!(world.set([0, 2, 1], true));
        assert!(camera(&actor, &world).1);
        actor.view = actor.view.next();
        assert!(camera(&actor, &world).0.position.z < 0.);
        actor.view = actor.view.next();
        assert_eq!(actor.view, View::Eyes);
        assert_eq!(pose.body.feet, start);
    }

    #[test]
    fn donor_camera_starts_from_eyes_and_stays_four_blocks_at_any_fov() {
        let mut w=World::starter();
        let feet=vec3(0.5,1.,0.5);
        let eye=feet+Vec3::Y*1.62;
        let mut m=Motion::new(feet,0.,0.,None);
        let p=m.advance(Input{feet,yaw:0.,pitch:0.,grounded:true,flying:false,active:true,held:None,action:Action::Idle,ticks:1,alpha:0.});
        assert_eq!(p.track,super::super::super::Track::Donor);
        let mut a=Avatar::new(None);a.view=View::Follow;
        for fov in [30,70,110] {
            let (cam,first)=a.camera(&w,p,ClientView{fov_degrees:fov,..Default::default()},eye,Vec3::NEG_Z);
            assert!(!first);
            assert!(cam.position.abs_diff_eq(eye+Vec3::Z*4.,1e-6));
            assert!((cam.target-cam.position).normalize().abs_diff_eq(Vec3::NEG_Z,1e-6));
        }
        assert!(w.set([0,2,2],true));
        let (c,first)=a.camera(&w,p,ClientView::default(),eye,Vec3::NEG_Z);
        assert!(!first && c.position.z <= 1.84001);
        assert!(w.set([0,2,1],true));assert!(a.camera(&w,p,ClientView::default(),eye,Vec3::NEG_Z).1);
        a.view=View::Front;
        let looking=vec3(0.,-0.2,-(1f32-0.04).sqrt());
        let (front,first)=a.camera(&World::starter(),p,ClientView::default(),eye,looking);
        assert!(!first && front.position.abs_diff_eq(eye+looking*4.,1e-5));
        assert!((front.target-front.position).normalize().abs_diff_eq(-looking,1e-5));
    }

    #[test]
    fn half_block_only_stops_the_camera_at_the_occupied_height() {
        let mut world = World::starter();
        assert!(world.put_slab([0, 2, 1], crate::geometry::SlabKind::Bottom));
        let offset = Vec3::Z * 3.;
        assert!((clearance(&world, vec3(0.5, 2.15, 0.5), offset) - 0.34).abs() < 1e-5);
        assert_eq!(clearance(&world, vec3(0.5, 2.85, 0.5), offset), 3.);
    }

    #[test]
    fn opposite_limbs_and_eye_and_shoulder_strike_share_one_phase() {
        let mut body = pose(Vec3::ZERO).body;
        body.step = 0.62;
        let j = body.joints(false, 0.);
        let z = |m: Mat4| m.transform_vector3(Vec3::NEG_Y).z;
        assert!(z(j.legs[0]) < 0. && z(j.legs[1]) > 0.);
        assert!(z(j.right) > 0. && z(j.left) < 0.);
        let mut motion = Motion::new(Vec3::ZERO, 0., 0., None);
        motion.track=super::super::super::Track::Authored; // exact original presenter regression
        let mut i = Input {
            feet: Vec3::ZERO,
            yaw: 0.,
            pitch: 0.,
            grounded: true,
            flying: false,
            active: true,
            held: None,
            action: Action::Mining,
            ticks: 0,
            alpha: 0.,
        };
        let rest = motion.advance(i);
        i.ticks = 1;
        i.alpha = 0.5;
        let hit = motion.advance(i);
        assert!(hit.body.reach > 0.999);
        assert!(z(hit.body.joints(false, 0.).right) < -0.92);
        assert!(hit.grip.w_axis.z < rest.grip.w_axis.z - 0.28);
        i.ticks = 2;
        i.alpha = 0.;
        let reset = motion.advance(i);
        assert_eq!(reset.body.reach, 0.);
        assert!(reset.grip.abs_diff_eq(rest.grip, 0.0025));
    }
}
