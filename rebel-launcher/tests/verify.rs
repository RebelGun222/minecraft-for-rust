//! Invoke the shipped launcher entry point with no display, network or live profile.
#[test]
fn verify_uses_a_disposable_world_and_the_normal_gameplay_path() {
    let sandbox = tempfile::tempdir().unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_Atomic"))
        .arg("--atomic-verify")
        .current_dir(sandbox.path())
        .env("APPDATA", sandbox.path())
        .env("LOCALAPPDATA", sandbox.path())
        .env("XDG_DATA_HOME", sandbox.path())
        .env("HOME", sandbox.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{:?} {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema"], 1);
    assert_eq!(report["ordinary_furnace_26_4"], "passed");
    assert_eq!(report["ordinary_iron_26_4"], "passed");
    assert_eq!(report["loot_26_4"],serde_json::json!([1420,723,106,591]));
    assert_eq!(report["loot_common_plain_26_4"],serde_json::json!({"tables":1028,"states":34420,"no_drop":2931,"sha256":"3c5406600aa86f1994d3645828c7322dcf717c14b7cd73fffe64a4fbee371848"}));
    assert_eq!(report["registry_26_4"], serde_json::json!([1686,1311,37840,163,241,318]));
    assert_eq!(report["physical_shapes_26_4"],serde_json::json!([1311,37840,936,956]));
    assert_eq!(report["bottom_slab_ray_distance"],2.5);
    assert_eq!(report["recipes_26_4"],serde_json::json!([2107,1206,498,17,386]));
    assert_eq!(report["new_craft"],serde_json::json!({"key":"minecraft:oak_button","remaining_planks":7,"reopens":[1,1],"rollback":true}));
    assert_eq!(report["reloaded_planks"], serde_json::json!([8, 8]));
    assert_eq!(report["logs_used"], 2);
    assert_eq!(report["placed"], serde_json::json!([1, 1, 4]));
    assert_eq!(report["mining_ticks"].as_array().unwrap().len(), 3);
    assert!(report["blocked_x"].as_f64().unwrap() < report["free_x"].as_f64().unwrap());
    assert_eq!(std::fs::read_dir(sandbox.path()).unwrap().count(), 0);
}
