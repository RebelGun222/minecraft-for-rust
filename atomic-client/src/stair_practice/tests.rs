use super::*;
use crate::{Material, geometry::micro, movement::Player};
use macroquad::prelude::*;

#[test]
fn actual_aim_places_a_top_stair_from_the_initial_riser_without_overwriting_it() {
    let d = tempfile::tempdir().unwrap();
    let mut scene = Practice::open(&d.path().join("stairs.json")).unwrap();
    let player = Player::spawn(scene.world());
    let pitch = -0.47_f64;
    let eye = player.eye().to_array().map(f64::from);
    let forwards = [0., pitch.sin(), -pitch.cos()];
    let t = micro::trace(eye, forwards, 6., |c| scene.world().quarter_mask(c)).unwrap();
    assert_eq!(t.cell, [0, 1, 3]);
    assert_eq!(t.hit.point[2], 3.5);
    assert_eq!(
        plan(scene.world(), t, forwards),
        Some((
            [0, 1, 4],
            State {
                facing: Facing::North,
                half: Half::Top,
                corner: Corner::Straight
            }
        ))
    );
    assert!(place(scene.world_mut(), t, forwards, |b| !player
        .body()
        .unwrap()
        .overlaps(b)));
    assert_eq!(scene.world().stair([0, 1, 3]).unwrap().half, Half::Bottom);
    let now = micro::trace(eye, forwards, 6., |c| scene.world().quarter_mask(c)).unwrap();
    assert_eq!(now.cell, [0, 1, 4]);
    assert!(remove(scene.world_mut(), now.cell));
    assert!(!remove(scene.world_mut(), [0, 1, 2]));
}

#[test]
fn chooses_half_by_top_underside_or_actual_fraction_of_a_side_hit() {
    let mut world = World::starter();
    assert!(world.place([0, 2, 0], Material::Stone));
    for (from, dir, desired, new_cell) in [
        ([0.25, 4., 0.25], [0., -1., 0.], Half::Bottom, [0, 3, 0]),
        ([0.25, 1.3, 0.25], [0., 1., 0.], Half::Top, [0, 1, 0]),
        ([-1., 2.49, 0.25], [1., 0., 0.], Half::Bottom, [-1, 2, 0]),
        ([-1., 2.51, 0.25], [1., 0., 0.], Half::Top, [-1, 2, 0]),
    ] {
        let t = micro::trace(from, dir, 4., |c| world.quarter_mask(c)).unwrap();
        let p = plan(&world, t, [1., 0., 0.]).unwrap();
        assert_eq!(
            (p.0, p.1.half, p.1.facing),
            (new_cell, desired, Facing::East)
        );
        assert_eq!(p.1.corner, Corner::Straight);
    }
}

#[test]
fn stepping_up_is_local_to_this_exercise_and_does_not_skip_two_risers() {
    let d = tempfile::tempdir().unwrap();
    let practice = Practice::open(&d.path().join("stairs.json")).unwrap();
    let w = practice.world();
    let mut old = Player::spawn(w);
    let mut with_step = Player::spawn(w);
    for _ in 0..55 {
        old.tick(w, Vec3::NEG_Z, false, 1. / 60.);
        with_step.tick_with_half_step(w, Vec3::NEG_Z, false, 1. / 60.);
    }
    assert_eq!(old.position().y, 1.);
    assert!((old.position().z - 4.3).abs() < 0.0001);
    assert_eq!(with_step.position().y, 2.);
    assert!(with_step.position().z < 3.0 && with_step.position().z > 1.3);
}

#[test]
fn cannot_step_through_low_ceiling_or_a_full_block() {
    let mut full = World::starter();
    full.place([0, 1, 3], Material::Stone);
    let d = tempfile::tempdir().unwrap();
    let mut practice = Practice::open(&d.path().join("stairs.json")).unwrap();
    practice.world_mut().place([0, 3, 4], Material::Stone);
    for w in [&full, practice.world()] {
        let mut player = Player::spawn(w);
        for _ in 0..55 {
            player.tick_with_half_step(w, Vec3::NEG_Z, false, 1. / 60.);
        }
        assert_eq!(player.position().y, 1.);
        assert!((player.position().z - 4.3).abs() < 0.0001);
    }
}

#[test]
fn separate_stair_save_preserves_preset_curves_and_rejects_bad_or_concurrent_data() {
    let d = tempfile::tempdir().unwrap();
    let save = d.path().join("stairs.json");
    let other = d.path().join("creative.json");
    let plain = World::starter();
    plain.save(&other).unwrap();
    let classic = std::fs::read(&other).unwrap();
    let mut p = Practice::open(&save).unwrap();
    assert!(!save.exists());
    assert!(Practice::open(&other).is_err());
    assert!(p.world().save(&other).is_err());
    let sample = State {
        facing: Facing::West,
        half: Half::Top,
        corner: Corner::OuterLeft,
    };
    assert!(p.world_mut().put_stair([-3, 2, 0], sample));
    p.save().unwrap();
    let mut other_session = Practice::open(&save).unwrap();
    assert_eq!(other_session.world().stair([-3, 2, 0]), Some(sample));
    assert_eq!(std::fs::read(&other).unwrap(), classic);
    assert!(remove(other_session.world_mut(), [-3, 2, 0]));
    other_session.save().unwrap();
    assert!(p.save().is_err());
    let invalid=br#"{"version":1,"kind":"atomic:stair_practice","stairs":[[[0,0,3],{"facing":"west","half":"bottom","corner":"straight"}]]}"#;
    std::fs::write(&save, invalid).unwrap();
    assert!(Practice::open(&save).is_err());
    assert_eq!(std::fs::read(&save).unwrap(), invalid);
}
