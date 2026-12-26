//! Cosmetic state fed by the existing controllers. No world writes, gameplay
//! clock, loot randomness or serialized avatar state belong in this module.

pub(crate) mod relief;
mod render;
mod donor_pose;
mod eat;
#[cfg(feature="motion-evidence")]
mod evidence;
#[cfg(feature="motion-evidence")]
pub use evidence::capture;
pub(crate) use render::{Avatar, draw_drops, inspect};
mod rustcraft;
#[cfg(test)]
mod tests;
mod voxel;

use crate::{
    ClientView, Material, catalog::Item, creative_palette::Selection, shared_cubes::CubeEntry,
};
use macroquad::prelude::{Camera3D, Mat4, Vec3};
use rustcraft::Sway;
use voxel::{Hand, Walk};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Held {
    Stack(Item),
    Legacy(Material),
    Shared(&'static CubeEntry),
}

impl PartialEq for Held {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Stack(a), Self::Stack(b)) => a == b,
            (Self::Legacy(a), Self::Legacy(b)) => a == b,
            (Self::Shared(a), Self::Shared(b)) => a.java_key() == b.java_key(),
            _ => false,
        }
    }
}

impl From<Selection> for Held {
    fn from(value: Selection) -> Self {
        match value {
            Selection::Legacy(kind) => Self::Legacy(kind),
            Selection::Shared(cube) => Self::Shared(cube),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Idle,
    Miss,
    Mining,
    Broken,
    Used,
    Placed,
}

#[derive(Clone, Copy)]
pub(crate) struct Input {
    pub feet: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub flying: bool,
    pub grounded: bool,
    pub active: bool,
    pub held: Option<Held>,
    pub action: Action,
    pub ticks: u16,
    pub alpha: f64,
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(crate) enum Track { Integration, Donor, Authored }
pub(crate) struct Motion {
    track: Track,
    visual_tick: f32,
    walk: Walk,
    hand: Hand<Held>,
    sway: Sway,
    last_feet: Vec3,
    carry: f64,
    pending_distance: f32,
    was_mining: bool,
    mining_stroke: bool,
    breath: f32,
    airborne: f32,
    travel: Vec3,
    previous_yaw: f32,
    pub(crate) bobbing: bool,
    report: bool,
    saw_step: bool,
    visual_meter: Option<crate::atelier264::FrameMeter>,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct FoodPose {
    pub item: Item,
    pub remaining: i32,
    pub total: i32,
}

#[derive(Clone, Copy)]
pub(crate) struct Pose {
    track: Track,
    food: Option<FoodPose>,
    donor_body: Option<donor_pose::Biped>,
    tilt: Mat4,
    grip: Mat4,
    held: Option<Held>,
    visible: bool,
    swing: f32,
    lower: f32,
    body: render::Body,
}

impl Motion {
    fn default_track() -> Track {
        // The production code always chooses the donor. Only feature-only CI
        // can request an older presenter, in an isolated disposable profile.
        #[cfg(feature="motion-evidence")]
        if std::env::var("ATOMIC_GUI_PROBE").as_deref() == Ok("1") {
            match std::env::var("ATOMIC_MOTION_TRACK").as_deref() {
                Ok("Integration") => return Track::Integration,
                Ok("Authored") => return Track::Authored,
                Ok("Donor") => return Track::Donor,
                _ => {}
            }
        }
        Track::Donor
    }
    pub(crate) fn new(feet: Vec3, yaw: f32, pitch: f32, held: Option<Held>) -> Self {
        Self {
            track: Self::default_track(), // candidate: direct donor after numerical and native comparison
            visual_tick: 0.,
            walk: Walk::new(yaw),
            hand: Hand::raised(held),
            sway: Sway::new(yaw, pitch),
            last_feet: feet,
            carry: 0.,
            pending_distance: 0.,
            was_mining: false,
            mining_stroke: false,
            breath: 0.,
            airborne: 0.,
            travel: Vec3::ZERO,
            previous_yaw: yaw,
            bobbing: true,
            report: std::env::var("ATOMIC_GUI_PROBE").as_deref() == Ok("1"),
            saw_step: false,
            visual_meter: crate::atelier264::FrameMeter::opt_in(),
        }
    }

    pub(crate) fn apply_view(&mut self, view:crate::ClientView) {
        self.bobbing=view.view_bobbing;
    }

    pub(crate) fn reset(&mut self, feet: Vec3, yaw: f32, pitch: f32, held: Option<Held>) {
        self.walk = Walk::new(yaw);
        self.sway = Sway::new(yaw, pitch);
        self.hand = Hand::raised(held);
        self.last_feet = feet;
        self.pending_distance = 0.;
        self.was_mining = false;
        self.mining_stroke = false;
        self.airborne = 0.;
        self.travel = Vec3::ZERO;
        self.previous_yaw = yaw;
    }

    /// Cosmetic adapter only. The active consumption clock belongs to
    /// FoodUse, not to this visual system. Keep all existing swing and body
    /// evolution exactly as before; override only the right-hand transform.
    pub(crate) fn advance_using(&mut self,input:Input,food:Option<FoodPose>)->Pose {
        let mut pose=self.advance(input);
        if let Some(use_pose)=food.filter(|f|input.active && !input.flying && f.remaining>0
            && f.remaining<f.total && input.held==Some(Held::Stack(f.item))
            && pose.held==Some(Held::Stack(f.item)) && pose.track==Track::Donor) {
            let partial=input.alpha as f32;
            let base=pose.tilt*self.sway.view(partial,input.yaw,input.pitch);
            pose.grip=base*eat::grip(use_pose.remaining,use_pose.total,partial,pose.lower);
            pose.food=Some(use_pose);
        }
        // The Atomic start frame explicitly consumes no use tick. Present
        // the already raised hand there, rather than invoking a donor
        // remaining+1 interpolation before the first game tick has elapsed.
        pose
    }

    pub(crate) fn advance(&mut self, input: Input) -> Pose {
        if let Some(m)=&mut self.visual_meter {m.sample();}
        let Input {
            feet,
            yaw,
            pitch,
            flying,
            grounded,
            active,
            held,
            action,
            ticks,
            alpha,
        } = input;
        let displacement = feet - self.last_feet;
        let duration = (f64::from(ticks) + alpha - self.carry).max(0.);
        if !active || displacement.length_squared() > 4.0 {
            // A modal transition, respawn or teleport must not become a giant stride.
            self.reset(feet, yaw, pitch, held);
        } else {
            self.breath = (self.breath + duration as f32 * 0.09).rem_euclid(std::f32::consts::TAU);
            let airborne = if !grounded && !flying { 1. } else { 0. };
            self.airborne += (airborne - self.airborne) * (1. - (-0.65 * duration as f32).exp());
            // Split actual post-collision travel at the controller's tick boundaries.
            // At high FPS a tick contains several input frames. A slow frame may
            // finish one tick and cross another. Count each bit of distance once.
            let planar = displacement.with_y(0.);
            let distance = planar.length();
            if distance > 1e-6 {
                let weight = if self.travel == Vec3::ZERO { 1. } else { 1. - (-duration as f32).exp() };
                self.travel = self.travel.lerp(planar / distance, weight);
            }
            let mut assigned = 0.;
            for index in 0..ticks {
                let end = if duration > 0. {
                    ((f64::from(index + 1) - self.carry) / duration).clamp(0., 1.) as f32
                } else {
                    1.
                };
                let part = distance * end;
                let moved = self.pending_distance + (part - assigned);
                self.previous_yaw = self.walk.body_yaw;
                self.walk.tick(moved, yaw, flying, grounded);
                self.pending_distance = 0.;
                assigned = part;
                self.sway.tick(yaw, pitch);
                self.hand.tick(held);
            }
            self.pending_distance += distance - assigned;
            let mining = action == Action::Mining;
            let started =
                self.hand
                    .advance(duration, action != Action::Idle, mining && self.was_mining);
            if started {
                self.mining_stroke = mining;
            }
            if action == Action::Placed {
                self.hand.used();
            }
            if self.report
                && (started || matches!(action, Action::Placed | Action::Used | Action::Broken))
            {
                eprintln!("Atomic motion action {action:?} started={started}");
            }
            self.was_mining = mining;
        }
        self.last_feet = feet;
        self.carry = alpha;
        if active { self.visual_tick += duration as f32; }
        let partial = alpha as f32;
        let stride = self.walk.stride(partial);
        let tilt = if self.bobbing {
            rustcraft::tilt(stride)
        } else {
            Mat4::IDENTITY
        };
        let (shown, lower, swing) = self.hand.pose(partial);
        let (phase, speed) = self.walk.sample(partial);
        let heading = self.previous_yaw
            + voxel::angle(self.walk.body_yaw - self.previous_yaw) * partial;
        let forward = Vec3::new(heading.sin(), 0., -heading.cos());
        let weight = phase.sin() * speed * (1. - self.airborne);
        let body = render::Body {
            feet,
            yaw: heading,
            look_yaw: voxel::angle(yaw - heading).clamp(-1.48, 1.48),
            pitch,
            step: weight * self.travel.dot(forward),
            strafe: weight * self.travel.dot(forward.cross(Vec3::Y)),
            breath: self.breath.sin(),
            air: self.airborne,
            reach: render::arc(swing, self.mining_stroke),
        };
        let base = tilt * self.sway.view(partial, yaw, pitch);
        let grip = match self.track {
            Track::Integration => base * rustcraft::arm_offset(lower) * rustcraft::whack(swing),
            Track::Donor if shown.is_none() => base * donor_pose::bare(swing, lower),
            Track::Donor => base * rustcraft::arm_offset(lower) * rustcraft::whack(swing),
            Track::Authored => base * rustcraft::arm_offset(lower) * body.hand_rest() * render::stroke(shown, swing, self.mining_stroke),
        };
        let donor_body = if self.track == Track::Donor {
            Some(donor_pose::biped(feet, heading, body.look_yaw, pitch, phase, speed, self.visual_tick, swing, shown.is_some()))
        } else { None };
        if self.report && !self.saw_step && stride.1 > 0.01 && tilt != Mat4::IDENTITY {
            self.saw_step = true;
            let (phase, speed) = self.walk.sample(partial);
            eprintln!(
                "Atomic motion grounded step phase={phase:.5} speed={speed:.5} bob={:.5}",
                stride.1
            );
        }
        Pose {
            track: self.track, food:None, donor_body,
            tilt,
            grip,
            held: shown,
            visible: active,
            swing,
            lower,
            body,
        }
    }
}

impl Pose {
    pub(crate) fn visible_first_person_stack(self,first_person:bool,art:&crate::render_assets::GpuArt)->Option<Item> {
        match self.held {
            Some(Held::Stack(item)) if first_person && self.visible && item!=Item::CobblestoneSlab
                && crate::render_assets::item_block(item).is_none() && art.item_sprite(item).is_some()=>Some(item),
            _=>None,
        }
    }
    pub(crate) fn visible_food(self,first_person:bool,art:&crate::render_assets::GpuArt)->Option<FoodPose> {
        self.food.filter(|f|self.visible_first_person_stack(first_person,art)==Some(f.item))
    }
    pub(crate) fn camera(self, view: ClientView, eye: Vec3, look: Vec3) -> Camera3D {
        let mut camera = view.camera(eye, look);
        if self.tilt != Mat4::IDENTITY {
            // Inverse view transform only. Target selection, save data and
            // collision continue to use the unmodified eyes and facing.
            let inverse = (self.tilt * Mat4::look_at_rh(eye, eye + look, Vec3::Y)).inverse();
            camera.position = inverse.w_axis.truncate();
            camera.target = camera.position - inverse.z_axis.truncate();
            camera.up = inverse.y_axis.truncate();
        }
        camera
    }
}
/// Packaged replay on a real starter save model. The animation never receives
/// a mutable world, inventory, RNG or player. Native input is checked in CI.
pub(crate) fn verify() -> Result<serde_json::Value, crate::Failure> {
    use crate::{
        movement::Player,
        survival::{Mining, Survival},
        survival_app::{dry_grounded, ordinary_target},
    };
    let mut world = Survival::starter_world();
    let mut inventory = Survival::new();
    let mut player = Player::spawn(&world);
    let mut motion = Motion::new(player.position(), 0., -0.55, None);
    let mut frame = Input {
        feet: player.position(),
        yaw: 0.,
        pitch: -0.55,
        flying: false,
        grounded: dry_grounded(&player, &world),
        active: true,
        held: None,
        action: Action::Mining,
        ticks: 1,
        alpha: 0.,
    };
    let look = Vec3::new(0., frame.pitch.sin(), -frame.pitch.cos());
    let ray = |w: &crate::World, p: &Player| {
        ordinary_target(
            w,
            p.eye().to_array().map(f64::from),
            look.to_array().map(f64::from),
        )
        .map(|hit| hit.cell)
    };
    let target = ray(&world, &player);
    if target != Some([0, 2, 4]) || !frame.grounded {
        return Err("motion test requires the visible starter log".into());
    }
    let mut starts = 0;
    let mut moving_samples = 0;
    let mut ticks = 0;
    loop {
        ticks += 1;
        if ticks > 200 {
            return Err("failed to mine with motion enabled".into());
        }
        frame.action =
            match inventory.mine_with_grounded(&mut world, target, true, 0, 1, frame.grounded) {
                Mining::Progress(..) => Action::Mining,
                Mining::Broken => Action::Broken,
                _ => return Err("unexpected result in motion replay".into()),
            };
        let pose = motion.advance(frame);
        if !pose.grip.is_finite() {
            return Err("non-finite swing pose".into());
        }
        if pose.swing == 0. {
            starts += 1;
        } else {
            moving_samples += 1;
        }
        if frame.action == Action::Broken {
            break;
        }
        if ray(&world, &player) != target {
            return Err("pose changed the interaction ray".into());
        }
    }
    if starts < 2 || moving_samples == 0 || inventory.pickup(player.position().to_array(), 10) != 1
    {
        return Err("expected repeated swings and one actual pickup".into());
    }
    frame.held = inventory.slots[0].map(|s| Held::Stack(s.item));
    frame.action = Action::Idle;
    let mut changed_on = 0;
    let mut bobbed = false;
    let mut lowered = false;
    for tick in 1..=32 {
        player.tick_ordinary(&world, Vec3::NEG_Z, false, 0.05);
        frame.feet = player.position();
        frame.grounded = dry_grounded(&player, &world);
        let pose = motion.advance(frame);
        if pose.held == Some(Held::Stack(Item::Log)) && changed_on == 0 {
            changed_on = tick;
        }
        lowered |= pose.lower > 0.99;
        let camera = pose.camera(ClientView::default(), player.eye(), look);
        bobbed |= camera.position.distance(player.eye()) > 0.001;
    }
    if !bobbed || changed_on != 3 || !lowered || (frame.feet.z - 4.3).abs() > 1e-5 {
        return Err("equip, walking or wall contact failed".into());
    }
    frame.active = false;
    let hidden = motion.advance(frame);
    if hidden.visible || hidden.swing != 0. || hidden.tilt != Mat4::IDENTITY {
        return Err("modal transition left a visible action".into());
    }
    Ok(serde_json::json!({
        "scope":"starter controller and visual transforms only",
        "log_ticks":ticks, "swing_starts":starts, "moving_samples":moving_samples,
        "equipped_tick":changed_on, "wall_z":frame.feet.z, "bobbed":bobbed, "hidden_on_menu":!hidden.visible,
    }))
}
