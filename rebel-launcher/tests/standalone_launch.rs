use rebel_launcher::standalone::{GAME_FLAG, GamePaths, game_requested};
use std::ffi::OsStr;
use std::path::Path;

#[test]
fn game_mode_accepts_only_the_exact_internal_flag() {
    assert!(game_requested([OsStr::new(GAME_FLAG)]));
    assert!(!game_requested([]));
    assert!(!game_requested([OsStr::new("--atomic-gamex")]));
    assert!(!game_requested([
        OsStr::new(GAME_FLAG),
        OsStr::new("other.exe")
    ]));
}

#[test]
fn command_launches_this_binary_directly_and_no_other_program() {
    let path = Path::new("C:/tmp/папка Atomic/Atomic.exe");
    let cmd = rebel_launcher::standalone::game_command(path);
    assert_eq!(cmd.get_program(), path.as_os_str());
    assert_eq!(
        cmd.get_args().collect::<Vec<_>>(),
        [OsStr::new("--atomic-menu")]
    );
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
    assert!(paths.root.ends_with(Path::new(rebel_launcher::distribution::PROFILE).join("standalone")));
    assert!(paths.world.ends_with("worlds/default.json"));
    assert!(paths.resources.ends_with("resources"));
    assert!(paths.texture().unwrap().is_none());
    std::fs::write(&paths.world, b"saved world").unwrap();
    std::fs::write(paths.resources.join("ground.png"), b"sample").unwrap();
    paths.prepare().unwrap();
    assert_eq!(
        paths.texture().unwrap(),
        Some(paths.resources.join("ground.png"))
    );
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

#[test]
fn survival_is_a_separate_exact_command_and_save_path() {
    use rebel_launcher::standalone::{Mode, SURVIVAL_FLAG, game_command_mode, game_mode};
    let temp = tempfile::tempdir().unwrap();
    let creative = GamePaths::from_data_dir(temp.path()).unwrap();
    let survival = GamePaths::from_data_dir(temp.path())
        .unwrap()
        .for_mode(Mode::Survival);
    creative.prepare().unwrap();
    std::fs::write(&creative.world, b"keep").unwrap();
    assert!(survival.world.ends_with("survival.json"));
    assert_eq!(creative.resources, survival.resources);
    assert_eq!(game_mode([OsStr::new(SURVIVAL_FLAG)]), Some(Mode::Survival));
    assert!(!game_requested([OsStr::new(SURVIVAL_FLAG)]));
    assert_eq!(
        game_mode([OsStr::new(SURVIVAL_FLAG), OsStr::new(GAME_FLAG)]),
        None
    );
    let command = game_command_mode(Path::new("Atomic.exe"), Mode::Survival);
    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        [OsStr::new(SURVIVAL_FLAG)]
    );
    let _a = creative.lock_world().unwrap();
    let _b = survival.lock_world().unwrap();
    assert_eq!(std::fs::read(&creative.world).unwrap(), b"keep");
}

#[test]
fn menu_flag_is_separate_from_legacy_direct_start() {
    use rebel_launcher::standalone::{Mode, game_mode};
    let mode = game_mode([OsStr::new("--atomic-menu")]);
    assert!(mode.is_some());
    assert_ne!(mode, Some(Mode::Creative));
    assert_ne!(mode, Some(Mode::Survival));
    assert_eq!(
        game_mode([OsStr::new("--atomic-menu"), OsStr::new("world.json")]),
        None
    );
    assert_eq!(game_mode([OsStr::new(GAME_FLAG)]), Some(Mode::Creative));
}

#[test]
fn menu_profiles_keep_existing_worlds_and_use_explicit_local_rules_path() {
    use rebel_launcher::standalone::Mode;
    let scratch = tempfile::tempdir().unwrap();
    let base = GamePaths::from_data_dir(scratch.path()).unwrap();
    base.prepare().unwrap();
    let normal = base.clone().for_mode(Mode::Survival);
    let practice = base.clone().for_mode(Mode::MinePractice);
    let menu = base.clone().for_mode(Mode::Menu);
    assert!(normal.world.ends_with("worlds/survival.json"));
    assert!(practice.world.ends_with("worlds/mine-practice.json"));
    assert_eq!(menu.world, base.world);
    assert_eq!(
        practice.local_rules(),
        base.resources.join("rules-26.3.json")
    );
    std::fs::write(&normal.world, b"old world").unwrap();
    practice.lock_world().unwrap();
    assert!(normal.world.is_file() && !practice.world.exists());
}
