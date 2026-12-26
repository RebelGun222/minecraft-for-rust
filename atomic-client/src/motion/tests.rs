use super::*;
use macroquad::prelude::vec3;
use serde::Deserialize;
use std::f32::consts::{PI, TAU};

type Sample = ([f32; 9], [f32; 8], [f32; 16], [f32; 16]);
#[derive(Deserialize)]
struct Transcript {
    rustcraft_restart: Vec<bool>,
    samples: Vec<Sample>,
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 1.0e-6, "{a:?} vs {b:?}");
}
fn matrix(a: Mat4, b: Mat4) {
    for (x, y) in a.to_cols_array().into_iter().zip(b.to_cols_array()) {
        close(x, y);
    }
}

#[test]
fn independent_pinned_walk_camera_equip_and_swing_transcript() {
    let record: Transcript =
        serde_json::from_str(include_str!("../../../tools/motion-probe264/samples.json")).unwrap();
    assert_eq!(record.samples.len(), 96);
    assert_eq!(
        record.rustcraft_restart,
        [true, false, false, false, true, true, true, true, true]
    );
    let mut walk = Walk::new(0.);
    let mut hand = Hand::<u8>::raised(None);
    for (n, (input, expected, tilt, grip)) in record.samples.into_iter().enumerate() {
        let [
            tick,
            dist,
            yaw,
            fly,
            supported,
            item,
            request,
            use_now,
            alpha,
        ] = input;
        assert_eq!(n / 4, tick as usize);
        assert_eq!(alpha, [0., 0.25, 0.5, 0.875][n % 4]);
        if n % 4 == 0 {
            walk.tick(dist, yaw, fly != 0., supported != 0.);
            hand.tick((item != 0.).then_some(item as u8));
            let began = hand.advance(1., request != 0., false);
            if tick == 3. {
                assert!(began && !record.rustcraft_restart[3]);
            }
            if use_now != 0. {
                hand.used();
            }
        }
        let (pos, speed) = walk.sample(alpha);
        let (phase, bob) = walk.stride(alpha);
        let (shown, lower, swing) = hand.pose(alpha);
        let actual = [
            pos,
            speed,
            walk.body_yaw,
            phase,
            bob,
            shown.unwrap_or(0) as f32,
            lower,
            swing,
        ];
        for (a, b) in actual.into_iter().zip(expected) {
            close(a, b);
        }
        matrix(rustcraft::tilt((phase, bob)), Mat4::from_cols_array(&tilt));
        matrix(
            rustcraft::arm_offset(lower) * rustcraft::whack(swing),
            Mat4::from_cols_array(&grip),
        );
    }
}

fn input() -> Input {
    Input {
        feet: Vec3::ZERO,
        yaw: 0.,
        pitch: 0.,
        grounded: true,
        flying: false,
        active: true,
        held: None,
        action: Action::Idle,
        ticks: 0,
        alpha: 0.,
    }
}
fn start() -> Motion {
    Motion::new(Vec3::ZERO, 0., 0., None)
}

#[test]
fn swing_cooldown_and_age_are_independent_of_frame_rate() {
    for fps in [10, 20, 30, 60, 120, 144, 240] {
        let mut m = start();
        let mut i = input();
        i.action = Action::Miss;
        m.advance(i);
        i.action = Action::Idle;
        let mut prev = 0;
        for n in 1..=fps {
            let t = n as f64 * 20. / fps as f64;
            i.ticks = t.floor() as u16 - prev;
            i.alpha = t.fract();
            prev = t.floor() as u16;
            let p = m.advance(i);
            close(p.swing, if t + 1e-7 < 6. { (t / 6.) as f32 } else { 0. });
            assert!(p.grip.is_finite());
        }
        let mut h = Hand::<u8>::raised(None);
        assert!(h.advance(0., true, false));
        let mut restarts = 0;
        for n in 1..=fps {
            if h.advance(20. / fps as f64, true, true) {
                restarts += 1;
            }
            close(
                h.pose(0.).2,
                ((20. * n as f64 / fps as f64) % 3. / 6.) as f32,
            );
        }
        assert_eq!(restarts, 6);
    }
}

#[test]
fn distance_is_partitioned_once_even_when_a_frame_spans_two_ticks() {
    let mut reference = None;
    for fps in [20, 10, 30, 60, 120, 144, 240] {
        let mut m = start();
        let mut i = input();
        let mut prev = 0;
        for frame in 1..=fps {
            let t = frame as f64 * 20. / fps as f64;
            i.feet.z = -(0.125 * t) as f32;
            i.ticks = t.floor() as u16 - prev;
            i.alpha = t.fract();
            prev = t.floor() as u16;
            m.advance(i);
        }
        close(m.walk.stride(1.).1, 0.1 * (1. - 0.6_f32.powi(20)));
        let state = [
            m.walk.sample(1.).0,
            m.walk.sample(1.).1,
            m.walk.stride(1.).0,
            m.walk.stride(1.).1,
        ];
        let expected = reference.get_or_insert(state);
        for (a, b) in state.into_iter().zip(*expected) {
            assert!((a - b).abs() < 4e-6, "{fps}: {a} vs {b}");
        }
        close(m.pending_distance, 0.);
    }
}

#[test]
fn blocked_airborne_and_flight_inputs_do_not_create_ground_steps() {
    for (grounded, flying, travel) in [(true, false, 0.), (false, false, 0.22), (false, true, 0.28)]
    {
        let mut m = start();
        let mut i = input();
        i.ticks = 1;
        i.grounded = grounded;
        i.flying = flying;
        for _ in 0..30 {
            i.feet.x += travel;
            let p = m.advance(i);
            assert_eq!(p.tilt, Mat4::IDENTITY);
        }
        if flying || travel == 0. {
            close(m.walk.sample(1.).1, 0.);
        }
    }
}

#[test]
fn full_slot_identity_and_equip_cancellation_do_not_swap_on_a_single_tick() {
    let a = Some(Held::Stack(Item::Log));
    let b = Some(Held::Stack(Item::Planks));
    let mut h = Hand::raised(a);
    h.tick(b);
    assert_eq!(h.pose(0.5).0, a);
    close(h.pose(0.5).1, 0.2);
    h.tick(a);
    assert_eq!(h.pose(1.), (a, 0., 0.));
    for _ in 0..2 {
        h.tick(b);
        assert_eq!(h.pose(1.).0, a);
    }
    h.tick(b);
    assert_eq!(h.pose(1.), (b, 1., 0.));
    for _ in 0..3 {
        h.tick(b);
    }
    assert_eq!(h.pose(1.), (b, 0., 0.));
    // VoxelCraft item_used only clears current height. On the third
    // lifting tick the preceding height is still 0.8. A settled raised
    // hand instead interpolates from height 1.
    h.used();
    close(h.pose(0.).1, 0.2);
    close(h.pose(0.5).1, 0.6);
    close(h.pose(1.).1, 1.);
    for _ in 0..4 {
        h.tick(b);
    }
    h.used();
    close(h.pose(0.).1, 0.);
    close(h.pose(0.5).1, 0.5);
    close(h.pose(1.).1, 1.);
}

#[test]
fn yaw_wrap_and_rapid_turn_do_not_spin_sway_through_a_full_turn() {
    let mut sway = Sway::new(TAU - 0.01, 0.);
    sway.tick(0.01, 0.);
    assert!(sway.view(0.5, 0.01, 0.).abs_diff_eq(Mat4::IDENTITY, 0.002));
    let mut walk = Walk::new(0.);
    walk.tick(0., PI, false, true);
    close(voxel::angle(PI - walk.body_yaw).abs(), 85_f32.to_radians());
}

#[test]
fn menu_pause_respawn_and_disabled_bobbing_have_no_stale_effect() {
    let mut m = start();
    let mut i = input();
    i.ticks = 1;
    i.action = Action::Mining;
    i.feet.x += 0.2;
    m.advance(i);
    i.feet.x += 0.2;
    let moving = m.advance(i);
    assert!(moving.swing > 0. && moving.tilt != Mat4::IDENTITY);
    m.bobbing = false;
    let off = m.advance(i);
    assert_eq!(off.tilt, Mat4::IDENTITY);
    assert!(off.swing > 0.);
    i.active = false;
    let hidden = m.advance(i);
    assert!(!hidden.visible);
    close(hidden.swing, 0.);
    m.bobbing = true;
    i.active = true;
    i.action = Action::Idle;
    i.feet.y += 50.;
    assert_eq!(m.advance(i).tilt, Mat4::IDENTITY);
    close(m.walk.sample(1.).1, 0.);
}

#[test]
fn persisted_view_bobbing_switches_camera_and_hand_tilt_without_changing_walk_or_swing() {
    let mut enabled=start();
    let mut disabled=start();
    let off_view=ClientView{view_bobbing:false,..Default::default()};
    disabled.apply_view(off_view);
    let mut i=input();
    i.ticks=1;
    i.action=Action::Mining;
    for _ in 0..4{
        i.feet.x+=0.20;
        enabled.advance(i);
        disabled.advance(i);
    }
    i.feet.x+=0.20;
    let on=enabled.advance(i);
    let off=disabled.advance(i);
    assert_ne!(on.tilt,Mat4::IDENTITY);
    assert_eq!(off.tilt,Mat4::IDENTITY);
    assert_ne!(on.grip,off.grip);
    assert_eq!(on.swing,off.swing);
    assert_eq!(enabled.walk.sample(1.),disabled.walk.sample(1.));
    assert_eq!(on.body.feet,off.body.feet);
    // Real pause reset semantics: setting stays disabled and only an explicit
    // resumed host value can enable the same previously working bobbing.
    disabled.reset(i.feet,i.yaw,i.pitch,i.held);
    for _ in 0..2{i.feet.x+=0.20;assert_eq!(disabled.advance(i).tilt,Mat4::IDENTITY);}
    disabled.apply_view(ClientView::default());
    i.feet.x+=0.20;
    assert_ne!(disabled.advance(i).tilt,Mat4::IDENTITY);
}

#[test]
fn projection_preserves_fov_and_applies_tilt_only_to_the_view() {
    let mut m = start();
    let mut i = input();
    i.ticks = 1;
    i.feet.x += 0.225;
    m.advance(i);
    i.feet.x += 0.225;
    let pose = m.advance(i);
    let eye = vec3(0.5, 2.62, 5.5);
    let look = vec3(0.2, -0.5, -1.).normalize();
    let view = ClientView {
        fov_degrees: 70,
        ..ClientView::default()
    };
    let cam = pose.camera(view, eye, look);
    close(cam.fovy, 70_f32.to_radians());
    let direct = pose.tilt * Mat4::look_at_rh(eye, eye + look, Vec3::Y);
    let sampled = Mat4::look_at_rh(cam.position, cam.target, cam.up);
    assert!(
        direct.abs_diff_eq(sampled, 3e-6),
        "{direct:?} != {sampled:?}"
    );
    let raw = view.camera(eye, look);
    assert_eq!(raw.position, eye);
    assert_eq!(raw.target, eye + look);
}

#[test]
fn controller_replay_uses_the_existing_reach_mining_pickup_and_body() {
    let r = verify().unwrap();
    assert_eq!(r["log_ticks"], 60);
    assert_eq!(r["equipped_tick"], 3);
    assert_eq!(r["swing_starts"], 20);
    assert_eq!(r["moving_samples"], 40);
}

#[test]
fn walking_visuals_cannot_extend_or_shorten_the_ordinary_ray_or_change_a_save() {
    use crate::{movement::Player, survival::Survival, survival_app::ordinary_target};
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("boundary.json");
    let mut world = crate::World::starter();
    assert!(world.place([0, 2, 0], Material::Wood));
    let p = Player::spawn(&world);
    let state = Survival::new();
    state.save(&world, &path).unwrap();
    let initial = std::fs::read(&path).unwrap();
    let mut motion = start();
    let mut i = input();
    i.ticks = 1;
    for _ in 0..8 {
        i.feet.x += 0.12;
        let pose = motion.advance(i);
        for (distance, expected) in [(4.49, true), (4.5, true), (4.51, false)] {
            let eye = [0.5, p.eye().y as f64, 1. + distance];
            let look = [0., 0., -1.];
            let ray = || ordinary_target(&world, eye, look).map(|x| x.cell);
            assert_eq!(ray(), expected.then_some([0, 2, 0]));
            let logical = Vec3::from_array(eye.map(|v| v as f32));
            let _display = pose.camera(ClientView::default(), logical, Vec3::NEG_Z);
            assert_eq!(ray(), expected.then_some([0, 2, 0]));
        }
    }
    state.save(&world, &path).unwrap();
    assert_eq!(initial, std::fs::read(&path).unwrap());
}

#[test]
fn forward_backward_and_strafe_follow_real_displacement() {
    let sample = |dir: Vec3| {
        let mut motion = start();
        let mut i = input();
        i.ticks = 1;
        for _ in 0..4 {
            i.feet += dir * 0.12;
            motion.advance(i);
        }
        i.feet += dir * 0.12;
        motion.advance(i).body
    };
    let forward = sample(Vec3::NEG_Z);
    let back = sample(Vec3::Z);
    let side = sample(Vec3::X);
    assert!(forward.step.abs() > 0.25);
    close(forward.step, -back.step);
    close(side.step, 0.);
    close(side.strafe, forward.step);
    close(sample(Vec3::ZERO).step, 0.);
}

#[test]
fn donor_hand_stays_at_least_partly_inside_foreground_during_normal_walk_and_mining() {
    use macroquad::prelude::{vec3,Mat4};
    let mut m=start();
    assert_eq!(m.track,Track::Donor);
    let mut i=input();
    let proj=Mat4::perspective_rh_gl(70f32.to_radians(),16./9.,0.05,4.);
    for n in 0..90 {
        i.ticks=u16::from(n>0&&n%3==0);i.alpha=f64::from(n%3)/3.;
        i.action=if n<30 {Action::Idle}else{Action::Mining};
        i.grounded=!(44..66).contains(&n);
        if i.ticks>0&&n<30 {i.feet+=Vec3::NEG_Z*0.11;}
        let p=m.advance(i);
        let mut lo=Vec3::splat(f32::INFINITY);let mut hi=Vec3::splat(f32::NEG_INFINITY);
        for x in [-0.125,0.125]{for y in [-0.375,0.375]{for z in [-0.125,0.125]{
          let q=p.grip.transform_point3(vec3(x,y,z));
          assert!(q.is_finite() && q.z < -0.05);
          let q=proj.project_point3(q);lo=lo.min(q);hi=hi.max(q);
        }}}
        assert!(lo.x<1.&&hi.x>-1.&&lo.y<1.&&hi.y>-1.,"donor frame {n}: {lo:?} {hi:?}");
    }
}

#[test]
fn authored_empty_hand_stays_visible_during_jump_and_repeated_digging() {
    let mut motion = start();
    motion.track = Track::Authored; // preserve old presenter contract independently
    let mut i = input();
    i.action = Action::Mining;
    for n in 0..90 {
        i.alpha = f64::from(n % 3) / 3.;
        i.ticks = u16::from(n > 0 && n % 3 == 0);
        i.grounded = !(10..56).contains(&n);
        let pose = motion.advance(i);
        let palm = pose.grip.transform_point3(vec3(-0.026, 0.145, -0.034));
        assert!(palm.z < -0.55 && palm.x.abs() < -palm.z * 0.91 && palm.y.abs() < -palm.z * 0.70);
        if n == 45 {
            assert!(pose.body.air > 0.98);
        }
        if n == 89 {
            assert!(pose.body.air < 0.01);
        }
    }
}

#[test]
fn pinned_direct_trace_bare_miss_and_held_mining_make_the_same_game_event_with_three_presenters() {
    use crate::{movement::Player,survival::{Mining,Stack,Survival},survival_app::ordinary_target};
    let mut traces=Vec::new();
    for track in [Track::Integration,Track::Donor,Track::Authored] {
        let mut w=Survival::starter_world(); let p=Player::spawn(&w);
        let feet=p.position(); let mut s=Survival::new();
        s.slots[1]=Some(Stack{item:Item::WoodenPickaxe,count:1,wear:0});
        let mut m=Motion::new(feet,0.,-0.55,None); m.track=track;
        let mut out=Vec::new(); let mut count=0; let mut pickup=0;
        let mut held_swap=false;
        for f in 0..172 {
            let whole=f%2==0;
            let down=vec3(0.,(-0.55f32).sin(),-(-0.55f32).cos());
            let ray=ordinary_target(&w,p.eye().to_array().map(f64::from),down.to_array().map(f64::from)).map(|t|t.cell);
            let slot=usize::from(f>=14);
            let selected=s.slots[slot].map(|v|Held::Stack(v.item));
            let mut a=Action::Idle;
            if f>=4 && count==0 { match s.mine_with_grounded(&mut w,ray,true,slot,u16::from(whole),true){
                Mining::Progress(..)=>a=Action::Mining, Mining::Broken=>{count+=1;a=Action::Broken;}, _=>()
            }}
            if count>0 && whole {pickup+=s.pickup(feet.to_array(),1);}
            let pose=m.advance(Input{feet,yaw:0.,pitch:-0.55,flying:false,grounded:true,active:true,held:selected,action:a,ticks:u16::from(whole),alpha:if whole{0.}else{0.5}});
            if f>14 && count==0 && pose.held==Some(Held::Stack(Item::WoodenPickaxe)){held_swap=true;}
            assert!(pose.grip.is_finite()); out.push((ray,a,pose.held,count,pickup,pose.swing,pose.lower));
        }
        assert!(held_swap); assert_eq!((count,pickup),(1,1)); traces.push(out);
    }
    assert_eq!(traces[0],traces[1]);assert_eq!(traces[1],traces[2]);
}
