// Exercise the same pinned plan used by ordinary Survival. Mixed contact,
// actual block edits, tool wear and drops are covered in survival_contact_tests.
use atomic_client::harvest264::dry_plan;

#[test]
fn stone_wooden_pick_rounds_once_for_each_contact() {
    let p = dry_plan("minecraft:stone", Some("minecraft:wooden_pickaxe"), 0).unwrap();
    assert_eq!((p.ticks, p.airborne_ticks), (23, 113));
    assert!(p.can_harvest);
    assert_eq!(p.wear, 1);
}

#[test]
fn wrong_tool_can_break_without_harvest() {
    let p = dry_plan("minecraft:stone", None, 0).unwrap();
    assert_eq!((p.ticks, p.airborne_ticks), (150, 750));
    assert!(!p.can_harvest);
    assert_eq!(p.wear, 0);
}

#[test]
fn airborne_scaling_preserves_the_original_f32_inverse_edge() {
    let p = dry_plan("minecraft:gold_ore", Some("minecraft:copper_pickaxe"), 0).unwrap();
    assert_eq!((p.ticks, p.airborne_ticks), (61, 301));
}

#[test]
fn unbreakable_stays_intact() {
    assert!(dry_plan("minecraft:bedrock", Some("minecraft:golden_pickaxe"), 0).is_err());
}
