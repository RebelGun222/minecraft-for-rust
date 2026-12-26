// MIT; copyright (c) 2026 Ludovic Marie and the Horizon contributors.
// Extracted unchanged Breath and apply from pinned MIT source; see AIR-ORIGIN.md.
/// One tick of breathing: whether the entity can breathe, how much air it
/// loses when it cannot and how much it gains when it can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Breath {
    pub can_breathe: bool,
    /// `decreaseAirSupply`: 1, or 0 by the oxygen bonus's chance, for an
    /// entity that drowns; 1 for one that would not.
    pub consume: i32,
    /// `increaseAirSupply`: 4 for one that can breathe, the whole maximum for a
    /// dolphin (whatever its air, hence less it), 0 for one that drowns or is
    /// held under by the nautilus' breath.
    pub refill: i32,
}

/// The air supply after `breath`: raised up to `max` when it can breathe,
/// lowered otherwise. The second is whether the entity now drowns
/// (`LivingEntity.shouldTakeDrowningDamage`: -20 or less), and its air is
/// then 0.
pub fn apply(air: i32, max: i32, breath: Breath) -> (i32, bool) {
    if breath.can_breathe {
        return (air.max((air + breath.refill).min(max)), false);
    }
    let air = air - breath.consume;
    if air <= -20 { (0, true) } else { (air, false) }
}

