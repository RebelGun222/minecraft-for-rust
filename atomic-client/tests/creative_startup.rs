//! One intentional cold process: other Rust tests cannot initialize our OnceLock.
use atomic_client::{loot264, shared_cubes::CubeRegistry};

#[test]
fn first_creative_palette_open_preserves_all_99_rows_without_parsing_the_full_loot_audit() {
    assert!(!loot264::full_audit_loaded());
    let rows = CubeRegistry::embedded();
    assert_eq!(rows.len(), 99);
    assert_eq!(
        rows.entries()
            .filter(|row| row.creative_version() == 8)
            .count(),
        34
    );
    assert!(
        !loot264::full_audit_loaded(),
        "the Creative palette eagerly parsed the whole detailed loot audit"
    );
    // Explicit diagnostics still retain the complete source report; no data was removed.
    assert_eq!(loot264::index().counts(), [1420, 723, 106, 591]);
    assert!(loot264::full_audit_loaded());
}
