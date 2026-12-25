//! View-space math adapted from Rustcraft camera.rs and hand.rs (MIT).
//! See third_party/manifest.toml and THIRD-PARTY.txt. Angles enter in radians.
//! No model definitions, player data, rendering pipelines or assets are shared.

use super::voxel::angle;
use macroquad::prelude::{Mat4, Vec3, vec3};
use std::f32::consts::PI;

#[derive(Clone, Copy)]
pub(super) struct Sway {
    pitch: (f32, f32),
    yaw: (f32, f32),
}

impl Sway {
    pub(super) fn new(yaw: f32, pitch: f32) -> Self {
        Self {
            pitch: (pitch, pitch),
            yaw: (yaw, yaw),
        }
    }
    pub(super) fn tick(&mut self, yaw: f32, pitch: f32) {
        self.pitch = (self.pitch.1, self.pitch.1 + (pitch - self.pitch.1) * 0.5);
        // Atomic wraps the input yaw at 2π. Interpolate the short arc.
        let before = yaw - angle(yaw - self.yaw.1);
        self.yaw = (before, before + (yaw - before) * 0.5);
    }
    pub(super) fn view(&self, alpha: f32, yaw: f32, pitch: f32) -> Mat4 {
        let lerp = |(a, b): (f32, f32)| a + (b - a) * alpha;
        // Look-up pitch has the opposite sign in Atomic.
        Mat4::from_rotation_x((lerp(self.pitch) - pitch) * 0.1)
            * Mat4::from_rotation_y(angle(yaw - lerp(self.yaw)) * 0.1)
    }
}

pub(super) fn tilt((walk, bob): (f32, f32)) -> Mat4 {
    let w = walk * PI;
    Mat4::from_translation(vec3(w.sin() * bob * 0.5, -(w.cos() * bob).abs(), 0.0))
        * Mat4::from_rotation_z((w.sin() * bob * 3.0).to_radians())
        * Mat4::from_rotation_x((((w - 0.2).cos() * bob).abs() * 5.0).to_radians())
}

pub(super) fn arm_offset(lower: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(0.56, -0.52 - 0.6 * lower, -0.72))
}

pub(super) fn whack(progress: f32) -> Mat4 {
    let s = progress.sqrt();
    let arc = (s * PI).sin();
    Mat4::from_translation(vec3(
        -0.4 * arc,
        0.2 * (2.0 * PI * s).sin(),
        -0.2 * (progress * PI).sin(),
    )) * Mat4::from_rotation_y((45.0 - 20.0 * (progress * progress * PI).sin()).to_radians())
        * Mat4::from_rotation_z((-20.0 * arc).to_radians())
        * Mat4::from_rotation_x((-80.0 * arc).to_radians())
        * Mat4::from_rotation_y((-45.0_f32).to_radians())
}
