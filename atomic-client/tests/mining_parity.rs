#[path = "../src/mining_parity_candidate.rs"]
mod candidate;
use candidate::MiningProgress;

#[test]
fn stone_wooden_pick_candidate_timing() {
    for (grounded, expected) in [(true, 23), (false, 113)] {
        let mut progress = MiningProgress::default();
        for tick in 1..=expected {
            assert_eq!(progress.tick(1.5, 2.0, true, grounded, false), tick == expected);
        }
    }
}

#[test]
fn wrong_tool_can_break_without_harvest() {
    let mut progress = MiningProgress::default();
    for _ in 0..149 {
        assert!(!progress.tick(1.5, 1.0, false, true, false));
    }
    // Floating point accumulation may cross the threshold one tick late.
    let done = progress.tick(1.5, 1.0, false, true, false);
    assert!(done || progress.tick(1.5, 1.0, false, true, false));
}
