use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Profile {
    pub chunks: u8,
    pub resolution: u8,
}
pub const SIZES: [(u32,u32);3] = [(1280,720),(1600,900),(1920,1080)];
impl Default for Profile {
    fn default() -> Self { Self { chunks: 12, resolution: 0 } }
}
impl Profile {
    fn parse(s: &str) -> Option<Self> {
        let (d,r) = s.trim().split_once(',')?;
        let p = Self { chunks: d.parse().ok()?, resolution: r.parse().ok()? };
        ((4..=32).contains(&p.chunks) && (p.resolution as usize) < SIZES.len()).then_some(p)
    }
    pub fn load(root: &Path) -> Self {
        fs::read_to_string(root.join("atomic-profile.txt"))
            .ok().and_then(|s| Self::parse(&s)).unwrap_or_default()
    }
    pub fn save(self, root: &Path) -> io::Result<()> {
        fs::write(root.join("atomic-profile.txt"), format!("{},{}\n",self.chunks,self.resolution))
    }
}

pub fn backend_at(root: &Path) -> Option<PathBuf> {
    let path = root.join("backend").join(if cfg!(windows) { "horizon-launcher.exe" } else { "horizon-launcher" });
    path.is_file().then_some(path)
}

fn command(path: &Path, play: Option<Profile>) -> Command {
    let mut cmd = Command::new(path);
    if let Some(p) = play {
        let size = SIZES[p.resolution as usize];
        cmd.arg("play")
            .arg("--arg=--render-distance").arg(format!("--arg={}",p.chunks))
            .arg("--arg=--width").arg(format!("--arg={}",size.0))
            .arg("--arg=--height").arg(format!("--arg={}",size.1));
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}
pub const LOG: &str = "atomic-launch.log";
pub fn start(path: &Path, play: Option<Profile>, root: &Path) -> io::Result<Child> {
    let mut cmd = command(path,play);
    if play.is_some() {
        let file = File::create(root.join(LOG))?;
        cmd.stdout(Stdio::from(file.try_clone()?)).stderr(Stdio::from(file));
    }
    cmd.spawn()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sends_native_settings_as_separate_arguments() {
        let exe=Path::new("folder with spaces/horizon-launcher.exe");
        let play=command(exe,Some(Profile {chunks: 18, resolution: 1}));
        assert_eq!(play.get_program(),exe.as_os_str());
        assert_eq!(play.get_args().collect::<Vec<_>>(),vec![
            "play","--arg=--render-distance","--arg=18",
            "--arg=--width","--arg=1600","--arg=--height","--arg=900"
        ]);
        assert_eq!(command(exe,None).get_args().count(),0);
    }
    #[test]
    fn corrupt_or_out_of_range_values_never_reach_horizon() {
        for src in ["99,0","3,0","12,10","12","12,2,bad","-1,1"] {
            assert_eq!(Profile::parse(src),None, "{src}");
        }
        assert_eq!(Profile::parse("16,1\r\n"), Some(Profile { chunks:16, resolution:1 }));
    }
}
