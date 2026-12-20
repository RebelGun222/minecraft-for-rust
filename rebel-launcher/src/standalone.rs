use std::{
    ffi::OsStr,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::Command,
};

pub const GAME_FLAG: &str = "--atomic-game";

pub fn game_requested<'a>(args: impl IntoIterator<Item = &'a OsStr>) -> bool {
    let mut args = args.into_iter();
    args.next() == Some(OsStr::new(GAME_FLAG)) && args.next().is_none()
}

pub fn game_command(exe: &Path) -> Command {
    let mut command = Command::new(exe);
    command.arg(GAME_FLAG);
    command
}

pub struct GamePaths {
    pub root: PathBuf,
    pub resources: PathBuf,
    pub world: PathBuf,
}

impl GamePaths {
    pub fn from_data_dir(dir: &Path) -> io::Result<Self> {
        if !dir.is_absolute() {
            return Err(io::Error::other("Путь к папке данных должен быть абсолютным"));
        }
        let root = dir.join("Atomic").join("standalone");
        Ok(Self {
            resources: root.join("resources"),
            world: root.join("worlds").join("default.json"),
            root,
        })
    }

    pub fn discover() -> io::Result<Self> {
        #[cfg(windows)]
        let dir = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        #[cfg(not(windows))]
        let dir = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
        Self::from_data_dir(&dir.ok_or_else(|| io::Error::other("Не найдена папка данных пользователя"))?)
    }

    pub fn prepare(&self) -> io::Result<()> {
        fs::create_dir_all(&self.resources)?;
        fs::create_dir_all(self.root.join("worlds"))
    }

    pub fn texture(&self) -> io::Result<Option<PathBuf>> {
        let path = self.resources.join("ground.png");
        match fs::metadata(&path) {
            Ok(m) if m.is_file() => Ok(Some(path)),
            Ok(_) => Err(io::Error::other("ground.png не является файлом")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn lock_world(&self) -> io::Result<File> {
        let mut options = fs::OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);
        }
        options.open(self.root.join("worlds").join("default.lock"))
    }
}
