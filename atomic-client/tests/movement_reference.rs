// Experimental reference only. No production controller or save changes.
// Constants are provisional until verified against a pinned Java 26.4 runtime.
fn java_air_tick(y: f64, velocity: f64) -> (f64, f64) {
    (y + velocity, (velocity - 0.08) * 0.98)
}

fn legacy_air_tick(mut y: f64, mut velocity: f64) -> (f64, f64) {
    for _ in 0..6 {
        velocity = (velocity - 24.0 / 120.0).max(-24.0);
        y += velocity / 120.0;
    }
    (y, velocity)
}

#[test]
fn candidate_jump_first_tick() {
    let (y, v) = java_air_tick(0.0, 0.42);
    assert!((y - 0.42).abs() < 1e-12);
    assert!((v - 0.3332).abs() < 1e-12);
}

#[test]
fn candidate_terminal_velocity() {
    let mut state = (0.0, 0.0);
    for _ in 0..2000 {
        state = java_air_tick(state.0, state.1);
    }
    assert!((state.1 + 3.92).abs() < 1e-10);
}

#[test]
fn record_legacy_jump_difference() {
    let mut java = (0.0, 0.42);
    let mut legacy = (0.0, 8.0);
    let (mut java_peak, mut legacy_peak) = (0.0_f64, 0.0_f64);
    for _ in 0..20 {
        java = java_air_tick(java.0, java.1);
        legacy = legacy_air_tick(legacy.0, legacy.1);
        java_peak = java_peak.max(java.0);
        legacy_peak = legacy_peak.max(legacy.0);
    }
    assert!((java_peak - 1.252203352512).abs() < 1e-9);
    // Tick boundaries sample steps 36 and 42, missing the maximum at 39/40.
    // The controller test separately measures the peak at 120 Hz.
    assert!((legacy_peak - 1.295).abs() < 1e-9);
    let substep_peak = 40.0 * 8.0 / 120.0 - (24.0 / 120.0_f64.powi(2)) * 40.0 * 41.0 / 2.0;
    assert!((substep_peak - 1.3).abs() < 1e-9);
    assert!(substep_peak > legacy_peak);
    assert!(legacy_peak > java_peak);
}
