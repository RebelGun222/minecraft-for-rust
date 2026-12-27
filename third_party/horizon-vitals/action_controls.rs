// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Ludovic Marie and the Horizon contributors.
// Dry jump-delay and Creative flight-edge state adapted from MIT Horizon
// 59dff1a36bb3a2308f120480e57a2e01c4ba1aae:
// crates/horizon-client/src/motion.rs:1052–1073,1166–1171,1261–1264;
// crates/horizon-client/src/motion/environment.rs:284–310.
// No water, mounts, spectator, auto-jump, attributes, or networking imported.
#[derive(Default)]
pub(crate) struct DryRepeat {
    delay: u8,
}
impl DryRepeat {
    pub(crate) fn tick(&mut self, jumping: bool, grounded: bool) -> bool {
        self.delay = self.delay.saturating_sub(1);
        if !jumping {
            self.delay = 0;
            return false;
        }
        if grounded && self.delay == 0 {
            self.delay = 10;
            true
        } else {
            false
        }
    }
    pub(crate) fn release(&mut self) {
        self.delay = 0;
    }
    pub(crate) fn delay(&self) -> u8 {
        self.delay
    }
}
#[derive(Default)]
pub(crate) struct FlightTap {
    window: u8,
}
impl FlightTap {
    /// `edge` is the actual remappable press, not a repeated held sample.
    /// The seven-tick timer is decremented before the new edge is evaluated.
    pub(crate) fn tick(&mut self, edge: bool) -> bool {
        self.window = self.window.saturating_sub(1);
        if !edge {
            return false;
        }
        if self.window == 0 {
            self.window = 7;
            false
        } else {
            self.window = 0;
            true
        }
    }
    pub(crate) fn reset(&mut self) {
        self.window = 0;
    }
    pub(crate) fn window(&self) -> u8 {
        self.window
    }
}
