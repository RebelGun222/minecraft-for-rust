#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use atomic_client::app;
use std::path::PathBuf;

fn args() -> Result<(PathBuf, Option<PathBuf>), String> {
    let mut world = PathBuf::from("atomic-world.json");
    let mut texture = None;
    let mut it = std::env::args_os().skip(1);
    while let Some(flag) = it.next() {
        let path = PathBuf::from(it.next().ok_or("Expected a path after option")?);
        match flag.to_str() {
            Some("--world") => world = path,
            Some("--texture") => texture = Some(path),
            _ => return Err(format!("Unknown option: {}", flag.to_string_lossy())),
        }
    }
    Ok((world, texture))
}

fn main() {
    macroquad::Window::from_config(app::config(), async {
        atomic_client::window_workarea::fit_client_once();
        match args() {
            Ok((world, texture)) => app::play(world, texture).await,
            Err(error) => app::error_screen(&error).await,
        }
    });
}
