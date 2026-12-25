use rebel_launcher::standalone::{GamePaths, Mode};

#[test]
fn writer_lock_excludes_a_second_open_and_releases_at_close() {
    let dir = tempfile::tempdir().unwrap();
    let paths = GamePaths::from_data_dir(dir.path()).unwrap();
    paths.prepare().unwrap();
    let first = paths.lock_world().unwrap();
    assert!(paths.lock_world().is_err(), "two simultaneous writers");
    let other = paths.clone().for_mode(Mode::Survival).lock_world().unwrap();
    drop(first);
    paths.lock_world().unwrap();
    drop(other);
}
