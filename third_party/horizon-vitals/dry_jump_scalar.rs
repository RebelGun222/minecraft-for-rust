// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Ludovic Marie and the Horizon contributors.
// Scalar dry subset of Horizon @59dff1a36bb3a2308f120480e57a2e01c4ba1aae
// living_motion.rs: jump_power, jump_from_ground; living_air.rs:
// modified_friction, travel_in_air. This file adapts only the normal
// unboosted jump/vertical drag and gravity path, not the protected game.
pub(crate) const TICK_SECONDS: f64 = 0.05;

pub(crate) fn jump_from_ground(velocity: f64) -> f64 {
    let strength = 0.42f32 * 1.0;
    let strength = strength * 1.0;
    let power = strength + 0.0;
    if power <= 1.0e-5f32 { return velocity; }
    if power.is_nan() || velocity.is_nan() {
        f64::NAN
    } else {
        f64::from(power).max(velocity)
    }
}

fn modified_friction(friction: f32, modifier: f32) -> f32 {
    (1.0 - (1.0 - friction) * modifier).clamp(0.0, 1.0)
}

/// Call only after moving and applying the collision response for this tick.
pub(crate) fn post_move_velocity(velocity: f64) -> f64 {
    let velocity = velocity - 0.08;
    velocity * f64::from(modified_friction(0.98, 1.0))
}
