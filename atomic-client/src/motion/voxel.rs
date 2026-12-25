//! Movement and primary-hand filters adapted from VoxelCraft 1.12 (MIT).
//! See third_party/manifest.toml and THIRD-PARTY.txt for pins and notices.
//! Time is measured in 20 Hz ticks. Only the visual pose uses these filters.

use std::f32::consts::{PI, TAU};

#[derive(Default, Debug, Clone, Copy)]
pub(super) struct Walk {
    position: f32,
    speed: f32,
    previous_speed: f32,
    pub(super) body_yaw: f32,
    walk_dist: f32,
    previous_walk_dist: f32,
    bob: f32,
    previous_bob: f32,
}

pub(super) fn angle(radians: f32) -> f32 {
    (radians + PI).rem_euclid(TAU) - PI
}

impl Walk {
    pub(super) fn new(yaw: f32) -> Self {
        Self {
            body_yaw: yaw,
            ..Self::default()
        }
    }

    // Called exactly once per presented simulation tick, including empty ticks.
    pub(super) fn tick(&mut self, distance: f32, yaw: f32, flying: bool, grounded: bool) {
        self.previous_walk_dist = self.walk_dist;
        self.walk_dist += distance * 0.6;
        self.previous_speed = self.speed;
        let target = if flying {
            0.0
        } else {
            (distance * 4.0).min(1.0)
        };
        self.speed += (target - self.speed) * (1.0 - 0.6_f32);
        self.position += self.speed;
        self.body_yaw += angle(yaw - self.body_yaw) * (1.0 - 0.7_f32);
        let limit = 85_f32.to_radians();
        self.body_yaw = yaw - angle(yaw - self.body_yaw).clamp(-limit, limit);
        self.previous_bob = self.bob;
        // Atomic has a clipped displacement, not a stored horizontal velocity.
        let target = if grounded && !flying {
            distance.min(0.1)
        } else {
            0.0
        };
        self.bob += (target - self.bob) * 0.4;
    }

    pub(super) fn sample(&self, alpha: f32) -> (f32, f32) {
        (
            self.position - self.speed * (1.0 - alpha),
            self.previous_speed + (self.speed - self.previous_speed) * alpha,
        )
    }

    pub(super) fn stride(&self, alpha: f32) -> (f32, f32) {
        // Both pinned donors extrapolate the walk phase, interpolating amplitude.
        (
            -(self.walk_dist + (self.walk_dist - self.previous_walk_dist) * alpha),
            self.previous_bob + (self.bob - self.previous_bob) * alpha,
        )
    }
}

const SWING_TICKS: f64 = 6.0;
const RESTART: f64 = SWING_TICKS * 0.5;
const ROUNDING: f64 = 1.0e-7;

#[derive(Debug, Clone, Copy)]
pub(super) struct Hand<T> {
    shown: Option<T>,
    height: f32,
    previous_height: f32,
    elapsed: Option<f64>,
}

impl<T: Copy + PartialEq> Hand<T> {
    pub(super) fn raised(shown: Option<T>) -> Self {
        Self {
            shown,
            height: 1.,
            previous_height: 1.,
            elapsed: None,
        }
    }

    pub(super) fn tick(&mut self, selected: Option<T>) {
        self.previous_height = self.height;
        // There is no combat charge or offhand in this controller.
        let target = if self.shown == selected { 1.0 } else { 0.0 };
        self.height += (target - self.height).clamp(-0.4, 0.4);
        if self.height < 0.1 {
            self.shown = selected;
        }
    }

    pub(super) fn used(&mut self) {
        self.height = 0.;
    }

    // Keep the real event time within a tick. Repeated requests are accepted
    // at the VoxelCraft midpoint, carrying excess time over slow frames.
    pub(super) fn advance(&mut self, elapsed: f64, pressed: bool, continuous: bool) -> bool {
        let age = self.elapsed.map(|old| old + elapsed);
        if continuous
            && let Some(t) = age
            && t + ROUNDING >= RESTART
        {
            self.elapsed = Some(((t + ROUNDING).rem_euclid(RESTART) - ROUNDING).max(0.));
            return true;
        }
        self.elapsed = age.filter(|t| *t + ROUNDING < SWING_TICKS);
        if (pressed || continuous) && self.elapsed.is_none_or(|t| t + ROUNDING >= RESTART) {
            self.elapsed = Some(0.);
            return true;
        }
        false
    }

    pub(super) fn pose(&self, alpha: f32) -> (Option<T>, f32, f32) {
        let lower = 1. - (self.previous_height + (self.height - self.previous_height) * alpha);
        let swing = self.elapsed.map_or(0., |t| (t / SWING_TICKS) as f32);
        (self.shown, lower.clamp(0., 1.), swing.clamp(0., 1.))
    }
}
