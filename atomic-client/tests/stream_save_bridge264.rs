//! Guards the public creation/save/open contract, independent of any test menu.
use atomic_client::World;
use serde_json::Value;
use std::fs;

#[test]
fn a_new_world_selects_v2_but_must_not_replace_same_seed_v1() {
    let tmp = tempfile::tempdir().unwrap();
    let old = tmp.path().join("legacy.json");
    let new = tmp.path().join("fresh.json");
    World::create_exploration(&new, 42).unwrap();
    let fresh: Value = serde_json::from_slice(&fs::read(&new).unwrap()).unwrap();
    assert_eq!(fresh["terrain"]["version"], 2, "ordinary creation must not make a fixed V1 world");
    let mut historic = fresh;
    historic["terrain"]["version"] = 1.into();
    fs::write(&old, serde_json::to_vec(&historic).unwrap()).unwrap();
    let v1 = World::open(&old).unwrap();
    v1.save(&old).unwrap();
    let before = fs::read(&old).unwrap();
    let v2 = World::open(&new).unwrap();
    assert!(v2.save(&old).is_err(), "same numeric seed is not the same generator identity");
    assert_eq!(fs::read(&old).unwrap(), before);
}

#[test]
fn signed_far_pose_reopens_without_recentring_on_origin_or_weakening_bounds() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("world.json");
    World::create_exploration(&path, 42).unwrap();
    let mut d: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    d["terrain"]["pose"] = serde_json::json!({"feet":[-256.5,75.0,320.5],"yaw":0.0,"pitch":0.0,"flying":true});
    fs::write(&path,serde_json::to_vec(&d).unwrap()).unwrap();
    let w = World::open(&path).expect("a valid signed far pose must be authoritative at open");
    assert!(w.solid([-257,-atomic_voxelgen::SEA_LEVEL,320]),"bottom layer must exist under the restored far player");
    w.save(&path).unwrap();
    let after: Value=serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(after["terrain"]["pose"], d["terrain"]["pose"]);
    for (version,x) in [(1,-256.5),(2,-8193.5),(3,0.0)] {
        d["terrain"]["version"] = version.into();
        d["terrain"]["pose"]["feet"][0] = serde_json::json!(x);
        fs::write(&path,serde_json::to_vec(&d).unwrap()).unwrap();
        assert!(World::open(&path).is_err());
    }
}

#[test]
fn ray_can_select_a_real_block_beyond_the_old_1024_guard_in_signed_space() {
    let tmp=tempfile::tempdir().unwrap(); let path=tmp.path().join("world.json");
    World::create_exploration(&path,2).unwrap();
    let mut d:Value=serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    d["terrain"]["pose"]=serde_json::json!({"feet":[-2048.5,145.,2048.5],"yaw":0.,"pitch":0.,"flying":true});
    fs::write(&path,serde_json::to_vec(&d).unwrap()).unwrap();
    let mut w=World::open(&path).unwrap();
    let cell=[-2049,144,2048];
    assert!(w.place(cell,atomic_client::Material::Wood));
    let target=atomic_client::hit(&w,[-2048.5,148.3,2048.5],[0.,-1.,0.],4.5);
    assert_eq!(target.map(|t|t.0),Some(cell));
}

#[test]
fn recorded_pre_v2_creative_removal_and_placement_are_byte_identical_on_reopen() {
    // Generated with the actual pre-streaming 79e4a7c (World::for_exploration, real
    // first oak removed, ordinary wood placed above the surface, then World::save).
    const RAW:&[u8]=include_bytes!("fixtures/stream264/seed42-creative-v1.json");
    use sha2::{Digest,Sha256};
    assert_eq!(format!("{:x}",Sha256::digest(RAW)),
        "03b624389e10d4078d6a225580d059854ad049e973cd95d433904ece6ce5e295");
    let tmp=tempfile::tempdir().unwrap();let path=tmp.path().join("legacy.json");
    fs::write(&path,RAW).unwrap();
    let world=World::open(&path).unwrap();
    assert_eq!(world.material([-17,120,11]),Some(atomic_client::Material::Wood));
    assert!(!world.solid([-64,5,59]));
    world.save(&path).unwrap();
    assert_eq!(fs::read(&path).unwrap().as_slice(),RAW);
}
