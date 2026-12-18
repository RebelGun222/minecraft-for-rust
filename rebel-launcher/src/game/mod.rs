use std::{io, path::{Path,PathBuf},process::{Command,Stdio,Child}};

pub fn backend_at(root:&Path)->Option<PathBuf>{
    let path=root.join("backend").join(if cfg!(windows){"horizon-launcher.exe"}else{"horizon-launcher"});
    path.is_file().then_some(path)
}

fn command(path:&Path,play:bool)->Command{
    let mut cmd=Command::new(path);
    if play { cmd.arg("play"); }
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)] {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}
pub fn start(path:&Path,play:bool)->io::Result<Child>{command(path,play).spawn()}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn forwards_only_documented_play_to_backend(){
        let exe=Path::new("folder with spaces/horizon-launcher.exe");
        let play=command(exe,true);
        assert_eq!(play.get_program(),exe.as_os_str());
        assert_eq!(play.get_args().collect::<Vec<_>>(),vec!["play"]);
        assert_eq!(command(exe,false).get_args().count(),0);
    }
}

