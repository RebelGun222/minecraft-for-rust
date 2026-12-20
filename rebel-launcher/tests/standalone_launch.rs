use rebel_launcher::standalone::{GamePaths, game_requested, GAME_FLAG};
use std::ffi::OsStr;
use std::path::Path;

#[test]
fn game_mode_accepts_only_the_exact_internal_flag() {
    assert!(game_requested([OsStr::new(GAME_FLAG)]));
    assert!(!game_requested([]));
    assert!(!game_requested([OsStr::new("--atomic-gamex")]));
    assert!(!game_requested([OsStr::new(GAME_FLAG), OsStr::new("other.exe")]));
}

#[test]
fn command_launches_this_binary_directly_and_no_other_program() {
    let path = Path::new("C:/tmp/папка Atomic/Atomic.exe");
    let cmd = rebel_launcher::standalone::game_command(path);
    assert_eq!(cmd.get_program(), path.as_os_str());
    assert_eq!(cmd.get_args().collect::<Vec<_>>(), [OsStr::new(GAME_FLAG)]);
}

#[test]
fn initializes_separate_world_and_resource_paths_without_resetting_a_save() {
    let sandbox = tempfile::tempdir().unwrap();
    let data = sandbox.path().join("Имя игрока");
    let old = data.join(".minecraft").join("versions");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("marker"), b"keep").unwrap();
    let paths = GamePaths::from_data_dir(&data).unwrap();
    paths.prepare().unwrap();
    assert!(paths.root.ends_with("Atomic/standalone"));
    assert!(paths.world.ends_with("worlds/default.json"));
    assert!(paths.resources.ends_with("resources"));
    assert!(paths.texture().unwrap().is_none());
    std::fs::write(&paths.world, b"saved world").unwrap();
    std::fs::write(paths.resources.join("ground.png"), b"sample").unwrap();
    paths.prepare().unwrap();
    assert_eq!(paths.texture().unwrap(), Some(paths.resources.join("ground.png")));
    assert_eq!(std::fs::read(&paths.world).unwrap(), b"saved world");
    assert_eq!(std::fs::read(old.join("marker")).unwrap(), b"keep");
    assert!(GamePaths::from_data_dir(Path::new("relative")).is_err());
}

#[cfg(windows)]
#[test]
fn prevents_concurrent_writes_to_the_same_world_until_process_exits() {
    let dir = tempfile::tempdir().unwrap();
    let paths = GamePaths::from_data_dir(dir.path()).unwrap();
    paths.prepare().unwrap();
    let lock = paths.lock_world().unwrap();
    assert!(paths.lock_world().is_err());
    drop(lock);
    assert!(paths.lock_world().is_ok());
}
